two_digit_parser!(struct_name: Hour, component: Hour, display_name: "hour", min: 0, max: 23);

#[cfg(test)]
mod hour_tests {
    use std::assert_matches;
    use std::str::FromStr;

    use crate::errors::Error;

    use super::*;

    #[test]
    fn test_valid_hour_str() {
        let hour = Hour::from_str("23").unwrap();
        assert_eq!(*hour, 23);
    }

    #[test]
    fn test_valid_hour_bytes() {
        let hour = Hour::try_from(*b"03").unwrap();
        assert_eq!(*hour, 3);
    }

    #[test]
    fn test_invalid_hour_too_long() {
        let hour = "365";
        let hour_res = Hour::from_str(hour);

        assert_matches!(
            hour_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_hour_too_short() {
        let hour = "3";
        let hour_res = Hour::from_str(hour);

        assert_matches!(
            hour_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_hour_bad_digit() {
        let hour = "2P";
        let hour_res = Hour::from_str(hour);

        assert_matches!(hour_res.unwrap_err(), Error::InvalidDigit);
    }
}
