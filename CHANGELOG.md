# Changelog

All notable changes are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.4.2] - 2027-01-02

`kafkade-store` creates a library with an app's first rows, written in one transaction after the migrations and before the library appears, so a library at the path always has them and an app needs no marker of its own for one without them ([spec 014](specs/014-store-create-first-rows/spec.md)). It adds to the interface and breaks nothing. It fixes no security problem.

### Added

- `kafkade_store::create_with`, `CreateWithError`, `FirstRowsChange` and `CreateError::FirstRowsRefused`: an app's first rows written in one transaction after the migrations, before a new library appears, so a library at the path always has them. A step that fails gives back its own failure; one that ends the transaction or changes the marks, temporary storage or key is refused, and nothing appears ([spec 014](specs/014-store-create-first-rows/spec.md)).

### Changed

- Vault format, version 0: first rows in creating, and rows L46 to L50. No byte changes.

## [0.4.1] - 2027-01-01

`kafkade-store` removes a library under its lease, the database first and the lease's file last, so an app no longer removes the lease's file itself ([spec 013](specs/013-store-remove-library/spec.md)), and on Windows taking a lease waits while its file or folder is being removed. It adds to the interface and breaks nothing. It fixes no security problem.

### Added

- `remove`, `FolderChoice`, `Removed`, `LeaseFile`, `FolderOutcome`, `RemoveError` and `RemovedName`: removing a library under its lease held exclusively, the database first and the lease's file last, and the folder if asked and empty. A stop part way leaves nothing that opens, and removing again finishes ([spec 013](specs/013-store-remove-library/spec.md)).

### Changed

- Taking a lease where the library's folder is being removed reports `LeaseError::File(NotFound)`, as for a missing folder; macOS reported `InvalidInput`.
- Vault format, version 0: removing a library, row L35, and rows L39 to L45. No byte changes.

### Fixed

- On Windows, taking a lease while another process removes its file or its folder waits, instead of failing with an uncategorized error or "access denied"; it then holds the lease, reports busy, or reports the folder gone. A lasting "access denied" is still reported once the wait runs out.

## [0.4.0] - 2026-12-31

The fixes the three pilot apps needed ([spec 011](specs/011-pilot-fixes-store-keychain/spec.md), [spec 012](specs/012-pilot-remaining-fixes/spec.md)). `kafkade-store` holds a library's path with a lease, reports another connection's lock as busy and every SQLite failure by category, classifies a library after a rollback in the same open, and sorts the names in a library's folder; `KafkadeKeychain` says whether a key is there and lists an app's keys without a prompt; `kafkade-crypt` checks a key header with a vault key the app already holds. This breaks apps: errors carry a `SqliteFailure`, `KeychainStore` requires `exists` and `list`, `FaceID.none` is `FaceID.notRequired`, and `FileProtector.inspect` returns a `FolderInspection`. It fixes no security problem.

### Added

