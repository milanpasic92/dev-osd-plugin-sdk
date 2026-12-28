// SPDX-License-Identifier: MIT

use std::fmt;

/// Result type used by plugin fetch functions and the host-function wrappers.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can be produced by host-function wrappers or plugin code.
#[derive(Debug)]
pub enum Error {
    /// A plain error message (rendered in the plugin error state by the host).
    Message(String),
    /// A structured error returned by a DevOsd host function (`error` + `message`).
    Host {
        /// Host error code, e.g. `not_allowed`, `invalid_request`, `timeout`, `too_large`,
        /// `network`.
        code: String,
        /// Human-readable description.
        message: String,
    },
    /// The host returned a response that does not match the host function contract.
    InvalidResponse(String),
    /// JSON (de)serialization failed.
    Json(String),
}

impl Error {
    /// Returns the host error code if this is an [`Error::Host`].
    pub fn host_code(&self) -> Option<&str> {
        match self {
            Error::Host { code, .. } => Some(code),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Message(message) => f.write_str(message),
            Error::Host { code, message } => {
                if message.is_empty() {
                    write!(f, "host error: {code}")
                } else {
                    write!(f, "host error ({code}): {message}")
                }
            }
            Error::InvalidResponse(message) => write!(f, "invalid host response: {message}"),
            Error::Json(message) => write!(f, "JSON error: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(value: String) -> Self {
        Error::Message(value)
    }
}

impl From<&str> for Error {
    fn from(value: &str) -> Self {
        Error::Message(value.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Error::Json(value.to_string())
    }
}
