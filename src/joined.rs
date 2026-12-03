use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::Serialize;
#[cfg(feature = "serde")]
use serde::de::{self, Deserialize, Visitor};

use crate::errors::{Error, Field};

use super::{MAX_DT_OUT_STR_LEN, MAX_DT_STR_LEN, RawDateTime, WriteBuf};

const JOINED_MAX_SIZE: usize = MAX_DT_STR_LEN * 2 + 1;
const JOINED_MAX_OUT_SIZE: usize = MAX_DT_OUT_STR_LEN * 2 + 1;

/// A wrapper around two [`RawDateTime`]s, for imeplementing `Serialize`/`Deserialize` directly on
/// the containing DOI date target.
///
/// Constructors of this struct (`deserialize()`, `new()`) will ensure that the `start_date` is
/// always set, and if `end_date` is set, it is later than `start_date` (except in the very unlikely
/// case that an offset on one date but not the other causes a later date to be earlier in UTC, this
/// is not checked).
#[derive(Debug)]
pub struct RkmsJoinedDates {
    start_date: RawDateTime,
    end_date: Option<RawDateTime>,
}

impl RkmsJoinedDates {
    /// Create a new `RkmsJoinedDates` from the provided `RawDateTime`s.
    ///
    /// # Errors
    /// Returns an `Error` if the `end_date` is set and is earlier than the `start_date`.
    #[allow(clippy::missing_panics_doc)] // no panics, see not on `unwrap_used`.
    pub fn new(start_date: RawDateTime, end_date: Option<RawDateTime>) -> Result<Self, Error> {
        #[allow(clippy::unwrap_used)] // short circuits, can't get to unwrap if end_date is None
        if end_date.is_some() && end_date.unwrap() < start_date {
            return Err(Error::date_ordering());
        }
        Ok(Self {
            start_date,
            end_date,
        })
    }

    /// Retrieve the `start_date` `RawDateTime` from this `RkmsJoinedDates`.
    #[must_use]
    pub fn start_date(&self) -> RawDateTime {
        self.start_date
    }

    /// Retrieve the `end_date` `Option<RawDateTime>` from this `RkmsJoinedDates`.
    #[must_use]
    pub fn end_date(&self) -> Option<RawDateTime> {
        self.end_date
    }

    /// Format this `RkmsJoinedDates` as a string slice. Adds a "/" character to declare the range
    /// if `end_date` is set.
    #[must_use]
    pub fn to_joined_rkms_iso8601_string(self) -> String {
        let buf = self.to_joined_rkms_iso8601_buffer();
        buf.as_str().to_string()
    }

    /// Format this `RkmsJoinedDates` as a string slice. Adds a "/" character to declare the range
    /// if `end_date` is set.
    /* Takes a reference to `self` for use in Serialize impl. */
    #[must_use]
    pub fn to_joined_rkms_iso8601_buffer(&self) -> WriteBuf<JOINED_MAX_OUT_SIZE> {
        // two DTs plus one slash (85 bytes as standard).
        let mut buf = [0u8; JOINED_MAX_OUT_SIZE];
        let mut len = 0;

        let start_date_buf = self.start_date.into_rkms_iso8601_buffer();
        let start_date_trimmed = start_date_buf.trimmed_slice();
        let start_date_len = start_date_trimmed.len();

        buf[..start_date_len].copy_from_slice(start_date_trimmed);

        len += start_date_len;

        if let Some(end_date) = self.end_date {
            // Add joining slash
            buf[len] = b'/';
            len += 1;

            let end_date_buf = end_date.into_rkms_iso8601_buffer();
            let end_date_trimmed = end_date_buf.trimmed_slice();
            let end_date_len = end_date_trimmed.len();

            buf[len..len + end_date_len].copy_from_slice(end_date_trimmed);
            len += end_date_len;
        }

        WriteBuf::new(buf, len)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for RkmsJoinedDates {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct RkmsJoinedDatesVisitor;

        impl<'de> Visitor<'de> for RkmsJoinedDatesVisitor {
            type Value = RkmsJoinedDates;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("A date range in RKMS-ISO8601/W3CDTF format")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                RkmsJoinedDates::try_from(v.trim().as_bytes())
                    .map_err(|e| de::Error::custom(e.to_string()))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                RkmsJoinedDates::try_from(v.trim().as_bytes())
                    .map_err(|e| de::Error::custom(e.to_string()))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                RkmsJoinedDates::try_from(v.trim().as_bytes())
                    .map_err(|e| de::Error::custom(e.to_string()))
            }
        }

        deserializer.deserialize_str(RkmsJoinedDatesVisitor)
    }
}

