use std::fmt;

/// Errors returned while building a presigned URL.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The endpoint URL could not be parsed or uses an unsupported form.
    InvalidEndpoint(String),
    /// The expiry is zero or longer than SigV4 allows (7 days).
    InvalidExpiry(u64),
    /// The HTTP method is not a valid token.
    InvalidMethod(String),
    /// The bucket name cannot be used with the requested addressing style.
    InvalidBucket(String),
    /// A header name or value cannot be signed.
    InvalidHeader(String),
    /// A timestamp string is not in `YYYYMMDDTHHMMSSZ` form.
    InvalidTimestamp(String),
    /// A duration string could not be parsed.
    InvalidDuration(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidEndpoint(m) => write!(f, "invalid endpoint: {m}"),
            Error::InvalidExpiry(s) => {
                write!(
                    f,
                    "invalid expiry {s}s: must be between 1 second and 7 days"
                )
            }
            Error::InvalidMethod(m) => write!(f, "invalid HTTP method {m:?}"),
            Error::InvalidBucket(m) => write!(f, "invalid bucket: {m}"),
            Error::InvalidHeader(m) => write!(f, "invalid header: {m}"),
            Error::InvalidTimestamp(m) => {
                write!(f, "invalid timestamp {m:?}: expected YYYYMMDDTHHMMSSZ")
            }
            Error::InvalidDuration(m) => write!(
                f,
                "invalid duration {m:?}: use seconds or a number with s, m, h or d (e.g. 15m, 7d)"
            ),
        }
    }
}

impl std::error::Error for Error {}
