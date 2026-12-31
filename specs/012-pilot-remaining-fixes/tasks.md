# Tasks: Fix the pilots' remaining shared findings before v0.4.0

**Input**: Design documents from `/specs/012-pilot-remaining-fixes/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implemented on 2026-12-30 (#60), and released as `v0.4.0` on 2026-12-31 (#62). The spec is accepted with D1 to D7, and the plan with the format wording in
[contracts/format.md](contracts/format.md). Implementation authorized when the maintainer ran `/speckit-implement`.

**Tests**: Included. The spec's rows L37 and L38 are tests, and SC-002 to SC-005 are test results. In each story the
tests are written first and fail before the code is written.

**Organization**: By user story, after the format wording and the one change every build depends on (`rusqlite`'s
features). User Stories 1 to 3 are P1; 4 and 5 are P2. The stories touch different packages and can run side by side.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait.

## Path Conventions

- Paths are in this repository: `crates/`, `swift/`, `docs/`, `specs/012-pilot-remaining-fixes/`.
- Tasks cite the [vault format](../../docs/vault-format.md), the [contracts](contracts/) and
  [data-model.md](data-model.md) instead of repeating them.
- Test data is made up: `test-app`, fixed made-up keys, passwords and codes, temporary folders, test Keychain groups.
- "Both builds" means `cargo test --locked` and the same with `--features sqlcipher-tests`.

---

## Phase 1: Setup

- [x] T001 In `docs/vault-format.md` "Local library": add "Names beside a library" after the lease's file paragraph, and rows L37 and L38 after L36, worded exactly as in [contracts/format.md](contracts/format.md) (spec FR-006; accepted by the maintainer with the plan on 2026-12-30). Run `npm run lint:markdown` (verified: "Names beside a library" and rows L37 and L38 added as worded in contracts/format.md; `npm run lint:markdown` passed)

---

## Phase 2: Foundational

- [x] T002 In `crates/kafkade-store/Cargo.toml`: `rusqlite = { version = "0.44", default-features = false }` for the normal dependency ([research R6](research.md#r6-rusqlites-default-features-m8)); dev-dependencies keep their features. In `.github/workflows/ci.yml`'s Rust job, a step that builds a small crate in a temporary folder, depending on `kafkade-store` by path with `rusqlite = { default-features = false }`, and fails if `cargo tree -e features` for that crate shows `rusqlite feature "cache"`; run it once locally and record the output in research R6. Both builds and `cargo +1.91 check --locked` pass (FR-008) (verified: `kafkade-store` takes `rusqlite` with `default-features = false`; the check is `scripts/check-store-features.sh`, run by CI's Rust job, which fails on the old line and passes on the new; plain 178 and SQLCipher 285 passed; both Clippy runs, `cargo +1.91 check`, `cargo deny check` and `cargo fmt --check` passed)
- [x] T003 **Maintainer**: commit T001 and T002, push, and run CI on the branch (verified: committed as c4e4e4b; CI run 52924096456 passed)

---

## Phase 3: User Story 1 - A Protected app works with its key header without its own crypto code (Priority: P1) 🎯 MVP

**Goal**: `KeyHeader::verify`, `password_settings`, `RecoveryCode` equality, `NewPassword::as_str`
([research R1 to R4](research.md#r1-checking-a-key-header-with-a-vault-key-o1)).

**Independent Test**: `cargo test --locked -p kafkade-crypt`.

### Tests for User Story 1

- [x] T004 [US1] In `crates/kafkade-crypt/tests/lifecycle.rs`: `verify` accepts a complete and a recovery-only header with the vault key that made it, and refuses with `UnlockFailed` another library's vault key, another app id, and each header with one byte changed; a typed code whose check symbols catch a typo is refused by `read_typed` before any comparison; `password_settings` equals the settings and salt the header was made with, and is `None` for `recovery_only()` read back (`data-model.md` PasswordSettings.settings, PasswordSettings.salt). In `crates/kafkade-crypt/tests/properties.rs`: two codes from the same text compare equal, two generated codes don't; `NewPassword::new` of a password with combining characters has `as_str()` equal to its NFC form. These fail until T005 to T007 (verified: in `tests/lifecycle.rs` rather than splitting with properties.rs: a_header_is_checked_with_the_vault_key_that_made_it (every readable one-bit change refused, password slot included), a_header_gives_its_hashing_settings_and_salt, recovery_codes_compare_by_their_secret (with a typo refused by read_typed), a_new_password_lends_its_normalized_text; they failed to build before T005)
- [x] T005 [P] [US1] In `crates/kafkade-crypt/src/key_header.rs`: `verify` over `verify_mac`, mapping to `CryptError::UnlockFailed`; `PasswordSettings` and `password_settings` from the password slot's contents (`data-model.md` PasswordSettings.settings, PasswordSettings.salt); export `PasswordSettings` from `crates/kafkade-crypt/src/lib.rs`. Documentation: what `verify` checks and doesn't (rollback) (verified: `verify` checks the app, the `mac` and, for a complete header, `h`, because the `mac` covers only the recovery-only form (research R1, corrected); `password_settings` and `PasswordSettings`, exported; documentation says to trust settings only after `verify` or an unlock)
- [x] T006 [P] [US1] In `crates/kafkade-crypt/src/recovery_code.rs`: `PartialEq` and `Eq` through `ct_eq` on the secret bytes; no `Hash` or ordering (verified: `PartialEq` and `Eq` through `ct_eq`; no `Hash` or ordering)
- [x] T007 [P] [US1] In `crates/kafkade-crypt/src/password.rs`: `NewPassword::as_str`, borrowing the normalized bytes; `Debug` unchanged (verified: `as_str` borrows the normalized bytes; `Debug` still redacted)
- [x] T008 [US1] In `crates/kafkade-crypt/tests/lifecycle.rs` or its secrecy checks: `Debug` of `PasswordSettings`, `RecoveryCode` and `NewPassword` shows no made-up password, code or vault key (SC-003). `cargo test --locked -p kafkade-crypt` and `scripts/check-crypt-deps.sh` pass; no new dependency (verified: the new tests check `Debug` of `PasswordSettings` and `NewPassword` hold no made-up password; `RecoveryCode`'s `Debug` is unchanged; `cargo test --locked -p kafkade-crypt` passed; `scripts/check-crypt-deps.sh` matches; clippy clean)

**Checkpoint**: ldgr's S1, S4, S5 and S8 need no code of its own.

---

## Phase 4: User Story 2 - An app finds its files beside a library without guessing (Priority: P1)

**Goal**: `present`, `LibraryPaths::kind`, `folder` ([research R5](research.md#r5-the-keyless-report-and-the-folder-sort-o6-m7)).

**Independent Test**: rows L37 and L38.

### Tests for User Story 2

- [x] T009 [P] [US2] Create `crates/kafkade-store/tests/folder.rs` (both builds): L37. A folder with each library file, each kind of leftover, the lease's file, app files (`library.db.khdr`, `notes.txt`) and look-alikes (an uppercase leftover suffix, a short suffix, `library.db.leasex`, `library.dbx`): `folder` puts each name in exactly one group (`data-model.md` NameKind, FolderContents); `LibraryPaths::kind` agrees name by name; on Linux (`cfg(target_os = "linux")`; macOS refuses such names), a name that isn't valid UTF-8 is `Other`. These fail until T011 (verified: `tests/folder.rs`: l37_each_name_is_sorted_exactly_once_and_only_exact_names_are_the_store_s, a_missing_folder_is_not_found, and the Linux-only name that isn't text; the uppercase look-alike became a non-hexadecimal one, because a disk that ignores case makes it the real leftover; failed to build before T011)
- [x] T010 [P] [US2] In `crates/kafkade-store/tests/inspect.rs` (SQLCipher): L38. For every state the file's tests build, `kafkade_store::present` equals `inspect`'s `present`, and the snapshot is unchanged; a missing folder is what `inspect` reports for it (verified: `tests/inspect.rs`'s `inspected()` helper now checks `present` equals `inspect`'s `present` with the snapshot unchanged, in every state the file builds; l38_a_missing_folder_reports_nothing_present_without_the_key)

### Implementation for User Story 2

- [x] T011 [US2] In `crates/kafkade-store/src/files.rs`: `NameKind`, `LibraryPaths::kind` and `FolderContents`, and a `folder` function that lists the folder once, never following links or converting names (`data-model.md` NameKind, FolderContents), as [contracts/rust.md](contracts/rust.md#kafkade-store-m7-m8-o6-o12) says (verified: `NameKind`, `LibraryPaths::kind`, `FolderContents` and `folder` in files.rs; one listing, no links followed, no file opened, names compared as bytes)
- [x] T012 [US2] In `crates/kafkade-store/src/inspect.rs`: make the name reading public as `present(db)`, which `inspect` calls (`data-model.md` Present without a key); export `present`, `folder`, `NameKind` and `FolderContents` from `crates/kafkade-store/src/lib.rs`. T009 and T010 pass in both builds (verified: `present(db)` shares `present_at` with `inspect`; exported with `folder`, `NameKind`, `FolderContents`; plain 93 and SQLCipher 198 passed; clippy clean in both builds)
- [x] T013 [US2] In `crates/kafkade-store/src/lib.rs` (crate docs): a "Names" section: the store's names, `folder` and `kind`, and `present` for a Protected app before unlocking (verified: crate docs "Names" section; `cargo doc` and doc tests pass)

**Checkpoint**: rook's `library_folder_contents` and ldgr's keyless name checks can go.

---

## Phase 5: User Story 3 - The shared code builds and behaves the same on every app (Priority: P1)

**Goal**: `FaceID.notRequired`, `FolderInspection`, `coverScenesWhenInactive` ([research R7, R8, R12](research.md)).

**Independent Test**: `swift test` and the hosted tests.

### Tests for User Story 3

- [x] T014 [P] [US3] In `swift/Tests/KafkadeProtectionTests/FileProtectorTests.swift`: with the fake file system, `inspect` of a missing path is `.unreadable(.missing)`, of a file `.unreadable(.notAFolder)`, of a folder whose listing throws `.unreadable(.failed(code))`, and of a readable folder `.inspected` with today's report (`data-model.md` FolderInspection). Existing assertions move to `.inspected`. In `swift/TestHost/Tests/ProtectionHostedTests.swift`, the same for a real folder (verified: `FileProtectorTests` anUnreadableFolderIsNeverAnEmptyReport (missing, not a folder, a listing that fails) and the existing tests through `.inspected`; hosted aRealUnreadableFolderIsReportedSo; the fake file system gained `exists` and `failListing`)
- [x] T015 [P] [US3] In `swift/TestHost/Tests/` (new `CoverWindowTests.swift`, added to the host's sources in `swift/TestHost/project.yml` if they aren't globbed): with the host's scene, the cover window controller is hidden while the scene is active, and shown above a presented sheet's window level while it isn't; its root shows the given cover; with two scenes, each keeps its own cover window. In `swift/Tests/KafkadeProtectionTests/CoverTests.swift`: `shouldCover` unchanged (verified: hosted `CoverWindowTests.swift` (globbed by `sources: [Tests]`): theCoverWindowCoversAPresentedSheetWhileTheSceneIsntActive, which waits for the presentation before checking the sheet's window, and twoCoverWindowsAreIndependent. The host app has one scene, so two scenes are covered by two independent windows; one per root view follows from the design. `shouldCover` unchanged)
- [x] T016 [P] [US3] Rename every use of `FaceID`'s `none` case in `swift/Sources/`, `swift/Tests/` and `swift/TestHost/Tests/` to `.notRequired`; `Optional.none` is unaffected; the tests fail to build until T017 (verified: the one test use, in `SystemKeychainTests.swift`, renamed; every other use is in Sources, renamed by T017)

### Implementation for User Story 3

- [x] T017 [US3] In `swift/Sources/KafkadeKeychain/KeychainItem.swift`: `case notRequired` replaces `case none`, with defaults updated; `SystemKeychain.protection(for:)` matches it (`data-model.md` FaceID) (verified: `case notRequired`, the four defaults, `SystemKeychain` and `KeychainDouble` renamed; no `none` case remains; `swift build` clean)
- [x] T018 [US3] In `swift/Sources/KafkadeProtection/FileProtector.swift`: `Unreadable`, `FolderInspection`, and `inspect` returning it (`data-model.md` FolderInspection), as [contracts/swift.md](contracts/swift.md#kafkadeprotection-m9-m10) says. T014 passes (verified: `Unreadable`, `FolderInspection`, `inspect` returning it, `exists` in the file-system protocol; documentation says what the Simulator and the Mac check; `swift test` 27 passed)
- [x] T019 [US3] In `swift/Sources/KafkadeProtection/` (new `CoverWindow.swift`): `coverScenesWhenInactive`; on iOS a controller that keeps one `UIWindow` per `UIWindowScene` above alert level, shown by `shouldCover(_:)`, found from the root view; on the Mac, `coverWhenInactive` ([research R7](research.md#r7-the-window-level-cover-m9-d4)). `swift build`, `swift test`, the package tests in the Simulator, and T015 in the hosted tests pass (verified: `CoverWindow.swift`: `CoverWindow` (public, so hosted tests drive it; added to contracts/swift.md) above alert level, cover modal for VoiceOver, never key; `coverScenesWhenInactive` finds the scene and keeps one per root view; the Mac falls back to `coverWhenInactive`. `swift test`, the package tests in the Simulator and the hosted tests (15 passed, iPhone 17, iOS 26.5) pass. A first hosted run couldn't launch the host ("Busy") while another project's tests ran; it passed once they ended. After review: the holder keeps the current phase, which creating the window applies, so a window created late can't stay shown over an active scene; `updateUIView` passes the latest closure; the hosted tests passed again)

**Checkpoint**: ldgr's own cover window and kora's unreadable-folder rule can go; `FaceID.none` is gone.

---

## Phase 6: User Story 4 - An app's shared checks need no workarounds (Priority: P2)

**Goal**: `secrets_from`, `kafkade_testkit::child`, `kafkade-store`'s `test-support` constructors
([research R9 to R11](research.md#r9-recording-secrets-an-interruption-run-creates-o9)).

**Independent Test**: `cargo test --locked -p kafkade-testkit` and `-p kafkade-store --features test-support`.

### Tests for User Story 4

- [x] T020 [P] [US4] In `crates/kafkade-testkit/tests/interrupt.rs`: an interruption whose operation writes a made-up random key into its folder, with `secrets_from` returning it, fails its scan with the key found and the key absent from the failure's text; without `secrets_from` the same run passes (`data-model.md` Interruption secrets) (verified: `tests/interrupt.rs` secrets_a_run_creates_are_scanned_for_when_named_after_the_run: without `secrets_from` the run passes; with it the scan finds the run's random key in `key.bin`, and the key's hex is absent from the report's text)
- [x] T021 [P] [US4] Create `crates/kafkade-testkit/tests/child.rs`: a child started with a role reports `child::role()`, signals ready, and ends when the parent's `Child` is dropped; a parent test that panics while holding a `Child` still ends it (checked by a second child start on the same folder succeeding); `role()` is `None` in a normal run (`data-model.md` Child) (verified: `tests/child.rs`: a_child_holds_until_the_parent_is_done, a_parent_that_fails_still_ends_its_child (and a new child starts on the same folder), there_is_no_role_in_a_normal_run)
- [x] T022 [P] [US4] Create `crates/kafkade-store/tests/test_support.rs` (`#![cfg(all(feature = "test-support", feature = "sqlcipher-tests"))]`): `Present::new`, `Header::new` and `Inspection::new` build values equal to `inspect`'s for the same library states (verified: `tests/test_support.rs` built_values_equal_what_inspecting_reports, for a created library and an empty folder)

