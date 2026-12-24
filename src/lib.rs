//! You probably shouldn't be here.
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::Serialize;
#[cfg(feature = "serde")]
use serde::de::{self, Deserialize, Visitor};

#[macro_use]
mod macros;

mod components;
mod errors;
mod joined;
mod write_buf;

pub use components::{Day, Hour, Minute, Month, Nanoseconds, OffsetMinutes, RawTime, Second, Year};
pub use errors::Error;
use errors::Field; // private, for representation only
pub use joined::RkmsJoinedDates;
pub use write_buf::WriteBuf;

// 9 digits each for variable length fields year and fractional. must be enforced in constructors.
pub(crate) const MAX_DT_STR_LEN: usize = "-YYYYYYYYY-MM-DDThh:mm:ss.fffffffff+hh:mm".len();
/// As with [`MAX_DT_STR_LEN`], but as it's for output rather than input values, removes the
/// offset hours/minutes to reduce allocation sizes.
pub(crate) const MAX_DT_OUT_STR_LEN: usize = "-YYYYYYYYY-MM-DDThh:mm:ss.fffffffff".len();

/// For quickly checking how far down the datetime string we need to output RKMS-ISO8601 values.
/// Once stored in the database - because postgres requires padding everything past the year when
/// not set - this is the best way we can derive the intended precision for the output (i.e. if
/// everything is default past the month "01T00:00:00" etc, assume we only need the month "2026-08",
/// if second is not default, even if everything else was default, assume this was added with
/// intent; "0000-01-01T00:00:01").
#[derive(Debug, Eq, PartialEq)]
enum Precision {
    Year,
    Month,
    Day,
    Time,
    Second,
}

/// The full datetime representation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RawDateTime {
    year: Year,    // 4 bytes
    month: Month,  // 1 byte
    day: Day,      // 1 byte
    time: RawTime, // 9 bytes
}

impl RawDateTime {
    /// Create a new `RawDateTime` from its parts.
    ///
    /// # Errors
    /// If any of the provided values are out of range (e.g. month > 12, day > 31, hour > 23, etc.).
    /// This includes validation of days within months (e.g. 02-30 returns an error, 02-29 returns
    /// an error unless the year is a leap year).
    #[allow(clippy::too_many_arguments)] // what else you gonna do, make a builder?!
    pub fn new(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        mins: u8,
        secs: u8,
        nanoseconds: u32,
        offset_minutes: i16,
    ) -> Result<Self, Error> {
        let dt = Self {
            year: year.into(),
            month: month.try_into()?,
            day: day.try_into()?,
            time: RawTime {
                hour: hour.try_into()?,
                mins: mins.try_into()?,
                secs: secs.try_into()?,
                nanos: nanoseconds.try_into()?,
                offset_minutes: offset_minutes.try_into()?,
            },
        };

        if !dt.is_valid() {
            return Err(Error::not_a_date());
        }

        Ok(dt)
    }

    /// This function returns `true` if a date is a valid date.
    ///
    /// It validates by month and leap-year.
    ///
    /// This function alone is not entirely valid; it doesn't perform min-max checks on individual
    /// parts (e.g. doesn't check month between 1 and 12). Instead, it relies on the rest of the
    /// crate's private constructors to guarantee that.
    pub(crate) fn is_valid(&self) -> bool {
        // In order slice of the maximum number of days for each month. Not leap years, these come
        // later in case we can't return early on this array.
        const MAX_DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let max_days_this_month = MAX_DAYS[*self.month as usize - 1]; // minus one as zero-indexed.

        if *self.day <= max_days_this_month {
            return true;
        }

        // leap year check, if Feb AND 29 AND is_leap_year, returns true.
        // Slow path, last chance saloon.
        *self.month == 2 && *self.day == 29 && self.is_leap_year()
    }

    /// Tests leap year rules exactly; one every four years, apart from centries regardless, unless
    /// it is every 400 years.
    fn is_leap_year(&self) -> bool {
        *self.year % 4 == 0 && (*self.year % 100 != 0 || *self.year % 400 == 0)
    }

