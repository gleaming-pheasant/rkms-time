two_digit_parser!(struct_name: Minute, component: Minute, display_name: "minute", min: 0, max: 59);

#[cfg(test)]
mod minute_tests {
    use std::assert_matches;
    use std::str::FromStr;

    use crate::errors::Error;

    use super::*;

    #[test]
    fn test_valid_minute_single_digit_str() {
        let minute = Minute::from_str("09").unwrap();
        assert_eq!(*minute, 9);
    }

    #[test]
    fn test_valid_minute_multi_digit_byte() {
        let minute = Minute::try_from("59".as_bytes()).unwrap();
        assert_eq!(*minute, 59);
    }

    #[test]
    fn test_invalid_minute_too_big() {
        let minute_res = Minute::try_from("99".as_bytes());
        assert_matches!(
            minute_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_minute_too_many_digits() {
        let minute_res = Minute::try_from("7".as_bytes());
        assert_matches!(
            minute_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_minute_too_few_digits() {
        let minute_res = Minute::from_str("789");
        assert_matches!(
            minute_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_minute_invalid_digit() {
        let minute_res = Minute::try_from("S9".as_bytes());
        assert_matches!(minute_res.unwrap_err(), Error::InvalidDigit);
    }
}
