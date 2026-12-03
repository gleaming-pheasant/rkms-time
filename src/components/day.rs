two_digit_parser!(struct_name: Day, component: Day, display_name: "day", min: 1, max: 31);

#[cfg(test)]
mod day_tests {
    use std::assert_matches;
    use std::str::FromStr;

    use crate::errors::Error;

    use super::*;

    #[test]
    fn test_valid_day_one_digit() {
        let month = "09";
        let rd: Day = month.parse().unwrap();

        assert_eq!(*rd, 9);
    }

    #[test]
    fn test_valid_day_two_digits() {
        let day = "28";
        let rd: Day = day.parse().unwrap();

        assert_eq!(*rd, 28);
    }

    #[test]
    fn test_invalid_day_not_enough_digits() {
        let day = "5";
        let rd_res = Day::from_str(day);
        assert_matches!(
            rd_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_day_enough_bytes_not_enough_digits() {
        let day = "֍";
        let rd_res = Day::from_str(day);

        assert_matches!(rd_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_invalid_day_too_big() {
        let day = "32";
        let rd_res = Day::from_str(day);

        assert_matches!(
            rd_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_day_too_small() {
        let day = "00";
        let rd_res = Day::from_str(day);

        assert_matches!(
            rd_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_day_bad_digit() {
        // Random as_bytes() to check inline implementations
        let day = "2O".as_bytes(); // capital 'o'
        let rd_res = Day::try_from(day);

        assert_matches!(rd_res.unwrap_err(), Error::InvalidDigit);
    }
}
