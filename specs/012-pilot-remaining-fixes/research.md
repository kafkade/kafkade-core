# Research: the pilots' remaining shared findings

Each entry answers a question the [plan](plan.md) needed answered. "Verified" means run or read in this repository
on 2026-12-30.

## R1: Checking a key header with a vault key (O1)

**Finding** (read): `KeyHeader` already checks its `mac` with a vault key in the crate-private `verify_mac`, which
unlocking calls after it opens the slot ([`key_header.rs`](../../crates/kafkade-crypt/src/key_header.rs)); a failure
becomes `CryptError::UnlockFailed`.

**Found in T005**: the `mac` covers the recovery-only form only; the password slot's contents are covered by the hash
`h` the `mac` covers ([vault format](../../docs/vault-format.md), "`mac` covers the recovery-only form"). So a check of
the `mac` alone would accept a changed password slot, settings and salt included.

**Decision**: a public `KeyHeader::verify(&self, vault_key, app) -> Result<(), CryptError>` that checks the app, the
`mac`, and for a complete header `h` against the slot's contents, as joining does ("check `mac` and `h`"), with the
same single refusal, `UnlockFailed`, for another key, another app or a changed header. It checks only what unlocking
checks; rollback stays `check_not_older` and `check_builds_on`. It works on a complete or a recovery-only header,
since both carry the same `mac`.

## R2: Reading the hashing settings and salt (O2)

**Finding** (read): the settings (`m_kib`, `t`, `p`) and the 32-byte salt are the first 44 bytes of the password
slot's contents, kept as `password_contents: Option<[u8; CONTENTS_LEN]>`; a recovery-only header has `None`. The
vault format keeps the contents on the device; they aren't secret ([vault format](../../docs/vault-format.md), the
password slot).

**Decision**: `KeyHeader::password_settings(&self) -> Option<PasswordSettings>`, a small `Copy` value with
`HashingSettings` and the salt, `None` for a recovery-only header. Built from the bytes reading already validated.

## R3: Comparing recovery codes (O3)

**Finding** (read): `RecoveryCode` holds `Zeroizing<[u8; 16]>`; `subtle::ConstantTimeEq` is already a dependency and
used in `recovery_code.rs`.

**Decision**: `PartialEq` and `Eq` for `RecoveryCode` through `ct_eq` on the 16 bytes. No `Hash`, no ordering.

## R4: The normalized new password (O4)

**Finding** (read): `NewPassword` holds the NFC-normalized UTF-8 bytes in `Zeroizing<Vec<u8>>`, crate-private.

**Decision**: `NewPassword::as_str(&self) -> &str`, a borrow of those bytes (valid UTF-8 by construction), so the app
scores the same text without a copy it must wipe. `Debug` stays redacted.

## R5: The keyless report and the folder sort (O6, M7)

**Finding** (read): `inspect` builds `Present` from names only (`inspect::present`), then needs the key for the key
check and the database. `LibraryPaths::leftover` classifies one name by bytes.

**Decisions**:

- `kafkade_store::present(db) -> Result<Present, OpenError>`: the same name reading `inspect` does, with no key and no
  file opened (D1). `inspect` calls it, so both agree by construction.
- `LibraryPaths::kind(&self, file_name) -> NameKind` (`LibraryFile`, `Leftover(Leftover)`, `Lease`, `Other`), and
  `kafkade_store::folder(db) -> Result<FolderContents, OpenError>`, which lists the folder once and sorts every name
  by bytes, never following a link or converting a name. A look-alike is `Other`.
- Format (D2): the store's names are a closed list; every other name is the app's.

## R6: `rusqlite`'s default features (M8)

**Finding** (verified: the default list): `rusqlite` 0.44's defaults are `cache` (the prepared-statement cache, which brings `hashlink`)
and `ffi-sqlite-wasm-rs` (wasm targets only). `kafkade-store` never uses `prepare_cached`.

**Decision**: `rusqlite = { version = "0.44", default-features = false }` in `kafkade-store`; its dev-dependencies keep
what the tests need. An app that wants the cache turns it on itself. Checked by a `cargo tree` step: with the store
alone, no `cache` or `hashlink`. The build check runs in T002: `scripts/check-store-features.sh` builds an app crate
with `rusqlite`'s defaults off. Before the change it found `rusqlite feature "cache"`; after it, `rusqlite` has no
features at all (verified 2026-12-30, and the script fails on the old line).

## R7: The window-level cover (M9, D4)

**Finding** (read): `coverWhenInactive` is a view modifier, so a sheet presented over the view sits above its cover.
ldgr solved this with its own window above all sheets.