impl FromStr for RkmsJoinedDates {
    type Err = Error;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.as_bytes())
    }
}

#[cfg(feature = "serde")]
impl Serialize for RkmsJoinedDates {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_joined_rkms_iso8601_buffer().serialize(serializer)
    }
}

impl TryFrom<&[u8]> for RkmsJoinedDates {
    type Error = Error;

    #[inline]
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let len = value.len();
        if len == 0 {
            return Err(Error::BadDigitCount {
                field: Field::Joined,
                min: 1,
                max: JOINED_MAX_SIZE, // two DTs plus one slash
            });
        }

        let mut offset = 0;

        // leading slash, so just expecting an end_date, or invalid. parse this end_date as a
        // start_date, as per our particular way of handling these dates. aggresively reject
        // something that might have a subsequent slash, invalid format.
        if value[offset] == b'/' {
            offset += 1;
            if offset == len {
                return Err(Error::InvalidDigit);
            }

            let start_date = RawDateTime::try_from(&value[offset..])?;

            return Ok(RkmsJoinedDates {
                start_date,
                end_date: None,
            });
        }

        while offset < len && value[offset] != b'/' {
            offset += 1;
        }

        let mut joined = RkmsJoinedDates {
            start_date: RawDateTime::try_from(&value[..offset])?,
            end_date: None,
        };

        // If len, just a `start_date`, if offset + 1 == len, then means it's a trailling slash,
        // allowed in this format.
        if offset == len || offset + 1 == len {
            return Ok(joined);
        }

        // Not len, so jump past slash.
        offset += 1;

        // Reading to the end here will return errors if too long or invalid digits encountered.
        joined.end_date = Some(RawDateTime::try_from(&value[offset..])?);

        #[allow(clippy::unwrap_used)] // short circuits, can't get to unwrap if end_date is None
        if joined.end_date.unwrap() < joined.start_date {
            return Err(Error::date_ordering());
        }

        Ok(joined)
    }
}

impl<const N: usize> TryFrom<&[u8; N]> for RkmsJoinedDates {
    type Error = Error;

