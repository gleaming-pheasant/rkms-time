two_digit_parser!(struct_name: Month, component: Month, display_name: "month", min: 1, max: 12);

#[cfg(test)]
mod month_tests {
    use std::assert_matches;
    use std::str::FromStr;

    use crate::errors::Error;

    use super::*;

    #[test]
    fn test_valid_month_one_digit() {
        // Random as_bytes() to check inline implementations
        let month = *b"06";
        let rm = Month::try_from(month).unwrap();

        assert_eq!(*rm, 6);
    }

    #[test]
    fn test_valid_month_two_digits() {
        let month = "11";
        let rm: Month = month.parse().unwrap();

        assert_eq!(*rm, 11);
    }

    #[test]
    fn test_invalid_month_not_enough_digits() {
        let month = "1";
        let rm_res = Month::from_str(month);
        assert_matches!(
            rm_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_month_enough_bytes_not_enough_digits() {
        // Random as_bytes() to check inline implementations
        let month = "©".as_bytes();
        let rm_res = Month::try_from(month);

        assert_matches!(rm_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_invalid_month_too_big() {
        let month = "69";
        let rm_res = Month::from_str(month);

        assert_matches!(
            rm_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_month_too_small() {
        let month = "00";
        let rm_res = Month::from_str(month);

        assert_matches!(
            rm_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_month_bad_digit() {
        let month = "ad";
        let rm_res = Month::from_str(month);

        assert_matches!(rm_res.unwrap_err(), Error::InvalidDigit);
    }
}
