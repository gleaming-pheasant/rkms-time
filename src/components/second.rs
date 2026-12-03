two_digit_parser!(struct_name: Second, component: Second, display_name: "second", min: 0, max: 59);

#[cfg(test)]
mod second_tests {
    use std::assert_matches;
    use std::str::FromStr;

    use crate::errors::Error;

    use super::*;

    #[test]
    fn test_valid_second_single_digit_str() {
        let second = Second::from_str("02").unwrap();
        assert_eq!(*second, 2);
    }

    #[test]
    fn test_valid_second_multi_digit_byte() {
        let second = Second::try_from("45".as_bytes()).unwrap();
        assert_eq!(*second, 45);
    }

    #[test]
    fn test_invalid_second_too_big() {
        let second_res = Second::try_from("80".as_bytes());
        assert_matches!(
            second_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_second_too_many_digits() {
        let second_res = Second::try_from("1".as_bytes());
        assert_matches!(
            second_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_second_too_few_digits() {
        let second_res = Second::from_str("7891011");
        assert_matches!(
            second_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_second_invalid_digit() {
        let second_res = Second::try_from("SS".as_bytes());
        assert_matches!(second_res.unwrap_err(), Error::InvalidDigit);
    }
}
