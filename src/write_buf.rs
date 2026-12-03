use std::ops::Deref;

#[cfg(feature = "serde")]
use serde::Serialize;

/// This is a placeholder for allowing stack-level buffers to be used as return values from write
/// functionality for `RawDateTime`s. It creates a longer-lived return value that building each
/// string format from a new buffer would allow.
///
/// ONLY write valid UTF-8 bytes to this buffer. Undefined behaviour will occur on calling `as_str`
/// if non-UTF8 bytes are written.
pub struct WriteBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> WriteBuf<N> {
    /// Create a new `WriteBuf` from the provided parts. `len` should be the length of the buffer
    /// that is populated.
    ///
    /// While this won't
    #[inline]
    pub(crate) fn new(buf: [u8; N], len: usize) -> Self {
        Self { buf, len }
    }

    /// Return a slice of this buffer's bytes which are populated. This returns the slice from the
    /// start up until the provided `len`.
    #[inline]
    pub(crate) fn trimmed_slice(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    /// Format this buffer as a string slice up to the provided `len`.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Safety! ONLY write valid UTF-8 bytes. This will result in undefined behaviour if non-UTF8
        // bytes are written.
        unsafe { std::str::from_utf8_unchecked(&self.buf[..self.len]) }
    }
}

impl<const N: usize> Deref for WriteBuf<N> {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl<const N: usize> std::fmt::Display for WriteBuf<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
impl<const N: usize> Serialize for WriteBuf<N> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}
