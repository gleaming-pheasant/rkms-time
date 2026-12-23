use std::ops::Deref;
use std::str::FromStr;

use crate::errors::{Error, Field};

use super::{Hour, Minute};

#[derive(Debug, Default, Clone, Copy, Ord, PartialEq, PartialOrd, Eq)]
pub struct OffsetMinutes(i16);

impl OffsetMinutes {
    const MIN: i16 = -((23 * 60) + 59); // -1439
    const MAX: i16 = (23 * 60) + 59; // 1439
}

impl Deref for OffsetMinutes {
    type Target = i16;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl TryFrom<i16> for OffsetMinutes {
    type Error = Error;

    /// # Errors
    /// If the provided value is not within the valid range of -1439 to 1439.
    fn try_from(value: i16) -> Result<Self, Self::Error> {
        if !(OffsetMinutes::MIN..=OffsetMinutes::MAX).contains(&value) {
            return Err(Error::invalid_field_value(
                Field::Offset,
                OffsetMinutes::MIN as isize,
                OffsetMinutes::MAX as isize,
            ));
        }

        Ok(Self(value))
    }
}

impl TryFrom<&[u8]> for OffsetMinutes {
    type Error = Error;

    /// As the offset should always be the last thing encountered, this function expects the full
    /// offset bytes, including the "+"/"-"/"Z" opener. It then parses the resulting output into a
    /// number of minutes from the remaining parts.
    ///
    /// As with [`RawFraction`], this returns an error if no bytes are received, rather than a
    /// default value, as zero bytes cannot be accepted as an offset, when attempting to be built
    /// from bytes with intent.
    #[inline]
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let len = value.len();

        if len == 0 {
            return Err(Error::bad_digit_count(Field::Offset, 1, 6));
        }

        let is_negative = match &value[0] {
            b'Z' => return Ok(Self::default()),
            b'-' => true,
            b'+' => false,
            _ => return Err(Error::invalid_digit()),
        };

        // If we've got to this point, it means the format has at least one digit (+/-) and must be
        // an additional 2 digits ("HH"), 4 digits ("HHmm") or 5 digits ("HH:MM"). Take these at
        // face value based on the resulting length.
        match len {
            3 => {
                let hour = i16::from(*Hour::try_from(&value[1..])?);
                let minutes = hour * 60;
                Ok(Self(if is_negative { -minutes } else { minutes }))
            }
            5 => {
                let hour = i16::from(*Hour::try_from(&value[1..3])?);
                let minutes = i16::from(*Minute::try_from(&value[3..])?);
                let minutes = minutes + (hour * 60);
                Ok(Self(if is_negative { -minutes } else { minutes }))
            }
            6 => {
                let hour = i16::from(*Hour::try_from(&value[1..3])?);
                let minutes = i16::from(*Minute::try_from(&value[4..])?);
                let minutes = minutes + (hour * 60);
                Ok(Self(if is_negative { -minutes } else { minutes }))
            }
            _ => Err(Error::invalid_digit()),
        }
    }
}

impl<const N: usize> TryFrom<&[u8; N]> for OffsetMinutes {
    type Error = Error;

    #[inline]
    fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl<const N: usize> TryFrom<[u8; N]> for OffsetMinutes {
    type Error = Error;

    #[inline]
    fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl FromStr for OffsetMinutes {
    type Err = Error;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.as_bytes())
    }
}

#[cfg(test)]
mod offset_tests {
    use super::*;
    use std::assert_matches;

    #[test]
    fn test_valid_offset_utc() {
        let offset = OffsetMinutes::from_str("Z").unwrap();
        assert_eq!(offset.0, 0);
    }

    #[test]
    fn test_valid_offset_negative_full() {
        let offset = OffsetMinutes::try_from("+01:15".as_bytes()).unwrap();
        assert_eq!(offset.0, 75); // 1hr plus 15 minutes.
    }

    #[test]
    fn test_valid_offset_positive_hour_only() {
        let offset = OffsetMinutes::try_from("+05".as_bytes()).unwrap();
        assert_eq!(offset.0, 300); // 5hrs * 60.
    }

    #[test]
    fn test_valid_offset_positive_short_full() {
        let offset = OffsetMinutes::try_from("+0345".as_bytes()).unwrap();
        assert_eq!(offset.0, 225); // 3hrs plus 45 minutes.
    }

    #[test]
    fn test_invalid_offset_empty() {
        let offset_res = OffsetMinutes::from_str("");
        assert_matches!(
            offset_res.unwrap_err(),
            Error::BadDigitCount {
                field: Field::Offset,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_offset_bad_digit() {
        let offset_res = OffsetMinutes::try_from("+4hour".as_bytes());
        assert_matches!(offset_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_invalid_offset_invalid_hour() {
        let offset_res = OffsetMinutes::try_from("-24".as_bytes());
        assert_matches!(
            offset_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: Field::Hour,
                min: _,
                max: _
            }
        );
    }
}