**Decision**: on iOS, `coverScenesWhenInactive { Cover() }`, applied once to the app's root view, finds the view's
`UIWindowScene` and keeps one extra `UIWindow` for that scene, at a level above alerts, hidden while the scene is
active and shown while it isn't. Sheets and full-screen covers belong to the app's own window, so the extra window
covers them. The decision of when to show stays `shouldCover(_:)`. On the Mac, it applies the existing modifier, which
covers each window; a sheet on the Mac is part of its window's presentation, so the app applies the modifier to the sheet's content, and the documentation says so. A controller type holds the window, so a hosted test drives it without a real scene change.

## R8: An unreadable folder (M10, D5)

**Finding** (read): `FileProtector.inspect` returns `[:]` when the folder isn't a folder or can't be listed; only this
repository's tests call it.

**Decision**: `inspect` returns `FolderInspection`: `.inspected([URL: Inspection])` or `.unreadable(Unreadable)`, with
`Unreadable` `.missing`, `.notAFolder` or `.failed(Int)`. The documentation says: the Simulator reads every class back
as `nil`; the Mac applies no protection class and reports backup exclusion only.

## R9: Recording secrets an interruption run creates (O9)

**Finding** (read): after each stop the parent scans the run's folder with the secrets given before the run
(`Interruption::scan`), then the check runs in a child.

**Decision**: `Interruption::secrets_from(f)`, where `f: Fn(&Path) -> Vec<Vec<u8>>` runs in the parent before each
scan, on the run's folder, such as deriving the vault key from the run's key header with the made-up password. Its
secrets join the fixed ones for that scan only, and are wiped after. They never appear in a report, as fixed secrets
don't.

## R10: A second process for tests (O10)

**Finding** (read): `tests/common/mod.rs` and `tests/lease.rs` each re-run the test binary as a child with
environment variables and signal files. `kafkade-testkit` doesn't depend on SQLite or `kafkade-store`.

**Decision**: a generic `kafkade_testkit::child` module: the parent's `Child::start(test, role, dir)` re-runs the
named test with a role and waits for it to say ready; the child's test reads `child::role()`, does its holding,
calls `child::ready()` and `child::wait_until_done()`. Dropping the parent's `Child` tells it to finish and waits; a
panicking test drops it too. No SQLite in the testkit; the app's child test opens its own library. This repository's
store tests move onto it, so the helper is used as apps will use it.

## R11: Building inspection values in tests (O12, D6)

**Decision**: a `test-support` feature in `kafkade-store` adds `Present::new`, `Header::new`, `Inspection::new`
(fields as arguments), and `Database` is already an enum the app can build except for `DoesntOpen(OpenError)`, which
stays buildable. Without the feature, none exist. The conventions say to turn it on in `[dev-dependencies]` only.

## R12: Renaming `FaceID.none` (O8, D3)

**Decision**: `FaceID.notRequired`, with no deprecated alias: an alias named `none` would keep the ambiguity, and
`v0.4.0` already breaks callers.

## R13: Where each documentation item goes (FR-015)

| Item | Place |
| --- | --- |
| M6 | `docs/conventions.md` "Using a release", Swift: put the access group in an Info.plist key from the entitlement, read it at launch, refuse to start if missing or unexpanded |
| M10 | `FileProtector` documentation and the conventions: what the Simulator and the Mac can check |
| M11 | `kafkade-testkit` README, "What points and ticks reach": install the progress handler before a `create` that migrates; a handler every N instructions misses short statements, so tests tick on every instruction |
| O7 | `FaceID`'s documentation: why "current biometry or the passcode" isn't offered: the passcode would undo what `currentBiometry` protects, so it is `userPresence` in effect |
| O11 | `kafkade-testkit` README: the characters a point name may use, with `.` as the separator |
| O13 | `kafkade-testkit` README, the scan: secrets are checked in every encoding, so a value that appears in file names, such as a library id, isn't a secret; check names exactly instead |
| O14 | `docs/conventions.md`, Swift: `KafkadeTestSupport` brings its own static copy of `KafkadeKeychain` into a hosted test target; don't pass its types between the app and the test bundle (D7) |
| O15 | `docs/conventions.md`: keys crossing Swift and Rust: Rust wraps them in a zeroizing owner before checking them; Swift keeps key `Data` only for one call, since it can't wipe it reliably |
| O16 | `docs/conventions.md` "Using a release": an Apple app with Linux CI names `Provider::OpenSsl` and vendored OpenSSL under `cfg(not(target_vendor = "apple"))`; in a workspace with several crates, Cargo can unify an OpenSSL SQLCipher into the Apple build, so name the provider per target |
| O17 | `kafkade-store` crate docs and `Library::repair_key_check`: classify the library first, then repair the key check, so a refused library gets no new key check |
| O18 | `docs/conventions.md` launch: `create` makes no folder; an app that names folders after the library makes the folder before saving the key, so a stop never leaves a key no folder names |
| O19 | `KeychainStore`'s documentation: the intended test seam is `KeychainDouble` or the app's own conformer |
| O20 | `kafkade-store` crate docs "Opening after a rollback": compare a refused library through SQLite, not byte for byte, since the rollback writes new IVs |
