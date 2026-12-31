#![forbid(unsafe_code)]
//! Shared keys for the kafkade apps, from the
//! [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md): the one key
//! derivation, library ids and keys, the Protected key header, the recovery code and the key check.
//!
//! The crate has no file, network or clock access. Its one contact with the system is its random source,
//! the operating system's, which the format requires. Every format here is at version 0, for test data only.

mod app_id;
mod derive;
mod error;
mod key_check;
mod key_header;
mod keys;
mod password;
mod random;
mod recovery_code;
#[cfg(test)]
mod vector_tests;

pub use app_id::AppId;
pub use error::{CodeError, CryptError};
pub use key_check::{KeyCheck, KeyCheckResult};
pub use key_header::{KeyHeader, NewVault, PasswordSettings, Remembered, create_vault};
pub use keys::{DatabaseKey, LibraryId, VaultKey};
pub use password::{HashingSettings, NewPassword, Password};
pub use recovery_code::RecoveryCode;
pub use zeroize::Zeroizing;
