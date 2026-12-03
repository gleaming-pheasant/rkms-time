use std::str::FromStr;

use crate::errors::{Error, Field};

use super::{FractionalSeconds, Hour, Minute, OffsetMinutes, Second};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RawTime {
    // 9 bytes
    pub(crate) hour: Hour,                    // 1 byte
    pub(crate) mins: Minute,                  // 1 byte
    pub(crate) secs: Second,                  // 1 byte
    pub(crate) fraction: FractionalSeconds,   // 4 bytes
    pub(crate) offset_minutes: OffsetMinutes, // 2 bytes
}

impl RawTime {
    pub(crate) fn set_hour(&mut self, hour: Hour) {
        self.hour = hour;
    }

    pub(crate) fn set_mins(&mut self, mins: Minute) {
        self.mins = mins;
    }

    pub(crate) fn set_secs(&mut self, secs: Second) {
        self.secs = secs;
    }

    pub(crate) fn set_fraction(&mut self, fraction: FractionalSeconds) {
        self.fraction = fraction;
    }

    pub(crate) fn set_offset_minutes(&mut self, offset_minutes: OffsetMinutes) {
        self.offset_minutes = offset_minutes;
    }
}

impl Ord for RawTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.hour
            .cmp(&other.hour)
            .then(self.mins.cmp(&other.mins))
            .then(self.secs.cmp(&other.secs))
            .then(self.fraction.cmp(&other.fraction))
            .then(self.offset_minutes.cmp(&other.offset_minutes))
    }
}

impl PartialOrd for RawTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl TryFrom<&[u8]> for RawTime {
    type Error = Error;

    /// This will return an error if passed an empty slice. It assumes that the caller has already
    /// validated that it is expecting a `RawTime` component.
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let len = value.len();

        // MUST have at least HH:MM.
        if len < 5 {
            return Err(Error::bad_digit_count(Field::Time, 5, 24));
        }

        let mut time = RawTime::default();
        time.set_hour(Hour::try_from(&value[0..2])?);
        time.set_mins(Minute::try_from(&value[3..5])?);

        if len == 5 {
            return Ok(time);
        }

        let mut offset = 5usize;
        let mut has_seconds = false;

        if value[offset] == b':' {
            offset += 1; // get past ':'
            has_seconds = true;
            // Must again check length of seconds to prevent invalid index panic. Could be removed
            // from Seconds::try_from(), but that would violate the API "contract".

            if len < offset + 2 {
                return Err(Error::bad_digit_count(Field::Time, 2, 2));
            }

            time.set_secs(Second::try_from(&value[offset..offset + 2])?); // +2 because not-inclusive

            offset += 2;
        }

        if offset == len {
            return Ok(time);
        }

        if value[offset] == b'.' || value[offset] == b',' {
            offset += 1; // Push buffer past '.'/','.
            let start = offset;

            if !has_seconds {
                return Err(Error::fraction_without_seconds());
            }

            while offset < len
                && value[offset] != b'Z'
                && value[offset] != b'-'
                && value[offset] != b'+'
            {
                offset += 1;
            }

            time.set_fraction(FractionalSeconds::try_from(&value[start..offset])?);
        }

        if offset == len {
            return Ok(time);
        }

        // still something left, so we should pass the current '+', '-' or 'Z' to the `RawOffset`
        // and let that handle the remaining bytes.
        time.set_offset_minutes(OffsetMinutes::try_from(&value[offset..])?);
        Ok(time)
    }
}

impl<const N: usize> TryFrom<&[u8; N]> for RawTime {
    type Error = Error;

    #[inline]
    fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl<const N: usize> TryFrom<[u8; N]> for RawTime {
    type Error = Error;

    #[inline]
    fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl FromStr for RawTime {
    type Err = Error;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.as_bytes())
    }
}

