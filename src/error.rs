use std::error::Error;
use std::fmt::{Debug, Display, Formatter};

pub enum JoplinError {
    Io(std::io::Error),
    Decode(String),
    Encryption(String),
    Password(String),
    Usage, // TODO: Does not belong in the lib
}

impl Error for JoplinError {}

impl Display for JoplinError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {}", err),
            Self::Decode(err) => write!(f, "decode error: {}", err),
            Self::Encryption(err) => write!(f, "encryption error: {}", err),
            Self::Password(err) => write!(f, "password error: {}", err),
            Self::Usage => write!(f, "usage: joplin-lite <path>"),
        }
    }
}

impl Debug for JoplinError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self, f)
    }
}

impl From<std::io::Error> for JoplinError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for JoplinError {
    fn from(value: serde_json::Error) -> Self {
        Self::Decode(format!("JSON error: {}", value))
    }
}

impl From<base64::DecodeError> for JoplinError {
    fn from(value: base64::DecodeError) -> Self {
        Self::Decode(format!("Base64 error: {}", value))
    }
}

impl From<aes_gcm::Error> for JoplinError {
    fn from(_: aes_gcm::Error) -> Self {
        Self::Encryption(String::from("AES-GCM error"))
    }
}