    /// Format this `RawDateTime` in a format suitable for casting as a postgres `timestamp` (where
    /// at least "YYYY-MM-DD" is provided, regardless of whether the MM and DD are default values,
    /// postgres will default the remainder).
    #[inline]
    #[must_use]
    pub fn to_postgres_string(&self) -> String {
        let buf = self.to_postgres_buffer();
        buf.as_str().to_string()
    }

    /// Format this `RawDateTime` in a format suitable for casting as a postgres `timestamp` (where
    /// at least "YYYY-MM-DD" is provided, regardless of whether the MM and DD are default values,
    /// postgres will default the remainder).
    /*  As with other functionality in this module, it attempts to balance performance and
    readability. Bytes are written, but declared using UTF-8 byte values, so the functionality
    remains almost as it would for manipulating strings, but without the overhead of character
    validation. */
    #[inline]
    #[must_use]
    pub fn to_postgres_buffer(&self) -> WriteBuf<MAX_DT_OUT_STR_LEN> {
        let mut buf = [0u8; MAX_DT_OUT_STR_LEN];
        let mut cursor = 0usize;

        cursor = self.year.write_to_buf(&mut buf, cursor);

        // Month
        buf[cursor] = b'-';
        cursor += 1;
        cursor = self.month.write_to_buf(&mut buf, cursor);

        // Day
        buf[cursor] = b'-';
        cursor += 1;
        cursor = self.day.write_to_buf(&mut buf, cursor);

        // A non-default fraction implies seconds were set (e.g. "00:00:00.5"), even if whole
        // seconds are zero.
        let has_secs =
            self.time.secs != Second::default() || self.time.nanos != Nanoseconds::default();

        // hh:mm must always be written if any time part is set, otherwise a seconds-only time
        // (e.g. "00:00:05") would be written as an invalid "YYYY-MM-DD:05".
        if has_secs || self.time.hour != Hour::default() || self.time.mins != Minute::default() {
            buf[cursor] = b'T';
            cursor += 1;

            // Hour
            cursor = self.time.hour.write_to_buf(&mut buf, cursor);

            //Minute
            buf[cursor] = b':';
            cursor += 1;
            cursor = self.time.mins.write_to_buf(&mut buf, cursor);

            if has_secs {
                buf[cursor] = b':';
                cursor += 1;

                cursor = self.time.secs.write_to_buf(&mut buf, cursor);

                if self.time.nanos != Nanoseconds::default() {
                    buf[cursor] = b'.';
                    cursor += 1;

                    cursor = self.time.nanos.write_to_buf(&mut buf, cursor);
                }
            }
        }

        /* offset isn't written here, as postgres is defined without an offset, so it would be
         * ignored completely.
         * Not publicly documented, but assumption is that if a user is defining an offset, they
         * would want the value displaying in the declared offset anyway (i.e. not risk dates
         * rolling to be in UTC timezone). */

        WriteBuf::new(buf, cursor)
    }

    #[inline]
    #[must_use]
    pub fn to_rkms_iso8601_string(&self) -> String {
        let buf = self.to_rkms_iso8601_buffer();
        buf.as_str().to_string()
    }

