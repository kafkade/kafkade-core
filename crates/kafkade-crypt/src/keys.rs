//! Library ids and keys ([keys](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#keys)).

use crate::derive::{self, derive};
use crate::{AppId, CryptError, random};
use core::fmt;
use zeroize::Zeroizing;

/// Protected libraries never change their key in place, so their `key_version` is always 1 (D5).
pub(crate) const PROTECTED_KEY_VERSION: u32 = 1;

/// A library's id: 16 random bytes, made with the library and never reused. Not secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LibraryId([u8; 16]);

impl LibraryId {
    /// Makes a new id from the system's random source.
    pub fn generate() -> Result<LibraryId, CryptError> {
        let mut bytes = [0u8; 16];
        random::fill(&mut bytes)?;
        Ok(LibraryId(bytes))
    }

    /// An id the app already has.
    pub fn from_bytes(bytes: [u8; 16]) -> LibraryId {
        LibraryId(bytes)
    }

    /// The id's bytes.
    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// The key that encrypts a library on the device: 32 bytes, wiped when dropped. Standard apps make it at random;
/// Protected apps derive it from the vault key.
pub struct DatabaseKey(Zeroizing<[u8; 32]>);

impl DatabaseKey {
    /// Makes a new key from the system's random source (Standard).
    pub fn generate() -> Result<DatabaseKey, CryptError> {
        let mut key = Zeroizing::new([0u8; 32]);
        random::fill(key.as_mut())?;
        Ok(DatabaseKey(key))
    }

    /// A key the app loaded, such as from the Keychain. The bytes are copied into memory that is wiped when this
    /// is dropped; the caller wipes its own copy.
    pub fn from_bytes(bytes: &[u8; 32]) -> DatabaseKey {
        DatabaseKey(Zeroizing::new(*bytes))
    }

    /// The key's bytes, to hand to the store's safe opening or to the Keychain.
    pub fn expose(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for DatabaseKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DatabaseKey([redacted])")
    }
}

/// A Protected library's vault key: 32 random bytes that the password or the recovery code unlocks. Wiped when
/// dropped.
pub struct VaultKey(Zeroizing<[u8; 32]>);

impl VaultKey {
    pub(crate) fn generate() -> Result<VaultKey, CryptError> {
        let mut key = Zeroizing::new([0u8; 32]);
        random::fill(key.as_mut())?;
        Ok(VaultKey(key))
    }

    pub(crate) fn from_zeroizing(key: Zeroizing<[u8; 32]>) -> VaultKey {
        VaultKey(key)
    }

    /// A vault key the app loaded from its device-only Keychain item. The bytes are copied into memory that is
    /// wiped when this is dropped; the caller wipes its own copy.
    pub fn from_bytes(bytes: &[u8; 32]) -> VaultKey {
        VaultKey(Zeroizing::new(*bytes))
    }

    /// The key's bytes, to keep in the device-only Keychain item. Never send them anywhere.
    pub fn expose(&self) -> &[u8; 32] {
        &self.0
    }

    /// The library's database key: `derive(vault key, library_id, "kafkade/v1/database", key_version)`.
    pub fn database_key(&self, app: &AppId, library: &LibraryId) -> DatabaseKey {
        DatabaseKey(derive(
            self.0.as_ref(),
            library.as_bytes(),
            derive::DATABASE,
            app,
            &PROTECTED_KEY_VERSION.to_be_bytes(),
        ))
    }
}

impl fmt::Debug for VaultKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VaultKey([redacted])")
    }
}
