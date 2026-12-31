# Contract: the Rust interface after this feature

Everything not listed keeps its signature and behaviour from spec 011. Text from these values never shows a key,
code, password, salt or path.

## `kafkade-crypt` (O1 to O4)

```rust
impl KeyHeader {
    /// Accepts the header only if `vault_key` and `app` made it: its `mac`, and for a complete header the password
    /// slot's hash `h`. One refusal, `CryptError::UnlockFailed`, for another key, another app or any change. Doesn't
    /// check for rollback.
    pub fn verify(&self, vault_key: &VaultKey, app: &AppId) -> Result<(), CryptError>;
    /// The password slot's hashing settings and salt; `None` for a recovery-only header.
    pub fn password_settings(&self) -> Option<PasswordSettings>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswordSettings {
    pub settings: HashingSettings,
    pub salt: [u8; 32],
}

impl PartialEq for RecoveryCode { /* constant time over the 16 secret bytes */ }
impl Eq for RecoveryCode {}

impl NewPassword {
    /// The normalized text the key is derived from, lent for strength scoring.
    pub fn as_str(&self) -> &str;
}
```

## `kafkade-store` (M7, M8, O6, O12)

```rust
/// Which of a library's files and leftovers are there, from names only: no key, no file opened (D1).
pub fn present(db: &Path) -> Result<Present, OpenError>;

/// Every name in the library's folder, each in one group (D2).
pub fn folder(db: &Path) -> Result<FolderContents, OpenError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NameKind { LibraryFile, Leftover(Leftover), Lease, Other }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FolderContents {
    pub library_files: Vec<OsString>,
    pub leftovers: Vec<(OsString, Leftover)>,
    pub lease: bool,
    pub other: Vec<OsString>,
}

impl LibraryPaths {
    /// What `file_name`, a name in the library's folder, is, compared as bytes.
    pub fn kind(&self, file_name: &OsStr) -> NameKind;
}

// Only with the `test-support` feature (D6):
impl Present { pub fn new(database: bool, journal: bool, log: bool, log_index: bool, key_check: bool,
                          creating: bool, creating_journal: bool, writing_key_check: bool) -> Present; }
impl Header { pub fn new(application_id: u32, user_version: u32, journal: JournalFormat, has_objects: bool) -> Header; }
impl Inspection { pub fn new(present: Present, key_check: Option<KeyCheckState>, database: Database) -> Inspection; }
```

`Cargo.toml`: `rusqlite = { version = "0.44", default-features = false }` (M8).

## `kafkade-testkit` (O9, O10)

```rust
impl Interruption {
    /// Secrets the run created, worked out in the parent from the run's folder before each scan; wiped after it.
    pub fn secrets_from(self, f: impl Fn(&Path) -> Vec<Vec<u8>> + 'static) -> Interruption;
}

pub mod child {
    /// In the parent: re-runs `test` (from `this_test!()`) as a child with `role` and `dir`, and waits until it is
    /// ready. Dropped: says done and waits for the child to end.
    pub struct Child { /* private */ }
    impl Child { pub fn start(test: &str, role: &str, dir: &Path) -> Child; }
    /// In the child: the role and folder it was started with, or `None` in a normal run.
    pub fn role() -> Option<(String, PathBuf)>;
    /// In the child: tells the parent it holds what it was asked to.
    pub fn ready();
    /// In the child: waits until the parent is done, at most 60 seconds.
    pub fn wait_until_done();
    // Added during T025, for row L34's killed holder:
    impl Child { pub fn kill(self); }
}
```
