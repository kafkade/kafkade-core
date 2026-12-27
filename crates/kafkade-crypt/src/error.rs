//! Errors. No variant carries data, so an error can never hold a key, a password, a code or a slot's
//! contents (FR-005).

use core::fmt;

/// Why an operation on keys, a key header or a password was refused.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CryptError {
    /// The system's random source failed. Nothing was made.
    RandomUnavailable,
    /// The app id isn't 1 to 32 characters from `a-z`, `0-9` and `-`.
    InvalidAppId,
    /// A new password has fewer than 12 Unicode scalar values after NFC.
    PasswordTooShort,
    /// A password is longer than 1,024 bytes.
    PasswordTooLong,
    /// Password-hashing settings are outside the format's limits. Refused before any hashing (K1).
    SettingsOutOfLimits,
    /// The bytes aren't the expected format: wrong marker, lengths that don't add up, or extra bytes.
    Unreadable,
    /// A newer version of the format than this build knows (K10).
    Unsupported,
    /// Another app's header, or another key policy's.
    NotThisApp,
    /// The password didn't unlock the header, or the header was changed (K2, K3, K4).
    UnlockFailed,
    /// The recovery code doesn't open this library (C4, C8).
    CodeDoesntOpen,
    /// A key header from the cloud carries the password slot's contents (K6).
    PasswordInCloudForm,
    /// A key header older than one this device has seen, or the same revision with another commit (K5).
    RolledBack,
    /// A change built on a header that isn't the current one (K9).
    NotCurrent,
    /// A password unlock or a new recovery code needs the complete header, with the password slot's contents.
    NeedsCompleteHeader,
    /// A counter reached its limit. Counters never wrap: move to a new library instead.
    LimitReached,
}

impl fmt::Display for CryptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::RandomUnavailable => "the system's random source isn't available",
            Self::InvalidAppId => "the app id isn't valid",
            Self::PasswordTooShort => "the new password is too short",
            Self::PasswordTooLong => "the password is too long",
            Self::SettingsOutOfLimits => {
                "the password-hashing settings are outside the allowed limits"
            }
            Self::Unreadable => "the data can't be read",
            Self::Unsupported => "the data needs a newer version of this app",
            Self::NotThisApp => "the data belongs to another app",
            Self::UnlockFailed => "the password didn't unlock the library",
            Self::CodeDoesntOpen => "this code doesn't open this library",
            Self::PasswordInCloudForm => "a key header from the cloud holds a password slot",
            Self::RolledBack => "the key header is older than one already seen",
            Self::NotCurrent => "the change isn't built on the current key header",
            Self::NeedsCompleteHeader => "this needs the complete key header",
            Self::LimitReached => "a counter reached its limit; move to a new library",
        })
    }
}

impl std::error::Error for CryptError {}

/// Why a recovery code couldn't be read. The format's four messages map to these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeError {
    /// Wrong length or character, including `U` (C2). Message: "Check the code".
    CheckTheCode,
    /// The code's version isn't 0 (C3). Message: "This code needs a newer version of the app".
    NewerAppNeeded,
    /// The check characters don't match (C1). Message: "There's a typing error".
    TypingError,
    /// QR text that isn't exactly a recovery code (C9).
    NotARecoveryCode,
}

impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CheckTheCode => "check the code",
            Self::NewerAppNeeded => "this code needs a newer version of the app",
            Self::TypingError => "there's a typing error",
            Self::NotARecoveryCode => "this isn't a recovery code",
        })
    }
}

impl std::error::Error for CodeError {}