    /// Write this `RawDateTime` to a buffer suitable for export as an RKMS-ISO8601/W3CDTF string.
    ///
    /// Because we're expecting to retrieve this data from a postgres database, assumes the intended
    /// precision of the datetime format based on default values set (see [`Precision`] for notes
    /// and examples).
    ///
    /// This function matches the inferred precision and returns a shorter string early if required.
    #[must_use]
    pub fn to_rkms_iso8601_buffer(&self) -> WriteBuf<MAX_DT_OUT_STR_LEN> {
        let precision =
            if self.time.secs != Second::default() || self.time.nanos != Nanoseconds::default() {
                Precision::Second
            } else if self.time.hour != Hour::default() || self.time.mins != Minute::default() {
                Precision::Time
            } else if self.day != Day::default() {
                Precision::Day
            } else if self.month != Month::default() {
                Precision::Month
            } else {
                Precision::Year
            };

        let mut buf = [0u8; MAX_DT_OUT_STR_LEN];
        let mut cursor = 0usize;
        cursor = self.year.write_to_buf(&mut buf, cursor);

        if precision == Precision::Year {
            return WriteBuf::new(buf, cursor);
        }

        // must have at least a month
        buf[cursor] = b'-';
        cursor += 1;
        cursor = self.month.write_to_buf(&mut buf, cursor);

        if precision == Precision::Month {
            return WriteBuf::new(buf, cursor);
        }

        buf[cursor] = b'-';
        cursor += 1;
        cursor = self.day.write_to_buf(&mut buf, cursor);

        if precision == Precision::Day {
            return WriteBuf::new(buf, cursor);
        }

        // time must ALWAYS have hh:mm as a minimum.
        buf[cursor] = b'T';
        cursor += 1;
        cursor = self.time.hour.write_to_buf(&mut buf, cursor);
        buf[cursor] = b':';
        cursor += 1;
        cursor = self.time.mins.write_to_buf(&mut buf, cursor);

        if precision == Precision::Time {
            return WriteBuf::new(buf, cursor);
        }

        buf[cursor] = b':';
        cursor += 1;
        cursor = self.time.secs.write_to_buf(&mut buf, cursor);

        // Second is last precision (reached if either whole or fractional seconds are set), so add
        // fractional seconds if they're not default, then return.
        if self.time.nanos != Nanoseconds::default() {
            buf[cursor] = b'.';
            cursor += 1;
            cursor = self.time.nanos.write_to_buf(&mut buf, cursor);
        }

        // Again, offset excluded. See notes in `to_postgres_buffer` for why.

        WriteBuf::new(buf, cursor)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for RawDateTime {
    /// Unlike `Serialize`, which differs based on the intended destination (DataCite/posgtres/
    /// interal API), `Deserialize` is safe to derive, because the `TryFrom` and `FromStr` are very
    /// accepting in the date formats they can parse (accept both years down to full datetime with
    /// fractional seconds and offset).
    /* This particular Deserialize method does require manually invoking for the DataCite target, as
    that must also be able to deserialize dates with trailling or leading "/" characters. */
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct RawDateTimeVisitor;

        impl<'de> Visitor<'de> for RawDateTimeVisitor {
            type Value = RawDateTime;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a W3CDTF/RKMS-ISO8601 formatted date time")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                RawDateTime::try_from(v.trim().as_bytes())
                    .map_err(|e| de::Error::custom(e.to_string()))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                RawDateTime::try_from(v.trim().as_bytes())
                    .map_err(|e| de::Error::custom(e.to_string()))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                RawDateTime::try_from(v.trim().as_bytes())
                    .map_err(|e| de::Error::custom(e.to_string()))
            }
        }

        deserializer.deserialize_str(RawDateTimeVisitor)
    }
}

#[cfg(feature = "oracle")]
impl oracle::sql_type::FromSql for RawDateTime {
    fn from_sql(val: &oracle::SqlValue<'_>) -> oracle::Result<Self> {
        let ts = val.get::<oracle::sql_type::Timestamp>()?;
        Self::try_from(ts).map_err(|e| oracle::Error::new(oracle::ErrorKind::Other, e.to_string()))
    }
}

#[cfg(feature = "oracle")]
impl oracle::sql_type::ToSql for RawDateTime {
    fn oratype(&self, _conn: &oracle::Connection) -> oracle::Result<oracle::sql_type::OracleType> {
        // 9 = fractional second precision, matching `Nanoseconds`.
        Ok(oracle::sql_type::OracleType::Timestamp(9))
    }

    fn to_sql(&self, val: &mut oracle::SqlValue) -> oracle::Result<()> {
        let ts = oracle::sql_type::Timestamp::try_from(*self)
            .map_err(|e| oracle::Error::new(oracle::ErrorKind::Other, e.to_string()))?;
        val.set(&ts)
    }
}

#[cfg(feature = "oracle")]
impl oracle::sql_type::ToSqlNull for RawDateTime {
    fn oratype_for_null(
        _conn: &oracle::Connection,
    ) -> oracle::Result<oracle::sql_type::OracleType> {
        // 9 = fractional second precision, matching `Nanoseconds`.
        Ok(oracle::sql_type::OracleType::Timestamp(9))
    }
}