- `Opened::header`: the header opening read together with the key's proof, after any repair, so an app classifies a library behind a rollback journal with `header.standing(&set)` in the same open, and refuses by dropping it ([spec 011](specs/011-pilot-fixes-store-keychain/spec.md)).
- `Lease`, `LeaseError` and `LibraryPaths::lease`: a hold on a library's path, exclusive or shared, across processes on one device, through the system's lock on the lease's file. It needs no key, waits up to a limit the app gives, and is released when the process ends.
- `StoreError::Busy` and `StepId`: the migration runner reports another connection's lock as busy, naming the step when it happened while a step ran or committed.
- `SqliteFailure` and `ErrorCategory`: every SQLite failure as its extended code and a category (read-only, out of space, damaged, I/O or other), with the runner's own fixed reason when it refused a step itself. `SqliteFailure::from_code` lets an app build one in its tests.
- `KeychainStore.exists` and `list`, with `ExistsResult` and `ListResult`: whether an item is there, and the names of an app's items under one service and access group, without a prompt and without reading any bytes. `KeychainDouble` and `KeychainConformance` cover both.
- `KeyHeader::verify`: checks a key header with a vault key the app already holds, such as after Face ID, with one refusal for another key, another app or any change; `KeyHeader::password_settings` and `PasswordSettings`: the password slot's hashing settings and salt ([spec 012](specs/012-pilot-remaining-fixes/spec.md)).
- `RecoveryCode` compares in constant time, and `NewPassword::as_str` lends the normalized text for strength scoring.
- `kafkade_store::present`: which library files and leftovers are there, without the key; `kafkade_store::folder`, `LibraryPaths::kind`, `NameKind` and `FolderContents`: every name in a library's folder, sorted into the store's and the app's.
- `kafkade-store`'s `test-support` feature: `Present::new`, `Header::new` and `Inspection::new` for an app's tests.
- `kafkade-testkit`: `Interruption::secrets_from`, for secrets a run creates, and `child`, a second process for tests.
- `coverScenesWhenInactive` and `CoverWindow`: on iOS, one window per scene above every sheet, shown while the scene isn't active.

### Changed

- **Breaking:** `StoreError::StepFailed` is `{ at: StepId, cause: SqliteFailure }`, and `StoreError::Database` and `OpenError::Database` carry a `SqliteFailure` instead of `rusqlite::Error` or a bare code. Errors no longer have a source, and never hold SQL text. `StoreError` is now `Clone`, `Copy`, `PartialEq` and `Eq`.
- **Breaking:** the public `From<rusqlite::Error>` for `StoreError` is removed.
- **Breaking:** `Opened` is `#[non_exhaustive]`.
- **Breaking:** `KeychainStore` requires `exists` and `list`; an app's own conformers add them.
- **Breaking:** `FaceID.none` is `FaceID.notRequired`.
- **Breaking:** `FileProtector.inspect` returns `FolderInspection`: a folder it can't read is `.unreadable`, with the reason, never an empty report.
- **Breaking:** `kafkade-store` turns on none of `rusqlite`'s default features; an app that wants the statement cache turns it on itself.
- Vault format, version 0: the local library rows say how L15 behaves on Windows, where a library another connection holds in exclusive locking mode is reported as needing repair rather than busy. No byte or behaviour changes.
- Vault format, version 0: the lease's file, opening after a rollback, and rows L29 to L36. No byte changes.
- Vault format, version 0: names beside a library, and rows L37 and L38. No byte changes.

## [0.3.0] - 2026-12-29

`kafkade-store` can inspect a library without changing any file, and creates a library that appears only once it is migrated ([spec 010](specs/010-store-inspect-create/spec.md)). This breaks apps that call `create`: it takes the migration set and the creation step, and returns a `CreateError`. It fixes no security problem.

### Added

- `kafkade_store::inspect` reports what is at a library's path: which of the library's files and leftovers are there (`Present`), the key check's state, and the database's state (`Database`), with its `Header` (`application_id`, `user_version`, `JournalFormat`) and its `Standing` against a migration set, from the runner's own classification. It creates, changes and removes nothing.
- `LibraryPaths` names a library's files, and `CREATING`, `WRITING_KEY_CHECK` and `Leftover` name the store's temporary leftovers; only the exact generated names are leftovers.
- `MigrationSet::last_step`, and `RepairReason`, which says why a library needs repair.
- Vault format, version 0: the library's file names and leftovers, creating, inspecting, when an app may reuse a saved key, and rows L21 to L28. No byte changes.

### Changed

- **Breaking:** `create(path, key, app, provider, set, step)` builds and migrates the database under a temporary name, and only then puts it at the path, so a library there has always reached its creation step. It returns a `CreateError` that says what the call left: nothing (`NotCreated`, `Migration`), the library without its key check (`PublishedWithoutKeyCheck`), or both (`Published`). Replace `create(…)` followed by `SET.migrate(…)` with `create(…, &SET, SET.last_step())`.
- Apps serialize their launch and create at one path one at a time; inspecting and opening rely on it.
- Creating removes only the exact leftover names it makes, never another name that starts the same way.

