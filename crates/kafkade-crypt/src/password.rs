//! Passwords and the password-hashing settings
//! ([Protected: the key header](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#protected-the-key-header)).

use crate::CryptError;
use core::fmt;
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

const MAX_BYTES: usize = 1024;
const MIN_NEW_CHARS: usize = 12;

/// The format's limits. The lower ones are provisional until measured on the slowest supported iPhone (spec D2).
pub(crate) const M_KIB: (u32, u32) = (131_072, 262_144);
pub(crate) const T: (u32, u32) = (3, 10);
pub(crate) const P: (u32, u32) = (1, 4);

/// A password typed to unlock: Unicode NFC, then UTF-8, at most 1,024 bytes. Wiped when dropped.
pub struct Password(Zeroizing<Vec<u8>>);

/// A new password: like [`Password`], and at least 12 Unicode scalar values after NFC. An app may ask for more.
pub struct NewPassword(Zeroizing<Vec<u8>>);

fn normalize(text: &str, new: bool) -> Result<Zeroizing<Vec<u8>>, CryptError> {
    let nfc: Zeroizing<String> = Zeroizing::new(text.nfc().collect());
    if nfc.len() > MAX_BYTES {
        return Err(CryptError::PasswordTooLong);
    }
    if new && nfc.chars().count() < MIN_NEW_CHARS {
        return Err(CryptError::PasswordTooShort);
    }
    Ok(Zeroizing::new(nfc.as_bytes().to_vec()))
}

impl Password {
    /// Normalizes and checks a password for unlocking.
    pub fn new(text: &str) -> Result<Password, CryptError> {
        normalize(text, false).map(Password)
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl NewPassword {
    /// Normalizes and checks a new password.
    pub fn new(text: &str) -> Result<NewPassword, CryptError> {
        normalize(text, true).map(NewPassword)
    }

    /// The normalized text the key is derived from, lent for strength scoring: no copy for the app to wipe
    /// (spec 012, O4).
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).expect("normalized from a str, so valid UTF-8")
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password([redacted])")
    }
}

impl fmt::Debug for NewPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NewPassword([redacted])")
    }
}

/// Argon2id settings: memory in KiB, passes, and lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HashingSettings {
    pub(crate) m_kib: u32,
    pub(crate) t: u32,
    pub(crate) p: u32,
}

impl HashingSettings {
    /// The format's lowest settings: 128 MiB, 3 passes, 1 lane (plan P3), until they are measured on
    /// the slowest supported iPhone (spec D2).
    pub const DEFAULT: HashingSettings = HashingSettings {
        m_kib: M_KIB.0,
        t: T.0,
        p: P.0,
    };

    /// Settings within the format's limits, or `SettingsOutOfLimits`.
    pub fn new(m_kib: u32, t: u32, p: u32) -> Result<HashingSettings, CryptError> {
        check(m_kib, t, p)?;
        Ok(HashingSettings { m_kib, t, p })
    }

    /// Memory in KiB.
    pub fn m_kib(&self) -> u32 {
        self.m_kib
    }

    /// Passes.
    pub fn t(&self) -> u32 {
        self.t
    }

    /// Lanes.
    pub fn p(&self) -> u32 {
        self.p
    }
}

pub(crate) fn check(m_kib: u32, t: u32, p: u32) -> Result<(), CryptError> {
    let within = |v: u32, (low, high): (u32, u32)| (low..=high).contains(&v);
    if within(m_kib, M_KIB) && within(t, T) && within(p, P) {
        Ok(())
    } else {
        Err(CryptError::SettingsOutOfLimits)
    }
}
