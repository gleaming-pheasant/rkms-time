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
/// This does not require references because `RawDateTime`s are composed entirely of primitive types
/// which implement `Clone` and `Copy`.
#[derive(Debug)]
pub struct RkmsJoinedDates {
    from: RawDateTime,
    until: Option<RawDateTime>,
}

impl RkmsJoinedDates {
    /// Create a new `RkmsJoinedDates` from the provided `RawDateTime`s.
    #[must_use]
    pub fn new(from: RawDateTime, until: Option<RawDateTime>) -> Self {
        Self { from, until }
    }

    /// Retrieve the `from` `RawDateTime` from this `RkmsJoinedDates`.
    #[must_use]
    pub fn from(&self) -> RawDateTime {
        self.from
    }

    /// Retrieve the `until` `Option<RawDateTime>` from this `RkmsJoinedDates`.
    #[must_use]
    pub fn until(&self) -> Option<RawDateTime> {
        self.until
    }

    /// Format this `RkmsJoinedDates` as a string slice. Adds a "/" character to declare the range
    /// if `until` is set.
    pub(crate) fn as_joined_rkms_iso8601_buffer(&self) -> WriteBuf<JOINED_MAX_OUT_SIZE> {
        // two DTs plus one slash (85 bytes as standard).
        let mut buf = [0u8; JOINED_MAX_OUT_SIZE];
        let mut len = 0;

        let from_buf = self.from.into_rkms_iso8601_buffer();
        let from_trimmed = from_buf.trimmed_slice();
        let from_len = from_trimmed.len();

        buf[..from_len].copy_from_slice(from_trimmed);

        len += from_len;

        if let Some(until) = self.until {
            // Add joining slash
            buf[len] = b'/';
            len += 1;

            let until_buf = until.into_rkms_iso8601_buffer();
            let until_trimmed = until_buf.trimmed_slice();
            let until_len = until_trimmed.len();

            buf[len..len + until_len].copy_from_slice(until_trimmed);
            len += until_len;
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
        self.as_joined_rkms_iso8601_buffer().serialize(serializer)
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

        // leading slash, so just expecting an until date, or invalid. parse this until date as a
        // from date, as per our particular way of handling these dates. aggresively reject
        // something that might have a subsequent slash, invalid format.
        if value[offset] == b'/' {
            offset += 1;
            if offset == len {
                return Err(Error::InvalidDigit);
            }

            let from = RawDateTime::try_from(&value[offset..])?;

            return Ok(RkmsJoinedDates { from, until: None });
        }

        while offset < len && value[offset] != b'/' {
            offset += 1;
        }

        let mut joined = RkmsJoinedDates {
            from: RawDateTime::try_from(&value[..offset])?,
            until: None,
        };

        // If len, just a `from`, if offset + 1 == len, then means it's a trailling slash, allowed
        // in this format.
        if offset == len || offset + 1 == len {
            return Ok(joined);
        }

        // Not len, so jump past slash.
        offset += 1;

        // Reading to the end here will return errors if too long or invalid digits encountered.
        joined.until = Some(RawDateTime::try_from(&value[offset..])?);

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
        assert!(date_range.until.is_some());
        assert_eq!(*date_range.from.year, 2025);
        assert_eq!(*date_range.from.month, 8);
        assert_eq!(date_range.from.day, Day::default());
        assert_eq!(date_range.from.time, RawTime::default());
        assert_eq!(*date_range.until.unwrap().year, 2025);
        assert_eq!(*date_range.until.unwrap().month, 9);
        assert_eq!(date_range.until.unwrap().day, Day::default());
        assert_eq!(date_range.until.unwrap().time, RawTime::default());
    }

    #[test]
    fn test_valid_rkms_both_joined_bytes_year_only() {
        let date_range = RkmsJoinedDates::try_from("150/0160".as_bytes()).unwrap();
        assert!(date_range.until.is_some());
        assert_eq!(*date_range.from.year, 150);
        assert_eq!(date_range.from.month, Month::default());
        assert_eq!(*date_range.until.unwrap().year, 160);
        assert_eq!(date_range.until.unwrap().month, Month::default());
    }

    #[test]
    fn test_valid_rkms_both_joined_bytes_full_date_time_with_offset() {
        let date_range =
            RkmsJoinedDates::try_from("2025-01-15 12:59+01/2025-01-15 12:59:45.123+01".as_bytes())
                .unwrap();
        assert!(date_range.until.is_some());
        assert_eq!(*date_range.from.year, 2025);
        assert_eq!(*date_range.from.month, 1);
        assert_eq!(*date_range.from.day, 15);
        assert_eq!(*date_range.from.time.hour, 12);
        assert_eq!(*date_range.from.time.mins, 59);
        assert_eq!(date_range.from.time.secs, Second::default());
        assert_eq!(date_range.from.time.fraction, FractionalSeconds::default());
        assert_eq!(*date_range.from.time.offset_minutes, 60);

        assert_eq!(*date_range.until.unwrap().year, 2025);
        assert_eq!(*date_range.until.unwrap().month, 1);
        assert_eq!(*date_range.until.unwrap().day, 15);
        assert_eq!(*date_range.until.unwrap().time.hour, 12);
        assert_eq!(*date_range.until.unwrap().time.mins, 59);
        assert_eq!(*date_range.until.unwrap().time.secs, 45);
        assert_eq!(*date_range.until.unwrap().time.fraction, 123_000_000);
        assert_eq!(*date_range.until.unwrap().time.offset_minutes, 60);
    }

    #[test]
    fn test_valid_rkms_single_joined_leading_slash() {
        let date = RkmsJoinedDates::from_str("/1967-08-27").unwrap();
        assert!(date.until.is_none());
        assert_eq!(*date.from.year, 1967);
        assert_eq!(*date.from.month, 8);
        assert_eq!(*date.from.day, 27);
        assert_eq!(date.from.time, RawTime::default());
    }

    #[test]
    fn test_valid_rkms_single_joined_trailing_slash() {
        let date = RkmsJoinedDates::from_str("0159-02-01T15:23/").unwrap();
        assert!(date.until.is_none());
        assert_eq!(*date.from.year, 159);
        assert_eq!(*date.from.month, 2);
        assert_eq!(*date.from.day, 1);
        assert_eq!(*date.from.time.hour, 15);
        assert_eq!(*date.from.time.mins, 23);
        assert_eq!(date.from.time.secs, Second::default());
    }

    #[test]
    fn test_valid_rkms_single_joined_single() {
        let date = RkmsJoinedDates::from_str("123456").unwrap();
        assert!(date.until.is_none());
        assert_eq!(*date.from.year, 123_456);
        assert_eq!(date.from.month, Month::default());
        assert_eq!(date.from.day, Day::default());
        assert_eq!(date.from.time, RawTime::default());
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
}
