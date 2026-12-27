# Contract: the `kafkade-crypt` interface

What apps call. Names are the plan's proposal; the tasks may adjust spelling, never behaviour. The crate re-exports
`zeroize::Zeroizing`, so apps can name the wiping types it returns. Every type that holds a
secret wipes it when dropped, and its `Debug` prints `[redacted]`. Nothing here reads files, the network or the clock.

## Identity and keys

```rust
pub struct AppId(/* validated text */);
impl AppId {
    pub fn new(id: &str) -> Result<AppId, CryptError>;           // 1–32 of a-z, 0-9, '-'
}

pub struct LibraryId([u8; 16]);
impl LibraryId {
    pub fn generate() -> Result<LibraryId, CryptError>;
    pub fn from_bytes(bytes: [u8; 16]) -> LibraryId;
    pub fn as_bytes(&self) -> &[u8; 16];
}

pub struct DatabaseKey(/* 32 bytes, wiped on drop */);
impl DatabaseKey {
    pub fn generate() -> Result<DatabaseKey, CryptError>;       // Standard
    pub fn from_bytes(bytes: &[u8; 32]) -> DatabaseKey;           // copied into wiping memory; the caller wipes its own
    pub fn expose(&self) -> &[u8; 32];                            // to hand to the store's safe opening
}

pub struct VaultKey(/* 32 bytes, wiped on drop */);
impl VaultKey {
    pub fn from_bytes(bytes: &[u8; 32]) -> VaultKey;              // from the device-only Keychain item
    pub fn expose(&self) -> &[u8; 32];                            // to keep in that item; never sent anywhere
    pub fn database_key(&self, app: &AppId, library: &LibraryId) -> DatabaseKey;   // Protected, key_version 1
}
```

## Key check

```rust
pub struct KeyCheck(/* bytes */);
impl KeyCheck {
    pub fn make(key: &DatabaseKey, app: &AppId) -> Result<KeyCheck, CryptError>;   // new random salt
    pub fn to_bytes(&self) -> Vec<u8>;
    pub fn compare(bytes: &[u8], key: &DatabaseKey, app: &AppId) -> KeyCheckResult;
}

pub enum KeyCheckResult { Matches, DoesntMatch, Unreadable, Unsupported }
```

## Recovery code

```rust
pub struct RecoveryCode(/* version and 128-bit secret, wiped on drop */);
impl RecoveryCode {
    pub fn generate() -> Result<RecoveryCode, CryptError>;
    pub fn read_typed(text: &str) -> Result<RecoveryCode, CodeError>;  // lenient as the format allows
    pub fn read_qr(text: &str) -> Result<RecoveryCode, CodeError>;     // exactly KAFKADE:R:<30>
    pub fn display(&self) -> Zeroizing<String>;                        // "XXXXX-XXXXX-…", six groups
    pub fn qr_text(&self) -> Zeroizing<String>;                        // "KAFKADE:R:" + 30 capitals
}

pub enum CodeError {
    CheckTheCode,        // wrong length or character, including U (C2)
    NewerAppNeeded,      // code version 1, 2 or 3 (C3)
    TypingError,         // the 20-bit check fails (C1)
    NotARecoveryCode,    // QR text that isn't exactly 40 characters of the right form (C9)
}
```

`display` and `qr_text` return the secret on purpose, for the screen and the QR code, in a string that is wiped when
dropped. They are the only way out. QR text is read exactly: 40 characters, `KAFKADE:R:` then 30 capitals, with none
of the typing leniency; then the version and the check.

## Passwords and hashing settings

```rust
pub struct NewPassword(/* NFC UTF-8, wiped on drop */);
impl NewPassword {
    pub fn new(text: &str) -> Result<NewPassword, CryptError>;   // ≥ 12 scalar values, ≤ 1,024 bytes
}

pub struct Password(/* NFC UTF-8, wiped on drop */);
impl Password {
    pub fn new(text: &str) -> Result<Password, CryptError>;      // ≤ 1,024 bytes, for unlocking
}

pub struct HashingSettings { /* m_kib, t, p */ }
impl HashingSettings {
    pub const DEFAULT: HashingSettings;                           // plan P3
    pub fn new(m_kib: u32, t: u32, p: u32) -> Result<HashingSettings, CryptError>;  // within the limits
}
```

## Protected key header

