/// This macro is used to declare the datetime parts that can be derived from two bytes, taking in
/// their struct name, their display name and, the minimum and maximum values that they can hold
/// (e.g., 1-12 for month, 0-59 for minute, etc).
///
/// Because these are parsable from only two digits, it is assumed the struct is a wrapper around a
/// u8.
macro_rules! two_digit_parser {
    (
        struct_name: $structname:ident,
        component: $component:ident,
        display_name: $displayname:literal,
        min: $min:literal,
        max: $max:literal
    ) => {
        #[derive(Debug, Clone, Copy, Ord, PartialEq, PartialOrd, Eq)]
        pub struct $structname(u8);

        impl $structname {
            /// Write two bytes representing this value to the provided datetime buffer, from the
            /// provided offset. Returns the updated offset.
            ///
            /// This does not prepend or append the value with the required break character (":",
            /// "-").
            pub(crate) fn write_to_buf<const N: usize>(
                &self,
                buf: &mut [u8; N],
                mut offset: usize,
            ) -> usize {
                let mut num_buf = core::fmt::NumBuffer::<u8>::new();
                let bytes = self.0.format_into(&mut num_buf).as_bytes();
                let len = bytes.len();

                let pad_len = 2usize.saturating_sub(len);
                if pad_len > 0 {
                    buf[offset..offset + pad_len].fill(b'0');
                    offset += pad_len;
                }

                buf[offset..offset + len].copy_from_slice(bytes);
                offset += len;
                offset
            }
        }

        impl Default for $structname {
            fn default() -> Self {
                Self($min)
            }
        }

        impl std::ops::Deref for $structname {
            type Target = u8;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl TryFrom<u8> for $structname {
            type Error = crate::errors::Error;

            fn try_from(value: u8) -> Result<Self, Self::Error> {
                if !($min..=$max).contains(&value) {
                    return Err(crate::errors::Error::invalid_field_value(
                        crate::errors::Field::$component,
                        $min as isize,
                        $max as isize,
                    ));
                }

                Ok(Self(value))
            }
        }

        impl TryFrom<u32> for $structname {
            type Error = crate::errors::Error;

            fn try_from(value: u32) -> Result<Self, Self::Error> {
                if !($min as u32..=$max as u32).contains(&value) {
                    return Err(crate::errors::Error::invalid_field_value(
                        crate::errors::Field::$component,
                        $min as isize,
                        $max as isize,
                    ));
                }

                #[allow(clippy::cast_possible_truncation)] // guaranteed within range by above check
                Ok(Self(value as u8))
            }
        }

        impl From<$structname> for u8 {
            fn from(value: $structname) -> Self {
                value.0
            }
        }

        impl TryFrom<&[u8]> for $structname {
            type Error = crate::errors::Error;

            fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
                const MIN: u8 = $min;
                const MAX: u8 = $max;

                if value.len() != 2 {
                    return Err(crate::errors::Error::BadDigitCount {
                        field: crate::errors::Field::$component,
                        min: 2,
                        max: 2,
                    });
                }

                // safety! guaranteed two bytes with len check.
                let d1 = value[0].wrapping_sub(b'0');
                let d2 = value[1].wrapping_sub(b'0');

                if d1 > 9 || d2 > 9 {
                    return Err(crate::errors::Error::InvalidDigit);
                }

                let value = (d1 * 10) + d2;

                if !(MIN..=MAX).contains(&value) {
                    return Err(crate::errors::Error::invalid_field_value(
                        crate::errors::Field::$component,
                        MIN as isize,
                        MAX as isize,
                    ));
                }

                Ok(Self(value))
            }
        }

        impl<const N: usize> TryFrom<&[u8; N]> for $structname {
            type Error = crate::errors::Error;

            /// Accepts fixed-size array references like `"2026".as_bytes()` (&[u8; 4])
            #[inline(always)]
            fn try_from(value: &[u8; N]) -> Result<Self, Self::Error> {
                Self::try_from(value.as_slice())
            }
        }

        impl<const N: usize> TryFrom<[u8; N]> for $structname {
            type Error = crate::errors::Error;

            /// Accepts owned fixed-size arrays like `[b'2', b'0', b'2', b'6']` ([u8; 4])
            #[inline(always)]
            fn try_from(value: [u8; N]) -> Result<Self, Self::Error> {
                Self::try_from(value.as_slice())
            }
        }

        impl std::str::FromStr for $structname {
            type Err = crate::errors::Error;

            /// Accepts string slices like "2026"
            #[inline(always)]
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::try_from(s.as_bytes())
            }
        }
    };
}
