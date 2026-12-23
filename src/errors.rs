/// The fields of a datetime. For returning the component part that caused an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    FullDateTime,
    Year,
    Month,
    Day,
    Time,
    Hour,
    Minute,
    Second,
    Fraction,
    Offset,
    Joined,
}

impl std::fmt::Display for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Field::FullDateTime => write!(f, "full datetime"),
            Field::Year => write!(f, "year"),
            Field::Month => write!(f, "month"),
            Field::Day => write!(f, "day"),
            Field::Time => write!(f, "time"),
            Field::Hour => write!(f, "hour"),
            Field::Minute => write!(f, "minute"),
            Field::Second => write!(f, "second"),
            Field::Fraction => write!(f, "fractional seconds"),
            Field::Offset => write!(f, "offset"),
            Field::Joined => write!(f, "rkms joined date"),
        }
    }
}

/// Errors that can be raised when parsing datetime values.
#[derive(Debug)]
pub enum Error {
    /// A field had too many digits, e.g. a month with three digits.
    BadDigitCount {
        field: Field,
        min: usize,
        max: usize,
    },
    /// The end date was earlier than the start date in a joined date range.
    DateOrdering,
    FractionTooLong,
    /// Attempted to define fractional seconds without defining seconds.
    FractionWithoutSeconds,
    /// A field value contained a character that was not a valid for that location, e.g. a non-numeric
    /// value in a field or an unexpected separator.
    InvalidDigit,
    /// A field value was outside of the valid range for that field, e.g. a day of 32.
    InvalidFieldValue {
        field: Field,
        min: isize,
        max: isize,
    },
    NotADate,
    #[cfg(feature = "oracle")]
    OracleYearOutOfRange,
    YearTooLong,
}

impl Error {
    /// Creates an error for a field with an invalid number of digits.
    pub(crate) fn bad_digit_count(field: Field, min: usize, max: usize) -> Self {
        Self::BadDigitCount { field, min, max }
    }

    pub(crate) fn date_ordering() -> Self {
        Self::DateOrdering
    }

    /// Creates an error for fractional seconds that contain too many digits.
    pub(crate) fn fraction_too_long() -> Self {
        Self::FractionTooLong
    }

    /// Creates an error for fractional seconds without a seconds field.
    pub(crate) fn fraction_without_seconds() -> Self {
        Self::FractionWithoutSeconds
    }

    /// Creates an error for an invalid digit or separator.
    pub(crate) fn invalid_digit() -> Self {
        Self::InvalidDigit
    }

    /// Creates an error for a field value outside its valid range.
    pub(crate) fn invalid_field_value(field: Field, min: isize, max: isize) -> Self {
        Self::InvalidFieldValue { field, min, max }
    }

    /// Creates an error for a value that does not represent a valid date.
    pub(crate) fn not_a_date() -> Self {
        Self::NotADate
    }

    /// Creates an error for a year that contains too many digits.
    pub(crate) fn year_too_long() -> Self {
        Self::YearTooLong
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::BadDigitCount { field, min, max } => {
                write!(
                    f,
                    "invalid {field} digit count, expecting between {min} and {max}"
                )
            }
            Error::DateOrdering => write!(f, "end date is earlier than start date"),
            Error::FractionTooLong => {
                write!(f, "Fractional seconds can be at most 9 digits.")
            }
            Error::FractionWithoutSeconds => {
                write!(f, "Cannot define fractional seconds without seconds")
            }
            Error::InvalidDigit => write!(f, "contains an invalid digit"),
            Error::InvalidFieldValue { field, min, max } => {
                write!(f, "{field} can only be between {min} and {max}")
            }
            Error::NotADate => write!(f, "could be parsed, but is not a valid date"),
            #[cfg(feature = "oracle")]
            Error::OracleYearOutOfRange => {
                f.write_str("year is out of range for Oracle, expecting between -4713 to 9999")
            }
            Error::YearTooLong => write!(f, "years can be at most 9 digits."),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}