#[cfg(feature = "oracle")]
impl TryFrom<oracle::sql_type::Timestamp> for RawDateTime {
    type Error = Error;

    fn try_from(value: oracle::sql_type::Timestamp) -> Result<Self, Self::Error> {
        Ok(Self {
            year: value.year().into(),
            month: value.month().try_into()?,
            day: value.day().try_into()?,
            time: RawTime {
                hour: value.hour().try_into()?,
                mins: value.minute().try_into()?,
                secs: value.second().try_into()?,
                nanos: value.nanosecond().try_into()?,
                offset_minutes: 0.try_into()?,
            },
        })
    }
}

#[cfg(feature = "oracle")]
impl TryFrom<RawDateTime> for oracle::sql_type::Timestamp {
    type Error = Error;

    fn try_from(value: RawDateTime) -> Result<Self, Self::Error> {
        oracle::sql_type::Timestamp::new(
            i32::from(value.year),
            u8::from(value.month).into(),
            u8::from(value.day).into(),
            u8::from(value.time.hour).into(),
            u8::from(value.time.mins).into(),
            u8::from(value.time.secs).into(),
            value.time.nanos.into(),
            // can be the only possible error returned, all other fields within oracle ranges.
        )
        .map_err(|_| Error::OracleYearOutOfRange)
    }
}

impl Ord for RawDateTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.year
            .cmp(&other.year)
            .then(self.month.cmp(&other.month))
            .then(self.day.cmp(&other.day))
            .then(self.time.cmp(&other.time))
    }
}

impl PartialOrd for RawDateTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(feature = "serde")]
impl Serialize for RawDateTime {
    /// Defaults to the `rkms_iso8601` buffer format, as it includes fewer fields (therefore, fewer
    /// assumed). Destinations - like postgres - which require at least YYYY-MM-DD most manually
    /// make use of `to_postgres_buffer()` instead.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let buf = self.to_rkms_iso8601_buffer();
        let s = buf.as_str();

        serializer.serialize_str(s)
    }
}

impl TryFrom<&[u8]> for RawDateTime {
    type Error = Error;

    /// This doesn't trim the whitspace bytes, but the `FromStr` implementation for `RawDateTime`
    /// does. Fewer errors are likely to be encountered - however rare - if `FromStr` is used to
    /// pass the values to here.
    /* REMEMBER: len() is sized (from 1), idx is 0-indexed. */
    #[inline]
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let len = value.len();
        let mut idx = 0usize;

        if len == 0 || len > MAX_DT_STR_LEN {
            return Err(Error::bad_digit_count(
                Field::FullDateTime,
                1,
                MAX_DT_OUT_STR_LEN,
            ));
        }

        if value[0] == b'-' {
            idx += 1;
        }

        while idx < len && value[idx] != b'-' {
            idx += 1;
        }

        let year = Year::try_from(&value[0..idx])?;

        let mut datetime = Self {
            year,
            ..Default::default()
        };

        // End of buffer
        if idx == len {
            return Ok(datetime);
        }
        idx += 1; // not end, so skip past current '-' idx

        let month_start = idx;

        while idx < len && value[idx] != b'-' {
            idx += 1;
        }

        let month = Month::try_from(&value[month_start..idx])?;
        datetime.month = month;

        if idx == len {
            return Ok(datetime);
        }
        idx += 1; // not end, so skip past current '-' idx

        let day_start = idx;

        while idx < len && value[idx] != b'T' && value[idx] != b' ' {
            idx += 1;
        }

        let day = Day::try_from(&value[day_start..idx])?;
        datetime.day = day;

        // early return on an invalid date - before time parsing - to check it's actually a vaild
        // date.
        if !datetime.is_valid() {
            return Err(Error::not_a_date());
        }

        if idx == len {
            return Ok(datetime);
        }

        if value[idx] != b'T' && value[idx] != b' ' {
            return Err(Error::InvalidDigit);
        }

        idx += 1; // Skip past the time separator

        if idx == len {
            return Err(Error::InvalidDigit); // hanging time indicator, but no time.
        }

