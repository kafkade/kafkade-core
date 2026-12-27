//! The key check kept beside a database, to help tell a wrong key from a damaged file. It is a hint: no result
//! allows creating, resetting or replacing a library
//! ([local library](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)).

use crate::derive::{self, derive};
use crate::{AppId, CryptError, DatabaseKey, random};
use subtle::ConstantTimeEq;

const MARKER: &[u8; 4] = b"KCHK";
const VERSION: u8 = 0;
const LEN: usize = 4 + 1 + 16 + 32;

/// A key check's bytes: `"KCHK" ‖ version u8 ‖ salt[16] ‖ derive(database key, salt, "kafkade/v1/key-check", empty)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyCheck(Vec<u8>);

/// What comparing a key check with a key found. None of these means "make a new library".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCheckResult {
    /// The key check was made from this key.
    Matches,
    /// A well-formed key check, made from another key or for another app.
    DoesntMatch,
    /// Not a key check: wrong marker, wrong length or extra bytes.
    Unreadable,
    /// A newer key check version than this build knows.
    Unsupported,
}

impl KeyCheck {
    /// Makes a key check for `key`, with a new random salt.
    pub fn make(key: &DatabaseKey, app: &AppId) -> Result<KeyCheck, CryptError> {
        let mut salt = [0u8; 16];
        random::fill(&mut salt)?;
        let mut bytes = Vec::with_capacity(LEN);
        bytes.extend_from_slice(MARKER);
        bytes.push(VERSION);
        bytes.extend_from_slice(&salt);
        bytes.extend_from_slice(derive(key.expose(), &salt, derive::KEY_CHECK, app, &[]).as_ref());
        Ok(KeyCheck(bytes))
    }

    /// The bytes to save beside the database.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.0.clone()
    }

    /// Compares saved key-check bytes with a key.
    pub fn compare(bytes: &[u8], key: &DatabaseKey, app: &AppId) -> KeyCheckResult {
        if bytes.get(..4) != Some(MARKER.as_slice()) {
            return KeyCheckResult::Unreadable;
        }
        match bytes.get(4) {
            Some(&version) if version > VERSION => return KeyCheckResult::Unsupported,
            _ => {}
        }
        if bytes.len() != LEN {
            return KeyCheckResult::Unreadable;
        }
        let expected = derive(key.expose(), &bytes[5..21], derive::KEY_CHECK, app, &[]);
        if bool::from(expected.as_ref().ct_eq(&bytes[21..])) {
            KeyCheckResult::Matches
        } else {
            KeyCheckResult::DoesntMatch
        }
    }
}