### Fixed

- Opening no longer opens the database file outside SQLite. On Linux and macOS, closing that handle released the locks of connections the app already held on the library, so another process could write at the same time.
- Opening no longer creates `-shm` and `-wal` beside a write-ahead-log library with a stray journal before it decides.

## [0.2.2] - 2026-12-28

`kafkade-store` keeps SQLite's temporary storage in memory, which SQLCipher doesn't encrypt, and refuses database code that can't. Nothing breaks: an app on 0.2.1 with `rusqlite`'s bundled SQLCipher updates without changes, and should drop any `temp_store` setting of its own. It fixes no security problem.

### Changed

- `kafkade-store` keeps SQLite's temporary storage in memory on every connection it opens to a library, including the one it returns, because SQLCipher doesn't encrypt temporary tables and indexes, sorts or statement journals. `create` and `open` refuse database code that always writes temporary storage to files or doesn't report what it does, and a connection where asking for memory didn't hold, as the new `UnsafeEngine::TemporaryFiles`. `rusqlite`'s bundled SQLCipher passes, so apps need no change; they must not change `temp_store` on a library's connection. The migration runner is unchanged.
- Vault format, version 0: the local library refusal rows gain L19 and L20 for these refusals. No byte changes.

## [0.2.1] - 2026-12-28

The release the Phase 1 pilots adopt: the first shared Swift package, `KafkadeKit`, with `KafkadeKeychain` and `KafkadeProtection`, and `kafkade-testkit` with the four shared checks. It also fixes `kafkade-store` on Windows. Nothing breaks: an app on 0.2.0 updates without changes. It fixes no security problem.

### Added

- `kafkade-testkit`, for apps' tests only, and the four shared checks every app passes for Phase 1: nothing readable at rest, no key in files or text, interruptions that leave a library that opens or needs repair and is never missing or replaced, and nothing readable after an interruption. Its scanner searches folders for made-up markers in UTF-8, UTF-16 and file names, and for keys as raw bytes, hexadecimal, base64 and decimal, and fails when it can't read everything; reports hold no scanned content, marker or key. The `kafkade-scan` command runs it on an app's container. Interruption checks run an operation again in a child process and stop it at named points and at repeatable ticks from SQLite's progress handler, then check a witness, scan, and run the test's check. It also has a secrecy check for text and a helper for the shared vector files.
- `KafkadeKit`, the first shared Swift code, for iOS 17 and macOS 14 or later. `KafkadeKeychain` keeps a library's database key, vault key and remembered key header in device-only Keychain items, which never sync, and reports each outcome on its own: found, missing, not available now, cancelled, authentication failed, no longer usable, or another failure. Face ID, when an app asks for it, is set on the item so the system enforces it, and needs a device passcode. `KafkadeProtection` applies the file protection class an app chooses to its library folder, refuses "none", excludes the folder from device backups, reads both back, and covers the app's content in the app switcher. `KafkadeTestSupport` gives apps' tests a Keychain double; it belongs in test targets only. Tested against the real Keychain in the iOS Simulator; the Simulator doesn't enforce Face ID or report file protection classes, so those two haven't yet been checked on a device.

### Changed

- `kafkade-crypt`'s vector tests run through `kafkade-testkit`'s vector helper, and every one of the 147 cases is accounted for. `kafkade-store`'s tests run the shared checks on its own create, open, migration and a save, including stops inside them. Neither crate's interface or behaviour changes.
- Vault format, version 0: the device-only Keychain items are named `database.<library_id>`, `vault.<library_id>` and `header-seen.<library_id>`. No byte changes.

### Fixed

