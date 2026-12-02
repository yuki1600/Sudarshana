//! What can go wrong, as the web server's Python says it (server/app/main.py's handlers).

/// An engine error. Each maps to the answer the Python gives for the same case.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// A ValueError: a search or a date out of range (422 where the route says so, as `_found` does).
    Value(String),
    /// A Swiss Ephemeris error (422, "Swiss Ephemeris: ...").
    Swe(String),
    /// Missing data or module (503), as EphemerisUnavailable.
    Unavailable(String),
    /// The request itself is wrong (422): a field missing, out of its range, of the wrong type.
    Invalid(String),
    /// Not in the engine yet: the caller answers another way (the web: the Python; the desktop: "not offline yet").
    NotPorted(&'static str),
    /// An answer of its own: a status and its detail (404 for a name not in a listing, say).
    Http(u16, String),
    /// An exception no handler of the Python's catches (an OverflowError, an AttributeError): 500 wherever it happens.
    Internal(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Value(m) | Error::Unavailable(m) | Error::Invalid(m) | Error::Internal(m) => f.write_str(m),
            Error::Swe(m) => write!(f, "Swiss Ephemeris: {m}"),
            Error::NotPorted(what) => write!(f, "not in the engine yet: {what}"),
            Error::Http(_, m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<swisseph::Error> for Error {
    fn from(e: swisseph::Error) -> Self {
        Error::Swe(e.0)
    }
}

impl From<jpl_kernel::Error> for Error {
    fn from(e: jpl_kernel::Error) -> Self {
        match e {
            jpl_kernel::Error::OutOfRange(m) | jpl_kernel::Error::NoBody(m) => Error::Value(m),
            jpl_kernel::Error::Kernel(m) => Error::Unavailable(m),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
