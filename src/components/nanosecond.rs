//! Fractionsal seconds. Any number of digits between 1 and 9.
use std::ops::Deref;
use std::str::FromStr;

use crate::errors::{Error, Field};

#[derive(Debug, Default, Clone, Copy, Ord, PartialEq, PartialOrd, Eq)]
pub struct Nanoseconds(u32);

impl Nanoseconds {
    /// Write this `Nanoseconds` to the provided datetime buffer, from the provided offset.
    /// Returns the updated offset.
    /* Warning, do not call this with a zero value. */
    pub(crate) fn write_to_buf<const N: usize>(self, buf: &mut [u8; N], offset: usize) -> usize {
        let mut n = self.0;
        let mut digits = [b'0'; 9];
        for d in digits.iter_mut().rev() {
            *d = b'0' + (n % 10) as u8;
            n /= 10;
        }
        // At least one digit is always written; callers only call this when fraction != 0.
        let end = digits.iter().rposition(|&b| b != b'0').map_or(1, |i| i + 1);
        buf[offset..offset + end].copy_from_slice(&digits[..end]);
        offset + end
    }
}

impl Deref for Nanoseconds {
    type Target = u32;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Nanoseconds> for u32 {
    fn from(value: Nanoseconds) -> Self {
        value.0
    }
}

impl TryFrom<u32> for Nanoseconds {
    type Error = Error;

    /// # Errors
    /// If the provided value is `> 999_999_999`.
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value > 999_999_999 {
            return Err(Error::invalid_field_value(
                Field::Fraction,
                0,
                999_999_999,
            ));
        }

        Ok(Self(value))
    }
}

impl TryFrom<&[u8]> for Nanoseconds {
    type Error = Error;

    /// This assumes that the caller has already stripped everything except the raw digits to be
    /// parsed as a u32 value.
    ///
    /// It is simpler than the Year parser, as it doesn't need to handle negative values, but
    /// still adds an extra-cautious panic-preventing limit on the number of digits received: max 9
    /// to prevent risk of overflowing past `u32::MAX` (4,294,967,295).
    ///
    /// This returns an error if no bytes are received, rather than a default value, as zero bytes
    /// cannot be accepted as a fraction.
    #[inline]
    #[allow(clippy::cast_possible_truncation)] // len is guaranteed to be <= 9
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let len = value.len();
        if len == 0 {
            return Err(Error::bad_digit_count(Field::Fraction, 1, 9));
        }

        if len > 9 {
            return Err(Error::fraction_too_long());
        }

        let mut fraction = 0u32;

        for digit in value {
            let digit = digit.wrapping_sub(b'0');
            if digit > 9 {
                return Err(Error::invalid_digit());
            }

            fraction = (fraction * 10) + u32::from(digit);
        }

        // scale by input len, so if starts with `0` fractional value is reduced.
        fraction *= 10u32.pow(9 - len as u32);
        Ok(Self(fraction))
    }
}

impl<const N: usize> TryFrom<&[u8; N]> for Nanoseconds {
    type Error = Error;

    #[inline]
    fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl<const N: usize> TryFrom<[u8; N]> for Nanoseconds {
    type Error = Error;

    #[inline]
    fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl FromStr for Nanoseconds {
    type Err = Error;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.as_bytes())
    }
}

#[cfg(test)]
mod fraction_tests {
    use std::assert_matches;
    use std::str::FromStr;

    use crate::errors::Error;

    use super::*;

    #[test]
    fn test_valid_fraction_single_digit() {
        let fract = Nanoseconds::try_from("6".as_bytes()).unwrap();
        assert_eq!(fract.0, 600_000_000);
    }

    #[test]
    fn test_valid_fraction_multi_digit() {
        let fract = Nanoseconds::from_str("000234").unwrap();
        assert_eq!(fract.0, 234_000);
    }

    #[test]
    fn test_invalid_fraction_too_long() {
        let fract_res = Nanoseconds::try_from("12345678910".as_bytes());
        assert_matches!(fract_res.unwrap_err(), Error::FractionTooLong);
    }

    #[test]
    fn test_invalid_fraction_empty() {
        let fract_res = Nanoseconds::from_str("");
        assert_matches!(
            fract_res.unwrap_err(),
            Error::BadDigitCount {
                field: Field::Fraction,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_fraction_bad_digit() {
        let fract_res = Nanoseconds::try_from(b"5secs"); // "5secs"
        assert_matches!(fract_res.unwrap_err(), Error::InvalidDigit);
    }
}