- `kafkade-store`: creating a library failed on Windows, which can't sync a file opened only for reading. The store's tests now also run on Windows. Found by ldgr.
- `kafkade-store`: on Windows, opening a library whose write-ahead log had lost its index file created a new one during the read-only check. It now reports that the library needs repair and changes nothing, as it already did on macOS and Linux. On Windows only, a library another connection holds in exclusive locking mode is also reported as needing repair rather than busy, and isn't repaired while it is held.

## [0.2.0] - 2026-12-27

The first release that lets an app encrypt through shared code: `kafkade-crypt`'s keys and `kafkade-store`'s safe opening. It breaks only code that calls the migration runner's `adopt`, which no app does, so toku and fond update without changes. It fixes no security problem.

### Added

- `kafkade-crypt`, the shared key code, for what Phase 1 needs: the vault format's key derivation, library ids and database keys, the Protected key header with its password and recovery slots, the 30-character recovery code and the key check beside a database. Its formats are version 0, for test data only.
- Test vectors for those keys in `vectors/crypt/`, made by a separate Python program and checked by the Rust tests, including every case the format says must be refused.
- `kafkade-store` opens an encrypted library safely. Creating and opening are separate, and opening never creates. Both refuse, before touching any file, unless SQLCipher is linked, at least 4.21.0, and using the crypto provider the app names. Opening checks read-only first, gives SQLCipher the key without SQL text, compares the key check, and only then opens for writing; every other result leaves the files as they were, and no result creates, resets or replaces a library. A journal is repaired only when the app allows it and the key check matches. Apps turn on the crate's new `sqlcipher` feature with their SQLCipher build. `kafkade-store` now depends on `kafkade-crypt`.

### Changed

- Vault format, version 0: a key header's `created_ms` is the time that revision was made, so a new password or code sets it again. The format didn't say before.
- Vault format, version 0: it now states the widths of the fields in key derivations and in the key header slots' associated data, which it had left to the layouts. No byte changes.
- Vault format, version 0: the key check is a file beside the database, named after it with `.kchk` added, and a new "Local library" table lists the cases opening a library must refuse (L1 to L18). No byte changes.

### Removed

- `kafkade-store`'s `MigrationSet::adopt` and its error, `StoreError::NotAdoptable`. They existed to carry over test libraries made with `refinery`, which no app needs, and no app used them. An unmarked database that already has tables is still refused with `UnmarkedNotEmpty`, changing nothing.

## [0.1.0] - 2026-12-26

The first release with real code: `kafkade-store` and its migration runner, which fond and toku adopt first. It fixes no security problem.

### Added

- `kafkade-store`, the first shared storage code: it applies an app's database migrations in order, each step all or nothing, and keeps its progress inside the database itself, with no extra table. It works on encrypted and plain databases and never handles keys.
- A version check: every 3 hours and after every release, the active apps are checked for Rust and Swift package versions with a known security problem, including packages installed from GitHub. Its results stay private.

### Removed

- The rehearsal packages, `kafkade-rehearsal` and `KafkadeRehearsal`. The rehearsal passed, and versions 0.0.1 and 0.0.2 still contain them.

## [0.0.2] - 2026-12-26

A **rehearsal** release: it practises sending a security fix to every app. The only problem it fixes, KC-2026-001, is pretend.

### Security

- **REHEARSAL, not a real problem:** KC-2026-001 in `kafkade-rehearsal` and `KafkadeKit` 0.0.1 is fixed in 0.0.2. It exists only to practise sending a security fix to every app.

## [0.0.1] - 2026-12-26

A **rehearsal** release: it practises sending a security fix to every app. It fixes no security problem.

### Added

- Vault format specification, version 0: sealed records, keys, recovery codes, backup files and what a reader must refuse. For test data only until it is final.
- Public list of affected and fixed versions in `security/affected.json`. It lists every release, and which security problems each one fixes.
- `kafkade-rehearsal` for Rust and `KafkadeRehearsal` for Swift: packages that do nothing, for rehearsing a security release. Don't use them; they will be removed.