#[cfg(test)]
mod time_tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn test_valid_time_hhmm_bytes() {
        let time = RawTime::try_from("12:21".as_bytes()).unwrap();
        assert_eq!(*time.hour, 12);
        assert_eq!(*time.mins, 21);
        assert_eq!(time.secs, Second::default());
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(time.offset_minutes, OffsetMinutes::default());
    }

    #[test]
    fn test_valid_time_hhmmss_str() {
        let time = RawTime::from_str("01:15:23").unwrap();
        assert_eq!(*time.hour, 1);
        assert_eq!(*time.mins, 15);
        assert_eq!(*time.secs, 23);
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(time.offset_minutes, OffsetMinutes::default());
    }

    #[test]
    fn test_valid_time_hhmmssfff_str() {
        let time = RawTime::from_str("00:19:59.987").unwrap();
        assert_eq!(*time.hour, 0);
        assert_eq!(*time.mins, 19);
        assert_eq!(*time.secs, 59);
        assert_eq!(*time.fraction, 987_000_000);
        assert_eq!(time.offset_minutes, OffsetMinutes::default());
    }

    #[test]
    fn test_valid_time_hhmmssffffff_bytes() {
        let time = RawTime::try_from("15:48:39.00876".as_bytes()).unwrap();
        assert_eq!(*time.hour, 15);
        assert_eq!(*time.mins, 48);
        assert_eq!(*time.secs, 39);
        assert_eq!(*time.fraction, 8_760_000);
        assert_eq!(time.offset_minutes, OffsetMinutes::default());
    }

    #[test]
    fn test_valid_time_hhmmss_offset_hh_bytes() {
        let time = RawTime::try_from("23:59:59+12".as_bytes()).unwrap();
        assert_eq!(*time.hour, 23);
        assert_eq!(*time.mins, 59);
        assert_eq!(*time.secs, 59);
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(*time.offset_minutes, 12 * 60);
    }

    #[test]
    fn test_valid_time_hhmmssff_offset_hhmm_str() {
        let time = RawTime::from_str("01:02:03.15+0130").unwrap();
        assert_eq!(*time.hour, 1);
        assert_eq!(*time.mins, 2);
        assert_eq!(*time.secs, 3);
        assert_eq!(*time.fraction, 150_000_000);
        assert_eq!(*time.offset_minutes, 60 + 30);
    }

    #[test]
    fn test_valid_time_hhmmss_offset_hh_mm_bytes() {
        let time = RawTime::try_from("12:34:56-03:00".as_bytes()).unwrap();
        assert_eq!(*time.hour, 12);
        assert_eq!(*time.mins, 34);
        assert_eq!(*time.secs, 56);
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(*time.offset_minutes, -(3 * 60));
    }

    #[test]
    fn test_valid_time_hhmmss_offset_z_str() {
        let time = RawTime::from_str("23:45:59Z").unwrap();
        assert_eq!(*time.hour, 23);
        assert_eq!(*time.mins, 45);
        assert_eq!(*time.secs, 59);
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(*time.offset_minutes, 0);
    }

    #[test]
    fn test_valid_time_hhmm_offset_z_str() {
        let time = RawTime::from_str("02:03Z").unwrap();
        assert_eq!(*time.hour, 2);
        assert_eq!(*time.mins, 3);
        assert_eq!(time.secs, Second::default());
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(*time.offset_minutes, 0);
    }

    #[test]
    fn test_valid_time_hhmm_offset_hhmm_bytes() {
        let time = RawTime::from_str("09:59-0515").unwrap();
        assert_eq!(*time.hour, 9);
        assert_eq!(*time.mins, 59);
        assert_eq!(time.secs, Second::default());
        assert_eq!(time.fraction, FractionalSeconds::default());
        assert_eq!(*time.offset_minutes, -((5 * 60) + 15));
    }

    #[test]
    fn test_invalid_time_fraction_no_seconds() {
        let time_res = RawTime::from_str("09:59,123456");
        assert_matches!(time_res.unwrap_err(), Error::FractionWithoutSeconds);
    }
}
