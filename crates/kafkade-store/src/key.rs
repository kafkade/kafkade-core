//! Giving SQLCipher the key. The only module in this crate that allows unsafe code (spec 005, plan P1).
//!
//! The key goes to SQLCipher's key call, never through SQL text, in SQLCipher's raw-key form: `x'`, 64 lowercase
//! hexadecimal digits, `'`. Given the 32 bytes as they are, SQLCipher would treat them as a passphrase and derive a
//! key from them, which the format doesn't allow.

#![allow(unsafe_code)]

use crate::outcome::OpenError;
use kafkade_crypt::DatabaseKey;
use rusqlite::Connection;

/// Gives SQLCipher the key for the connection's `main` database. Must run before anything reads the database.
#[cfg(feature = "sqlcipher")]
pub(crate) fn apply(conn: &Connection, key: &DatabaseKey) -> Result<(), OpenError> {
    use zeroize::Zeroizing;
    const HEX: &[u8; 16] = b"0123456789abcdef";

    let mut raw = Zeroizing::new(Vec::with_capacity(67));
    raw.extend_from_slice(b"x'");
    for byte in key.expose() {
        raw.push(HEX[usize::from(byte >> 4)]);
        raw.push(HEX[usize::from(byte & 0x0f)]);
    }
    raw.push(b'\'');
    let len = std::ffi::c_int::try_from(raw.len()).expect("67 fits in a C int");

    // SAFETY: `handle` returns the live connection that `conn` owns, and it stays open for the whole call, because
    // `conn` is borrowed for it. Nothing else uses the handle meanwhile: `Connection` isn't `Sync`.
    let handle = unsafe { conn.handle() };
    // SAFETY: `handle` is a live connection; the name is a NUL-terminated C string literal; `raw` is `len` readable
    // bytes that outlive the call. SQLCipher copies the key into its own memory before returning.
    let rc = unsafe {
        rusqlite::ffi::sqlite3_key_v2(handle, c"main".as_ptr(), raw.as_ptr().cast(), len)
    };
    if rc == rusqlite::ffi::SQLITE_OK {
        Ok(())
    } else {
        Err(OpenError::Database(
            crate::outcome::SqliteFailure::from_code(rc),
        ))
    }
}

/// Without the `sqlcipher` feature there is no key call to make.
#[cfg(not(feature = "sqlcipher"))]
pub(crate) fn apply(_conn: &Connection, _key: &DatabaseKey) -> Result<(), OpenError> {
    Err(OpenError::UnsafeEngine(
        crate::outcome::UnsafeEngine::KeySupportNotBuilt,
    ))
}