    #[inline]
    fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl<const N: usize> TryFrom<[u8; N]> for RkmsJoinedDates {
    type Error = Error;

    #[inline]
    fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

#[cfg(test)]
mod joined_date_tests {
    use std::assert_matches;

    use crate::Day;
    use crate::FractionalSeconds;
    use crate::Month;
    use crate::RawTime;
    use crate::Second;

    use super::*;

    #[test]
    fn test_valid_rkms_both_joined_bytes_year_month() {
        let date_range = RkmsJoinedDates::try_from("2025-08/2025-09".as_bytes()).unwrap();
        assert!(date_range.end_date.is_some());
        assert_eq!(*date_range.start_date.year, 2025);
        assert_eq!(*date_range.start_date.month, 8);
        assert_eq!(date_range.start_date.day, Day::default());
        assert_eq!(date_range.start_date.time, RawTime::default());
        assert_eq!(*date_range.end_date.unwrap().year, 2025);
        assert_eq!(*date_range.end_date.unwrap().month, 9);
        assert_eq!(date_range.end_date.unwrap().day, Day::default());
        assert_eq!(date_range.end_date.unwrap().time, RawTime::default());
    }

    #[test]
    fn test_valid_rkms_both_joined_bytes_year_only() {
        let date_range = RkmsJoinedDates::try_from("150/0160".as_bytes()).unwrap();
        assert!(date_range.end_date.is_some());
        assert_eq!(*date_range.start_date.year, 150);
        assert_eq!(date_range.start_date.month, Month::default());
        assert_eq!(*date_range.end_date.unwrap().year, 160);
        assert_eq!(date_range.end_date.unwrap().month, Month::default());
    }

    #[test]
    fn test_valid_rkms_both_joined_bytes_full_date_time_with_offset() {
        let date_range =
            RkmsJoinedDates::try_from("2025-01-15 12:59+01/2025-01-15 12:59:45.123+01".as_bytes())
                .unwrap();
        assert!(date_range.end_date.is_some());
        assert_eq!(*date_range.start_date.year, 2025);
        assert_eq!(*date_range.start_date.month, 1);
        assert_eq!(*date_range.start_date.day, 15);
        assert_eq!(*date_range.start_date.time.hour, 12);
        assert_eq!(*date_range.start_date.time.mins, 59);
        assert_eq!(date_range.start_date.time.secs, Second::default());
        assert_eq!(
            date_range.start_date.time.fraction,
            FractionalSeconds::default()
        );
        assert_eq!(*date_range.start_date.time.offset_minutes, 60);

        assert_eq!(*date_range.end_date.unwrap().year, 2025);
        assert_eq!(*date_range.end_date.unwrap().month, 1);
        assert_eq!(*date_range.end_date.unwrap().day, 15);
        assert_eq!(*date_range.end_date.unwrap().time.hour, 12);
        assert_eq!(*date_range.end_date.unwrap().time.mins, 59);
        assert_eq!(*date_range.end_date.unwrap().time.secs, 45);
        assert_eq!(*date_range.end_date.unwrap().time.fraction, 123_000_000);
        assert_eq!(*date_range.end_date.unwrap().time.offset_minutes, 60);
    }

    #[test]
    fn test_valid_rkms_single_joined_leading_slash() {
        let date = RkmsJoinedDates::from_str("/1967-08-27").unwrap();
        assert!(date.end_date.is_none());
        assert_eq!(*date.start_date.year, 1967);
        assert_eq!(*date.start_date.month, 8);
        assert_eq!(*date.start_date.day, 27);
        assert_eq!(date.start_date.time, RawTime::default());
    }

    #[test]
    fn test_valid_rkms_single_joined_trailing_slash() {
        let date = RkmsJoinedDates::from_str("0159-02-01T15:23/").unwrap();
        assert!(date.end_date.is_none());
        assert_eq!(*date.start_date.year, 159);
        assert_eq!(*date.start_date.month, 2);
        assert_eq!(*date.start_date.day, 1);
        assert_eq!(*date.start_date.time.hour, 15);
        assert_eq!(*date.start_date.time.mins, 23);
        assert_eq!(date.start_date.time.secs, Second::default());
    }

    #[test]
    fn test_valid_rkms_single_joined_single() {
        let date = RkmsJoinedDates::from_str("123456").unwrap();
        assert!(date.end_date.is_none());
        assert_eq!(*date.start_date.year, 123_456);
        assert_eq!(date.start_date.month, Month::default());
        assert_eq!(date.start_date.day, Day::default());
        assert_eq!(date.start_date.time, RawTime::default());
    }

    // Just to check that invalid date time errors are still coming through. Most of the tests that
    // would do the same checks on other issues come straight from the inner `RawDateTime`s.
    #[test]
    fn test_invalid_rkms_joined_bad_date() {
        let date_res = RkmsJoinedDates::from_str("2026-02-29/2026-03-01");
        assert_matches!(date_res.unwrap_err(), Error::NotADate);
    }

    #[test]
    fn test_invalid_rkms_joined_double_slash() {
        let date_res = RkmsJoinedDates::from_str("2026//2027");
        assert_matches!(date_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_invalid_rkms_joined_multiple_slash() {
        let date_res = RkmsJoinedDates::from_str("/2026/2027");
        assert_matches!(date_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_invalid_rkms_end_before_start_year_only() {
        let date_res = RkmsJoinedDates::from_str("2035/2027");
        assert_matches!(date_res.unwrap_err(), Error::DateOrdering);
    }

    #[test]
    fn test_invalid_rkms_end_before_start_full_date() {
        let date_res = RkmsJoinedDates::from_str("2026-12-03T12:28:15/2026-12-03T12:28:13Z");
        assert_matches!(date_res.unwrap_err(), Error::DateOrdering);
    }

    #[test]
    fn test_valid_rkms_same_date() {
        // Want this to be okay as it likely represents the range of a whole day (assume going down
        // to the fractional seconds level is default for input).
        let date_res =
            RkmsJoinedDates::from_str("2026-12-03T12:28:15.000/2026-12-03T12:28:15.000Z");
        assert!(date_res.is_ok());
    }
}