### Implementation for User Story 4

- [x] T023 [US4] In `crates/kafkade-testkit/src/interrupt.rs`: `Interruption::secrets_from` (`data-model.md` Interruption secrets), run in the parent on the run's folder before each scan; its secrets join that scan only and are wiped after. T020 passes (verified: `secrets_from` runs in the parent before each scan; its secrets are wrapped in `Zeroizing` for that scan only; a secret under 16 bytes is a clear panic; `check_inputs` accepts it in place of a marker)
- [x] T024 [US4] Create `crates/kafkade-testkit/src/child.rs` (`data-model.md` Child) and export it from `crates/kafkade-testkit/src/lib.rs`, as [contracts/rust.md](contracts/rust.md#kafkade-testkit-o9-o10) says: environment variables for role and folder, ready and done signal files in a folder of their own, a 60-second limit in the child. T021 passes (verified: `child.rs` with `Child::start`, `role`, `ready`, `wait_until_done`, and `Child::kill` added for L34 (noted in contracts/rust.md); the child's output goes nowhere; doc example compiles; clippy clean. After review: `Drop` asserts the child succeeded unless the parent is already panicking or the child was killed, as the store's old helpers did, tested by a_child_that_fails_after_it_was_ready_fails_the_parent)
- [x] T025 [US4] Move `crates/kafkade-store/tests/common/mod.rs`'s child helpers and `crates/kafkade-store/tests/lease.rs`'s `Holder` onto `kafkade_testkit::child`, keeping every test's meaning; both builds pass (verified: `tests/common/mod.rs` (hold and read) and `tests/lease.rs`'s `Holder` use `kafkade_testkit::child`; every test still runs: each file's own tests plus the shared child test equal what ran (SQLCipher 186). The old totals of 198 counted the children's own result lines, which their helper printed)
- [x] T026 [US4] In `crates/kafkade-store/Cargo.toml`: a `test-support` feature, documented as for `[dev-dependencies]` only. In `crates/kafkade-store/src/inspect.rs`: `Present::new`, `Header::new`, `Inspection::new` behind it ([contracts/rust.md](contracts/rust.md#kafkade-store-m7-m8-o6-o12)). In `.github/workflows/ci.yml`'s Rust job: run `cargo test --locked -p kafkade-store --features test-support,sqlcipher-tests --test test_support`. T022 passes (verified: `test-support` feature in Cargo.toml documented for `[dev-dependencies]` only; `Present::new`, `Header::new`, `Inspection::new` behind it; CI's Rust job runs `--features test-support,sqlcipher-tests --test test_support`; clippy clean with the feature)

**Checkpoint**: ldgr's own secret scan, the pilots' child helpers and kora's real-file table tests can go.

---

## Phase 7: User Story 5 - The documentation answers what each pilot had to work out (Priority: P2)

**Goal**: every row of [research R13](research.md#r13-where-each-documentation-item-goes-fr-015).

**Independent Test**: each row's passage is where R13 says.

- [x] T027 [P] [US5] In `docs/conventions.md` "Using a release in an app": M6 (the access group from an Info.plist key, refuse to start if missing or unexpanded), O14 (the second static copy in hosted tests), O15 (keys crossing Swift and Rust), O16 (Linux CI's provider and workspace unification), O18 (make the folder before saving the key) (verified: docs/conventions.md: M6 reading the access group from an Info.plist key, O14 the second static copy, O15 keys crossing Swift and Rust, O16 the per-target provider and workspace unification, plus the M8 note, O18 make the folder before saving the key)
- [x] T028 [P] [US5] In `crates/kafkade-testkit/README.md`: M11 (install the progress handler before a `create` that migrates; tick on every instruction for short statements), O11 (point-name characters), O13 (secrets in every encoding; check names exactly), and `secrets_from` and `child` (verified: testkit README: M11 the handler before a migrating create and on every instruction, O11 point-name characters, O13 secrets and names, and `secrets_from` and `child`)
- [x] T029 [P] [US5] In Swift doc comments: M10 in `swift/Sources/KafkadeProtection/FileProtector.swift` (the Simulator reads no class; the Mac applies none and reports backup exclusion); O7 in `swift/Sources/KafkadeKeychain/KeychainItem.swift` (why "current biometry or the passcode" isn't offered); O19 in `swift/Sources/KafkadeKeychain/KeychainStore.swift` (the test seam) (verified: M10 in `FileProtector.inspect`'s documentation (T018); O7 on `FaceID`; O19 on `KeychainStore`; `swift build` clean)
- [x] T030 [P] [US5] In `crates/kafkade-store/src/open.rs` (`Library::repair_key_check`) and `crates/kafkade-store/src/lib.rs`: O17 (classify before repairing a key check) and O20 (compare a refused, rolled-back library through SQLite, not bytes) (verified: O17 on `Library::repair_key_check`; O20 in the crate docs' "Opening after a rollback"; `cargo doc` without warnings)

**Checkpoint**: each documentation item has its passage.

---

## Phase 8: Polish and checks

- [x] T031 In `CHANGELOG.md` under `Unreleased`: **Added** the new calls of US1, US2 and US4 and `coverScenesWhenInactive`; **Changed** (marked **Breaking**) `FaceID.none` to `notRequired`, `FileProtector.inspect`'s result, and `kafkade-store` without `rusqlite`'s default features; and "Vault format, version 0: names beside a library, and rows L37 and L38. No byte changes." Keep every existing entry (verified: Added and Changed (Breaking) entries for spec 012 and the format entry, after spec 011's, which are kept)
- [x] T032 In `docs/conventions.md` "Moving from 0.3.x to 0.4.0": a line for each break of T031 (verified: "Moving from 0.3.x to 0.4.0" lists `FaceID.notRequired`, `FolderInspection`, `rusqlite`'s cache, and what replaces the pilots' own code)
- [x] T033 Run every check in [quickstart.md](quickstart.md) and the repository's, as spec 011's T031 did. Fix what fails (verified: fmt; Clippy plain, SQLCipher and test-support; `cargo test --locked` 190 passed, 4 ignored; SQLCipher 287 passed, 4 ignored; test_support; the timing, 1 GiB scan and default-wait runs alone; `cargo +1.91 check`; `cargo deny check`; both dependency scripts; lint:markdown; check:affected; vectors; the web build (`--features wasm-js`); `swift build` and `swift test`; the package tests in the Simulator; the hosted tests (15). An independent review found two issues, both fixed (T019, T024). Windows runs in CI)
- [x] T034 Fill the plan's Verification table with each command, result and evidence; SC-006 stays "Pending: in the pilots' repositories" (verified: every FR and SC row filled; SC-006 pending in the pilots' repositories)
- [x] T035 **Maintainer**: commit, open the pull request, and confirm every CI job passes, including **Store on Windows**, **Swift** and **CI Pass**. The `v0.4.0` release follows as its own pull request (verified: pull request #60 merged on 2026-12-31 UTC with every check successful, and CI on `main` passed (run 52930836168); released as `v0.4.0` (#62) on 2026-12-31, GitHub release published and immutable, with a `security/affected.json` entry listing no fixes)

---

## Dependencies & Execution Order

- **Setup (T001)** first; **Foundational (T002)** before any Rust story; T003 is the maintainer's checkpoint.
- **User Story 1** (`kafkade-crypt`), **2** (`kafkade-store` files), **3** (Swift), **4** (testkit and store test
  support) and **5** (documentation) touch different files and can run side by side after T003. Within User Story 4,
  T025 needs T024; T026 touches `inspect.rs`, which T012 also touches, so it follows User Story 2.
- **Polish** after every story.

### Within each story

- Tests first, failing for the right reason; then the code; then its documentation.

### Parallel Opportunities

- T005, T006 and T007 touch different files. T009 and T010; T014, T015 and T016; T020, T021 and T022; T027 to T030.

## Parallel Example: after the foundation

```text
Agent A: T004 → T005 → T006 → T007 → T008           (kafkade-crypt)
Agent B: T009 → T010 → T011 → T012 → T013           (kafkade-store names)
Agent C: T014 → T015 → T016 → T017 → T018 → T019    (Swift)
Agent D: T020 → T021 → T023 → T024 → T025            (kafkade-testkit)
```

## Implementation Strategy

### MVP first

1. Setup and the foundation.
2. User Stories 1 to 3, the P1 stories: everything that breaks callers is in them.
3. Validate with their tests and rows L37 and L38.

### Incremental delivery

1. User Story 4, then 5.
2. Polish, then one pull request; `v0.4.0` carries specs 011 and 012.

## Notes

- `inspect` and `present` share one reading of names after T012; a change to one is a change to both.
- Commit only through the maintainer, after each phase.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