```rust
pub struct NewVault {
    pub vault_key: VaultKey,
    pub library_id: LibraryId,
    pub header: KeyHeader,          // complete form
    pub code: RecoveryCode,         // show once, then drop
}

pub fn create_vault(
    app: &AppId, password: &NewPassword, settings: HashingSettings, created_ms: u64,
) -> Result<NewVault, CryptError>;

pub struct Remembered { pub revision: u32, pub commit: [u8; 16] }

pub struct KeyHeader(/* parsed, either form */);
impl KeyHeader {
    pub fn read(bytes: &[u8], app: &AppId) -> Result<KeyHeader, CryptError>;        // either form; not yet trusted
    pub fn read_from_cloud(bytes: &[u8], app: &AppId) -> Result<KeyHeader, CryptError>; // refuses K6
    pub fn to_bytes(&self) -> Vec<u8>;                    // the form it holds
    pub fn recovery_only(&self) -> Vec<u8>;               // what may go to the cloud
    pub fn is_complete(&self) -> bool;
    pub fn library_id(&self) -> LibraryId;
    pub fn revision(&self) -> u32;
    pub fn commit(&self) -> [u8; 16];

    pub fn unlock_with_password(&self, app: &AppId, password: &Password) -> Result<VaultKey, CryptError>;
    pub fn unlock_with_code(&self, app: &AppId, code: &RecoveryCode) -> Result<VaultKey, CryptError>;

    pub fn check_not_older(&self, remembered: &Remembered) -> Result<(), CryptError>;  // K5
    pub fn check_builds_on(&self, current: &KeyHeader) -> Result<(), CryptError>;     // K9

    pub fn with_new_password(
        &self, app: &AppId, vault_key: &VaultKey, password: &NewPassword,
        settings: HashingSettings, changed_ms: u64,
    ) -> Result<KeyHeader, CryptError>;
    pub fn with_new_code(
        &self, app: &AppId, vault_key: &VaultKey, changed_ms: u64,
    ) -> Result<(KeyHeader, RecoveryCode), CryptError>;  // needs the complete form
}
```

`changed_ms` becomes the new revision's `created_ms` (plan Q1).

- **Reading isn't trusting.** `read` checks structure only. `library_id`, `revision` and `commit` are untrusted until
  an unlock of that header succeeds, and an app updates its remembered position only after one.
- **Unlocking doesn't check rollback.** The app calls `check_not_older` before trusting a header, and
  `check_builds_on` before saving a change (K5, K9).
- **One error for each unlock call.** `unlock_with_password`: `UnlockFailed` for a wrong password, a changed or
  foreign slot and a bad `mac` (K2 to K4), after the structural checks; `NeedsCompleteHeader` for a recovery-only
  header, before any hashing. `unlock_with_code`: `CodeDoesntOpen` for a wrong or older code, a changed or foreign
  recovery slot and a bad `mac` (C4, C8, K4).
- **Changes check the vault key first.** `with_new_password` and `with_new_code` return `UnlockFailed`, and make
  nothing, if the vault key doesn't give this header's `mac`. `with_new_password` always returns the complete form.
- **The recovery-only form** is the complete header with `present` 0 and the password slot's contents removed;
  `made_at` and `hash` stay, and `mac` is the same.

## Errors

```rust
#[non_exhaustive]
pub enum CryptError {
    RandomUnavailable,          // the system's random source failed; nothing was made
    InvalidAppId,
    PasswordTooShort,           // a new password under 12 characters
    PasswordTooLong,            // over 1,024 bytes
    SettingsOutOfLimits,        // K1, before any hashing
    Unreadable,                 // wrong marker, lengths or extra bytes
    Unsupported,                // a newer version (K10)
    NotThisApp,                 // another app's or policy's header
    UnlockFailed,               // wrong password, changed slot, hash or mac (K2, K3, K4)
    CodeDoesntOpen,             // a code for another library, or an older code (C4, C8)
    PasswordInCloudForm,        // K6
    RolledBack,                 // K5
    NotCurrent,                 // K9
    NeedsCompleteHeader,        // a password unlock or a new code needs the complete form
    LimitReached,               // a counter reached its limit; counters never wrap (common rules)
}
```

`Display` gives a short fixed sentence for each. No variant carries data, so no error can hold a key, a password, a
code or slot contents (FR-005).