        // This will error if the remaining bytes cannot be parsed as a time.
        let time = RawTime::try_from(&value[idx..])?;
        datetime.time = time;

        Ok(datetime)
    }
}

impl<const N: usize> TryFrom<&[u8; N]> for RawDateTime {
    type Error = Error;

    /// Accepts fixed-size array references like `"2026-08-12".as_bytes()` (&[u8; 10])
    #[inline]
    fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl<const N: usize> TryFrom<[u8; N]> for RawDateTime {
    type Error = Error;

    /// Accepts owned fixed-size arrays
    #[inline]
    fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
        Self::try_from(value.as_slice())
    }
}

impl FromStr for RawDateTime {
    type Err = Error;

    /// Trims the `&str` before attempting to convert them to a `RawDateTime` from bytes.
    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bytes = s.trim().as_bytes();
        Self::try_from(bytes)
    }
}

#[cfg(test)]
mod raw_datetime_tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn test_valid_datetime_year_only() {
        let dt = RawDateTime::try_from("0248".as_bytes()).unwrap();
        assert_eq!(*dt.year, 248);
    }

    #[test]
    fn test_negative_zero_no_panic() {
        let date_res = RawDateTime::try_from(b"-0");
        assert!(date_res.is_ok());
    }

    #[test]
    fn test_valid_datetime_date_only() {
        let dt = RawDateTime::try_from("-0086-12-01".as_bytes()).unwrap();
        assert_eq!(*dt.day, 1);
        assert_eq!(*dt.month, 12);
        assert_eq!(*dt.year, -86);
    }

    #[test]
    fn test_invalid_datetime_empty() {
        let dt_res = RawDateTime::try_from(&[]);
        assert_matches!(
            dt_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_one_dash() {
        let dt_res = RawDateTime::from_str("-");
        assert_matches!(
            dt_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_double_dash() {
        let dt_res = RawDateTime::try_from("--".as_bytes());
        assert_matches!(
            dt_res.unwrap_err(),
            Error::BadDigitCount {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_bad_month() {
        let dt_res = RawDateTime::try_from("-0069-29".as_bytes());
        assert_matches!(
            dt_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_bad_day() {
        let dt_res = RawDateTime::try_from("-0069-11-00".as_bytes());
        assert_matches!(
            dt_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_trailing_time() {
        let dt_res = RawDateTime::try_from("-0069-11-01T".as_bytes());
        assert_matches!(dt_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_invalid_datetime_bad_hour() {
        let dt_res = RawDateTime::try_from("-0069-11-01 24:00".as_bytes());
        assert_matches!(
            dt_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_bad_minute() {
        let dt_res = RawDateTime::try_from("-0069-11-01T13:99".as_bytes());
        assert_matches!(
            dt_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_bad_seconds() {
        let dt_res = RawDateTime::try_from("-0069-11-01 13:13:99".as_bytes());
        assert_matches!(
            dt_res.unwrap_err(),
            Error::InvalidFieldValue {
                field: _,
                min: _,
                max: _
            }
        );
    }

    #[test]
    fn test_invalid_datetime_fraction_no_seconds() {
        let dt_res = RawDateTime::try_from("-0069-11-01T13:13,12345".as_bytes());
        assert_matches!(dt_res.unwrap_err(), Error::FractionWithoutSeconds);
    }

    #[test]
    fn test_invalid_datetime_random_bytes() {
        let dt_res = RawDateTime::try_from([123, 84, 210, 231, 145, 255, 255, 212, 142]);
        assert_matches!(dt_res.unwrap_err(), Error::InvalidDigit);
    }

    #[test]
    fn test_write_postgres_date_only_all_manual() {
        let date = RawDateTime::from_str("2026-08-13").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-08-13");
    }

    #[test]
    fn test_write_postgres_date_only_with_defaults_and_padding() {
        let date = RawDateTime::try_from("-420".as_bytes()).unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "-0420-01-01");
    }

    #[test]
    fn test_write_postgres_date_hhmm_hour_default() {
        let date = RawDateTime::from_str("2026-08-13T00:15").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-08-13T00:15");
    }

    #[test]
    fn test_write_postgres_date_hhmmss() {
        let date = RawDateTime::from_str("2026-08-13 00:15:59").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-08-13T00:15:59");
    }

    #[test]
    fn test_write_postgres_date_hhmmssfff() {
        let date = RawDateTime::from_str("2026-08-13 00:15:59,01234").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-08-13T00:15:59.01234");
    }

    #[test]
    fn test_write_postgres_date_hhmmssfffffffff() {
        let date = RawDateTime::from_str("2026-08-13 00:15:59,123456789").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-08-13T00:15:59.123456789");
    }

    #[test]
    fn test_write_postgres_seconds_only_writes_hhmm() {
        let date = RawDateTime::from_str("2026-01-01T00:00:05").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-01-01T00:00:05");
    }

    #[test]
    fn test_write_postgres_fraction_with_zero_seconds() {
        let date = RawDateTime::from_str("2026-01-01T00:00:00.5").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "2026-01-01T00:00:00.5");
    }

    #[test]
    fn test_write_rkms_fraction_with_zero_seconds() {
        let date = RawDateTime::from_str("2026-01-01T00:00:00.5").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "2026-01-01T00:00:00.5");
    }

    #[test]
    fn test_write_postgres_the_year_zero() {
        let date = RawDateTime::from_str("0").unwrap();
        let buf = date.to_postgres_buffer();

        assert_eq!(buf.as_str(), "0000-01-01");
    }

    #[test]
    fn test_year_cant_panic_on_i32_min_abs() {
        let min = i32::MIN;
        let date_res = RawDateTime::try_from(min.to_string().as_bytes());

        assert_matches!(date_res.unwrap_err(), Error::YearTooLong);
    }

    #[test]
    fn test_write_rkms_year_only_negative() {
        let date = RawDateTime::from_str("-2069").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "-2069");
    }

    #[test]
    fn test_write_rkms_year_only_with_padding() {
        let date = RawDateTime::try_from("420".as_bytes()).unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "0420");
    }

    #[test]
    fn test_write_rkms_date_hhmm_default_to_minute() {
        let date = RawDateTime::from_str("2009-01-01T00:15").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "2009-01-01T00:15");
    }

    #[test]
    fn test_write_rkms_date_hhmmss() {
        let date = RawDateTime::try_from("-0059-05-19 12:12:12".as_bytes()).unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "-0059-05-19T12:12:12");
    }

    #[test]
    fn test_write_rkms_date_hhmmssfff() {
        let date = RawDateTime::from_str("2026-08-13 00:15:59,123").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "2026-08-13T00:15:59.123");
    }

    #[test]
    fn test_write_rkms_date_hhmmssfffffffff() {
        let date = RawDateTime::from_str("2026-08-13 00:15:59,001234567").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "2026-08-13T00:15:59.001234567");
    }

    #[test]
    fn test_write_rkms_the_year_zero() {
        let date = RawDateTime::from_str("0").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "0000");
    }

    #[test]
    fn test_write_rkms_the_year_month_only_random_year_size() {
        let date = RawDateTime::try_from("-040-12".as_bytes()).unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "-0040-12");
    }

    #[test]
    fn test_write_rkms_the_year_month_day_only() {
        let date = RawDateTime::from_str("00-01-15").unwrap();
        let buf = date.to_rkms_iso8601_buffer();

        assert_eq!(buf.as_str(), "0000-01-15");
    }

    // Previous tests only year and month only guarantee that the valid date parsing works when
    // default month and day are used.
    #[test]
    fn test_valid_parsing_invalid_date_date_only() {
        let date_res = RawDateTime::try_from("2026-02-29".as_bytes());
        assert_matches!(date_res.unwrap_err(), Error::NotADate);
    }

    #[test]
    fn test_valid_parsing_invalid_date_full_datetime() {
        let date_res = RawDateTime::from_str("2005-06-31T12:07:34"); // only 30 days in June.
        assert_matches!(date_res.unwrap_err(), Error::NotADate);
    }

    #[test]
    fn test_valid_parsing_valid_date_leap_year() {
        let date_res = RawDateTime::try_from("1912-02-29".as_bytes());
        assert!(date_res.is_ok());
    }
}
