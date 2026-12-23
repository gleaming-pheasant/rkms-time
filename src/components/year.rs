use std::ops::Deref;
use std::str::FromStr;

use crate::errors::{Error, Field};

#[derive(Debug, Default, Clone, Copy, Ord, PartialEq, PartialOrd, Eq)]
pub struct Year(i32);

impl Year {
    /// Write this `Year` to the provided datetime buffer, from the provided offset. Returns the
    /// updated offset.
    pub(crate) fn write_to_buf<const N: usize>(
        self,
        buf: &mut [u8; N],
        mut offset: usize,
    ) -> usize {
        const YEAR_MIN_LEN: usize = 4;

        if self.0 < 0 {
            buf[offset] = b'-';
            offset += 1;
        }

        let mut year_buf = core::fmt::NumBuffer::new();
        // Not guaranteed, but implicitly safe here: abs() could panic on i32::MIN, but our
        // constructor methods accepting at most 9-digits prevents this value from being reached.
        let year_bytes = self.abs().format_into(&mut year_buf).as_bytes();
        let year_len = year_bytes.len();

        let pad_len = YEAR_MIN_LEN.saturating_sub(year_len);
        if pad_len > 0 {
            buf[offset..offset + pad_len].fill(b'0');
            offset += pad_len;
        }

        buf[offset..offset + year_len].copy_from_slice(year_bytes);
        offset += year_len;

        offset
    }
}

impl Deref for Year {
    type Target = i32;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<i32> for Year {
    fn from(value: i32) -> Self {
        Self(value)
    }
}

impl From<Year> for i32 {
    fn from(value: Year) -> Self {
        value.0
    }
}

impl TryFrom<&[u8]> for Year {
    type Error = Error;

    /// This will return an error if the provided bytes do not represent a year. Callers should
    /// already have stripped any subsequent month/day/time values.
    ///
    /// This doesn't strictly follow RKMS-ISO8601 or standard ISO8601 values, and allows year values
    /// fewer than 4 digits to not be padded with 0s.
    #[inline]
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let bytes: &[u8] = value;

        let mut is_negative = false;
        let mut digits_start = 0usize;
        let len = bytes.len();

        if len == 0 {
            return Err(Error::bad_digit_count(Field::Year, 1, 9));
        }

        if bytes[0] == b'-' {
            // safety! have checked is not length 0, ix 0 must exist.
            is_negative = true;

            if len == 1 {
                // Now expecting at least 1
                return Err(Error::bad_digit_count(Field::Year, 1, 9));
            }

            digits_start = 1;
        }

        /* Overly cautious panic prevention: reject any year values that have too many digits.
         * Max digit count for an i32 is 10 (plus the '-' sign). By limiting the number of digits
         * parsed to 9, we ensure it doesn't go beyond the 2.1B value that would cause a panic.
         *
         * It should be noted that this may prevent valid years, padded with a lot of zeroes (e.g
         * "0000001066"). In the very unlikely chance that something like this is encountered, we
         * don't want to play nice, anyway.
         *
         * Performing this simple len check is significantly more efficient than performing the
         * `checked` calculations that would be required for every single year encountered if this
         * were to be rewritten to accept these weird and unlikely inputs. */
        if len > 9 + digits_start {
            return Err(Error::year_too_long());
        }

        let mut year = 0i32;

        for digit in &bytes[digits_start..] {
            // b'0' is the byte value of the '0' character, so we're getting the distance from 0 ascii
            // character, which gives us the actual integer size. wrapping prevents overflow, so will
            // return a value closer to 255 if we've received an invalid byte.
            let digit = digit.wrapping_sub(b'0');
            if digit > 9 {
                return Err(Error::invalid_digit());
            }

            year = (year * 10) + i32::from(digit);
        }

        Ok(Self(if is_negative { -year } else { year }))
    }
}

impl<const N: usize> TryFrom<&[u8; N]> for Year {
    type Error = Error;

    /// Accepts fixed-size array references like `"2026".as_bytes()` (&[u8; 4])
    #[inline]
    fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl<const N: usize> TryFrom<[u8; N]> for Year {
    type Error = Error;

    /// Accepts owned fixed-size arrays like `[b'2', b'0', b'2', b'6']` ([u8; 4])
    #[inline]
    fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl FromStr for Year {
    type Err = Error;

    /// Accepts string slices like "2026"
    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.as_bytes())
    }
}

#[cfg(test)]
mod year_tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn test_valid_year_one_digit_no_negative() {
        // Random byte slice to check inline implementations
        let year = *b"09";
        let ry: Year = year.try_into().unwrap();

        assert_eq!(*ry, 9);
    }

    #[test]
    fn test_valid_year_one_digit() {
        let year = "6";
        let ry: Year = year.parse().unwrap();

        assert_eq!(*ry, 6);
    }

    #[test]
    fn test_valid_year_one_digit_negative() {
        // Random as_bytes() to check inline implementations
        let year = "-6".as_bytes();
        let ry = Year::try_from(year).unwrap();

        assert_eq!(*ry, -6);
    }

    #[test]
    fn test_valid_year_multi_digit() {
        let year = "1066";
        let ry: Year = year.parse().unwrap();

        assert_eq!(*ry, 1066);
    }

    #[test]
    fn test_valid_year_multi_digit_padded() {
        let year = "0420";
        let ry: Year = year.parse().unwrap();

        assert_eq!(*ry, 420);
    }

    #[test]
    fn test_valid_year_multi_digit_negative() {
        let year = "-42069";
        let ry: Year = year.parse().unwrap();

        assert_eq!(*ry, -42069);
    }

    #[test]
    fn test_valid_year_multi_digit_negative_padded() {
        let year = "-0403";
        let ry: Year = year.parse().unwrap();

        assert_eq!(*ry, -403);
    }

    #[test]
    fn test_invalid_year_panic_prevention() {
        // Would panic as > i32::MAX if allowed to parse.
        let year = "2247483647"; // 100M > i32::MAX
        let ry_res = Year::from_str(year);

        assert_matches!(ry_res.unwrap_err(), Error::YearTooLong);
    }

    #[test]
    fn test_invalid_year_panic_prevention_negative() {
        // Would panic as > i32::MAX if allowed to parse.
        let year = "-03147483648"; // 1B < i32::MIN
        let ry_res = Year::from_str(year);

        assert_matches!(ry_res.unwrap_err(), Error::YearTooLong);
    }

    #[test]
    fn test_invalid_year_not_enough_digits() {
        let year = "";
        let ry_res = Year::from_str(year);
        assert_matches!(
            ry_res.unwrap_err(),
            Error::BadDigitCount {
                field: Field::Year,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_year_only_negative_digit() {
        let year = "-";
        let ry_res = Year::from_str(year);
        assert_matches!(
            ry_res.unwrap_err(),
            Error::BadDigitCount {
                field: Field::Year,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_year_bad_digit() {
        let year = "202S";
        let ry_res = Year::from_str(year);

        assert_matches!(ry_res.unwrap_err(), Error::InvalidDigit);
    }
}
