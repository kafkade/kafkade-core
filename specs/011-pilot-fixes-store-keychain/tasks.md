# Tasks: Fix the pilots' shared cases M1 to M5 in the store and the Keychain

**Input**: Design documents from `/specs/011-pilot-fixes-store-keychain/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implemented on 2026-12-30 (#58), and released as `v0.4.0` on 2026-12-31 (#62), except TD01 (deferred to #57). The spec is accepted with D1 to D5, and the plan with the format wording in
[contracts/format.md](contracts/format.md) and Revision 1. Implementation authorized on 2026-12-30, when the
maintainer ran `/speckit-implement`.

**Tests**: Included. The spec requires them: each new format row (L29 to L36) is a test with its exact result, and
SC-001 to SC-005 are test results. In each story the tests are written first, and the test for the behaviour a task
changes must fail before the code is written.

**Organization**: By user story, after a foundation the stories share: the vault format's new text, and
`SqliteFailure`, which both the runner's and opening's errors use. User Stories 1 (a hot journal) and 2 (busy) are
P1, and the MVP; User Stories 3 (categories), 4 (the lease) and 5 (the Keychain) are P2 and independent of each
other.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, pull request, tag and release is
  one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-store/`, `swift/`, `docs/`, `specs/011-pilot-fixes-store-keychain/`.
- **The format is the contract.** Tasks cite the [vault format](../../docs/vault-format.md), the
  [contracts](contracts/) and [data-model.md](data-model.md) instead of repeating them.
- **Test data is made up**: `test-app`, fixed made-up keys from `common::key`, made-up migration sets such as
  `test-widgets`, libraries in temporary folders, Keychain items under test services and the test host's groups.
- **SQLCipher-only tests** live in files that start with `#![cfg(feature = "sqlcipher-tests")]`, or in unit test
  modules under `#[cfg(all(test, feature = "sqlcipher-tests"))]`. "Both builds" means `cargo test --locked -p
  kafkade-store` and the same with `--features sqlcipher-tests`.
- **Snapshots**: "unchanged" means `common::snapshot` is equal before and after.
- **Another process**: tests that need one re-run the test binary as a child, as `common::hold_in_another_process`
  does, and never sleep to wait for it: the child signals when it holds what the test needs.

---

## Phase 1: Setup

**Purpose**: The format says what is promised before any code does.

- [x] T001 In `docs/vault-format.md` "Local library": add the lease's file paragraph after the leftovers paragraph, replace the last two sentences of "Inspecting", add the "Opening after a rollback" paragraph after "Inspecting", add rows L29 to L36 after L28 in the refusal rows, and replace "L13 is the one row where files change: that is the repair.", worded exactly as in [contracts/format.md](contracts/format.md) (spec FR-005, FR-014; accepted by the maintainer with the plan on 2026-12-30). Run `npm run lint:markdown` (verified: the lease's file paragraph, the "Inspecting" sentences, "Opening after a rollback", rows L29 to L36 and the L13 paragraph added as worded in contracts/format.md; `npm run lint:markdown` passed)
- [x] T002 **Maintainer**: accept, change or refuse the plan's [Revision 1](plan.md#revision-1-the-runners-own-reasons-2026-12-30-found-while-making-the-tasks) (the runner's own reasons in `SqliteFailure`). Agents may do T003 to T013 meanwhile, since none of them depends on Revision 1, but stop before T014 until it is decided; if it changes, update [contracts/store.md](contracts/store.md) and T003, T004 and T014 to match first (verified: accepted as proposed by the maintainer on 2026-12-30)

**Checkpoint**: the format has the lease's file, opening after a rollback and rows L29 to L36.

---

## Phase 2: Foundational

**Purpose**: One shape for SQLite failures ([research R4](research.md#r4-the-shape-of-sqlite-failures-spec-d3)), which
User Stories 1 to 3 all use. Nothing else in the stories can start before T005.

- [x] T003 Write the tests first, in a `#[cfg(test)]` module of `crates/kafkade-store/src/outcome.rs`: `SqliteFailure`'s category for each primary code in research R4's table, with extended codes (such as `SQLITE_IOERR_WRITE`, `SQLITE_CORRUPT_INDEX`, `SQLITE_READONLY_DBMOVED`), and `SQLITE_ERROR` for a non-SQLite `rusqlite::Error` (`data-model.md` SqliteFailure.code, SqliteFailure.category); `Display` and `Debug` show the category and code number and nothing else (verified: `outcome::tests` each_code_has_the_category_research_r4_gives, a_failure_that_didnt_come_from_sqlite_is_sqlite_error, the_text_is_the_category_and_the_code_only; it first failed on a `SqlInputError`, whose SQLite code `of` now reads too)
- [x] T004 In `crates/kafkade-store/src/outcome.rs`: add `SqliteFailure` and `ErrorCategory` (`data-model.md` SqliteFailure.code, SqliteFailure.category) as [contracts/store.md](contracts/store.md#sqlite-failures-spec-d3-r4) says, with a crate-only constructor from `&rusqlite::Error` that replaces `outcome::code`; export both from `crates/kafkade-store/src/lib.rs`. T003 passes (verified: `SqliteFailure` with `of`, public `from_code`, `code`, `category`; `ErrorCategory`; both exported; `outcome::code` now goes through it; T003 passes)
- [x] T005 Change `OpenError::Database(i32)` to `OpenError::Database(SqliteFailure)` ([contracts/store.md](contracts/store.md#openings-and-creatings-sqlite-failures-spec-d3)) in `crates/kafkade-store/src/outcome.rs` (its `Display`), `engine.rs`, `key.rs`, `create.rs`, `open.rs` (including `probe`'s fallback and the `SQLITE_CANTOPEN` match in `read_without_writing`) and `inspect.rs`, and in `crates/kafkade-store/tests/secrecy.rs`. Both builds pass with no other change in behaviour (verified: engine, key, create, open, inspect and outcome use `SqliteFailure`; `tests/secrecy.rs` builds it with the public `from_code`, added to contracts/store.md; `cargo test --locked -p kafkade-store`: 69 passed; with `--features sqlcipher-tests`: 164 passed; clippy clean)
- [x] T006 **Maintainer**: commit T001 and T003 to T005, push, and run CI on the branch, with a draft pull request to `main` or `gh workflow run CI --ref 011-pilot-fixes-store-keychain` (verified: committed as dc653de; CI run 52887855547 passed)

**Checkpoint**: every SQLite failure the crate reports is a `SqliteFailure`; nothing else changed.

---

## Phase 3: User Story 1 - An app decides about a library behind a hot journal in one shared step (Priority: P1) 🎯 MVP

**Goal**: `open` returns the header it read together with the key's proof and after any rollback; the shared path
for a hot rollback journal is inspect, open with repair, classify, and refuse by dropping
([research R1, R2](research.md#r1-where-a-hot-rollback-journal-is-rolled-back-and-reading-the-header-in-the-same-snapshot-spec-d1)).

**Independent Test**: rows L29 and L30, and L13 and L14 unchanged, in the SQLCipher build.

### Tests for User Story 1

- [x] T007 [US1] In `crates/kafkade-store/tests/common/mod.rs`: give `library_with_hot_journal` a variant that first commits a made-up set's header values (`application_id`, `user_version`) and a schema, then leaves a hot journal over a transaction that also changes `user_version`, so a rollback that happened is visible in the header. Keep the existing helper's behaviour for its callers (verified: `common::library_with_hot_journal_from` and `common::committed`; the existing helper unchanged)
- [x] T008 [US1] In `crates/kafkade-store/tests/refusals.rs`: L29, one test per committed standing (`PartWay`, `Complete`, `Newer`, `AnotherSet`, `UnmarkedNotEmpty`, `UnmarkedNumbered`), each with a matching key check: `inspect` reports `NeedsRepair(RollbackJournal)`; `open` with `Repair::AllowIfKeyCheckMatches` returns `repaired: true` and an `opened.header` equal to the committed values, not the in-flight ones (`data-model.md` Opened.header, Opened.repaired); `opened.header.standing(&set)` is the expected standing; after the library is dropped, the journal is gone and the header and schema read through SQLite equal the committed state. L30: for a library with no journal, in each journal format, `opened.header` equals `inspect`'s `Header`. L14 again with a missing, non-matching and newer key check: `OpenError::NeedsRepair` and the snapshot unchanged. A unit test in the `interrupted` module of `crates/kafkade-store/src/open.rs` injects a failure (`files::tests::stop_at`) at the writable open after the read-only check, with a hot journal and a matching key check: `open` returns an error, never `Opened`, and the next `inspect` reports `NeedsRepair(RollbackJournal)` or a readable library at its last commit (spec edge case). These fail until T009 (verified: `l29_opening_with_repair_reports_the_header_the_rollback_restored` over six standings, `l29_without_a_matching_key_check_nothing_is_rolled_back` (missing, other, newer), `l30_the_header_opening_reports_is_the_one_inspecting_reads`, and `open.rs` `a_failure_before_the_writable_open_leaves_the_journal_to_repair`; they failed to build before T009 and T010)

### Implementation for User Story 1

- [x] T009 [US1] In `crates/kafkade-store/src/open.rs`: `open_writable` applies the key and provider, then reads page 1 and the header values in one deferred read transaction ([research R1](research.md#r1-where-a-hot-rollback-journal-is-rolled-back-and-reading-the-header-in-the-same-snapshot-spec-d1)), using the runner's `read_header` and the journal format as `inspect` reads it, so all three share one reading; the read-only check's `prove` is unchanged. `open` puts the result in `Opened.header` (`data-model.md` Opened.header, Opened.repaired). No new `unsafe`, and no read of the database outside SQLite (FR-004). The existing kill tests of opening with repair (spec 008 C3 and C4, `open.rs`) still pass, and their check also reads `Opened.header` after a resumed open (verified: `open_writable` reads the proof, `runner::read_header` and the journal mode in one deferred transaction; `prove` split into `prepare` and the read; the kill test `a_killed_repair_needs_repair_or_opens_as_before` now also checks `header.user_version`; `cargo test --locked -p kafkade-store --features sqlcipher-tests`: 168 passed)
- [x] T010 [US1] In `crates/kafkade-store/src/outcome.rs`: `Opened` gains `header: Header` (`data-model.md` Opened.header) and `#[non_exhaustive]` ([contracts/store.md](contracts/store.md#opening-reports-the-header-spec-d1-r1)); update every place in `crates/kafkade-store/src/` and `crates/kafkade-store/tests/` that builds or destructures `Opened`. T008 passes in the SQLCipher build, and the plain build is unchanged (verified: `Opened` is `#[non_exhaustive]` with `header`; nothing else builds or destructures it; plain build 69 passed; clippy clean in both builds)
- [x] T011 [US1] In `crates/kafkade-store/src/lib.rs` (crate docs) and the docs of `open` and `Opened`: the shared path for a hot rollback journal, step by step as [contracts/store.md](contracts/store.md#opening-reports-the-header-spec-d1-r1) says, and that a refusal after it leaves only the rollback, which `repaired` reports (row L29) (verified: crate docs "Opening after a rollback" and the launch example classify `opened.header`; `open`'s docs; doc tests pass; `cargo doc` without warnings)

**Checkpoint**: an app learns a hot-journal library's standing from one `open`, and the refusal it then makes leaves
only SQLite's rollback.

---

## Phase 4: User Story 2 - "Busy" means the same thing everywhere (Priority: P1)

**Goal**: the runner reports `StoreError::Busy`, naming the step when one had started
([research R3](research.md#r3-busy-in-the-runner-spec-d2)).

**Independent Test**: row L31 with another process holding the write lock, in both builds.

### Tests for User Story 2

- [x] T012 [US2] In `crates/kafkade-store/tests/runner.rs` (both builds): L31. Another connection holds a lock on the library (SQLite's locks apply between connections in one process too, as `an_opener_waits_for_another_openers_lock` relies on) while the test, with the connection's busy timeout set to 50 ms, calls `progress` (`StoreError::Busy { at: None }`), and `migrate` and `migrate_to` on a library at step 1: with the write lock held, `Busy { at: None }`; with a reader holding the library at the step's commit, `Busy { at: Some(step 2) }` (`data-model.md` StoreError, plan Revision 2); afterwards `progress` is still step 1 and the snapshot is unchanged. A unit test in `crates/kafkade-store/src/runner.rs` maps `SQLITE_BUSY`, `SQLITE_LOCKED` and their extended codes to busy and nothing else. One more test, run alone like the existing timing tests, leaves the busy timeout unset and asserts `Busy` after about 5 seconds, so the default wait is covered. These fail until T014 (verified: `tests/runner.rs` l31_busy_taking_the_write_lock_names_no_step_and_changes_nothing, l31_busy_at_a_steps_commit_names_the_step_and_keeps_the_step_before, l31_progress_reports_busy_when_it_cant_read, and the ignored l31_the_default_wait_ends_in_busy (5.2 s, added to CI's Rust job as a run-alone step); `runner.rs` busy_and_locked_are_busy_and_nothing_else_is; written per plan Revision 2)
- [x] T013 [US2] In `crates/kafkade-store/src/create.rs` unit tests: the mapping from the runner's result into `CreateError::Migration` keeps `StoreError::Busy` as it is, and its message names the stage only, tested on a constructed value, since a real busy can't happen on `create`'s private temporary database (FR-007). Review `create.rs`: no step maps a runner error to another variant (verified: `create.rs` tests::a_busy_migration_stays_busy_and_its_message_names_the_stage_only; `create.rs:76` passes the runner's error through unchanged)

### Implementation for User Story 2

- [x] T014 [US2] (after T002) In `crates/kafkade-store/src/error.rs`: `StepId`, `Busy { at }`, `StepFailed { at, cause: SqliteFailure }` and `Database(SqliteFailure)` (`data-model.md` StoreError) as [contracts/store.md](contracts/store.md#the-runners-errors-spec-d2-and-d3-r3) says, with the messages it gives; no `source()`; the public `From<rusqlite::Error>` becomes a crate-only conversion. In `crates/kafkade-store/src/runner.rs`: every SQLite result whose primary code is `SQLITE_BUSY` or `SQLITE_LOCKED` becomes `Busy`, with the step when it happens while beginning or applying one; `refusal` makes a `SqliteFailure`; the lock wait rule is unchanged. If Revision 1 is accepted, add `SqliteFailure`'s fixed reason and `reason()` in `crates/kafkade-store/src/outcome.rs`, set only by `refusal`, with a test there that `Display` and `Debug` show it after the category; otherwise follow the alternative the maintainer chose. Export `StepId` from `crates/kafkade-store/src/lib.rs` (verified: `StepId`, `Busy`, `StepFailed { at, cause }`, `Database(SqliteFailure)`, no `source()`, no public `From<rusqlite::Error>`; runner maps busy through `error::busy`; refusals carry fixed reasons through `SqliteFailure::refused`, tested by `outcome.rs` a_refusal_shows_its_fixed_reason_after_the_category; `StoreError` also derives Clone, Copy, PartialEq and Eq now, noted in contracts/store.md)
- [x] T015 [US2] Update every match on `StoreError::StepFailed` and `StoreError::Database` in `crates/kafkade-store/tests/runner.rs` and `crates/kafkade-store/tests/create.rs` to the new fields, keeping each test's meaning; `a_failure_never_shows_the_databases_contents` checks `Display` and `Debug` now that there is no source. T012 and T013 pass, and both builds pass (verified: matches updated in tests/runner.rs and tests/create.rs; a_failure_never_shows_the_databases_contents checks there is no source; plain 75 passed and 1 ignored, SQLCipher 174 passed and 1 ignored; clippy clean in both builds)

**Checkpoint**: busy is one result in inspecting, opening, creating and the runner.

---

## Phase 5: User Story 3 - An app gets a category, not SQLite's error (Priority: P2)

**Goal**: every SQLite failure from the runner and creating has a category, and no error shows SQL text, paths, keys
or content ([research R4](research.md#r4-the-shape-of-sqlite-failures-spec-d3)).

**Independent Test**: real failures give the expected category; the secrecy test finds no made-up path, key, SQL or
content in any error.

- [x] T016 [P] [US3] In `crates/kafkade-store/tests/runner.rs`: real failures give their category (`data-model.md` SqliteFailure.category): a step that breaks a constraint is `Other`; a database whose page is changed by one bit (`common::flip_bit`) is `Damaged` in the plain build; a database file without write permission, opened read-write through `rusqlite` (Unix only), gives `StoreError::ReadOnly`, since the runner checks `is_readonly` before any step; a file that becomes read-only after it was opened gives `ErrorCategory::ReadOnly` from the step that writes. Out of space and I/O are covered by T003's mapping, since a test can't make them reliably everywhere (verified: `tests/runner.rs` a_step_that_breaks_a_constraint_fails_with_the_category_other, a_damaged_file_is_damaged (progress `Damaged` in both builds; migrate `Damaged` plain, and `ReadOnly` on SQLCipher, which reports a connection it can't decrypt as read-only before any step), a_file_without_write_permission_is_refused_as_read_only, a_library_moved_while_open_fails_its_next_step_as_read_only)
- [x] T017 [P] [US3] In `crates/kafkade-store/tests/secrecy.rs`: every `StoreError` variant, `OpenError::Database` and `CreateError::Migration`, built from real failures where possible (a step whose SQL holds a made-up marker and fails; a made-up path; a made-up key), has a `Display` and `Debug` with no marker, SQL text, path or key bytes in any encoding the existing secrecy helpers check (FR-009) (verified: `tests/secrecy.rs` no_runner_or_creating_error_shows_sql_a_path_or_the_key: `CreateError::Migration`, a failed step, busy and the runner's fixed-reason refusal, checked for the key in every form, the path and the SQL marker)
- [x] T018 [US3] Review `crates/kafkade-store/src/`: no public item names `rusqlite::Error` (check with `cargo doc --no-deps -p kafkade-store` and a search of `pub` signatures), and every conversion goes through `SqliteFailure`. T016 and T017 pass in both builds (verified: only crate-private functions name `rusqlite::Error`; the private `StepFailure` is the only `From<rusqlite::Error>`; `cargo doc` shows none; plain 79 and SQLCipher 179 passed then)

**Checkpoint**: an app turns any failure into a message from its category alone.

---

## Phase 6: User Story 4 - Only one process decides about a library at a time (Priority: P2)

**Goal**: `Lease`, exclusive or shared, on `<database>.lease`, through the standard library's file locks
([research R5](research.md#r5-the-leases-mechanism-spec-d4)).

**Independent Test**: rows L32 to L36 with a child process, in both builds, on Linux, macOS and Windows.

### Tests for User Story 4

- [x] T019 [US4] Create `crates/kafkade-store/tests/lease.rs` (both builds): L32 (a child holds the lease exclusively, then shared; `Lease::exclusive` here waits, then returns `LeaseError::Busy` within its limit plus a small margin; the same with a second lease in this process); L33 (shared here while a child holds it shared); L34 (a child holding it exclusively is killed; the lease is then free); FR-015 (an empty folder where no library has ever been: both modes succeed, and only the lease's file appears); L36 (a missing folder is `LeaseError::File(NotFound)` and nothing is created); a zero wait tries once and returns at once; the lease's file is empty and is the only new entry in the snapshot (`data-model.md` Lease). These fail until T021 (verified: `tests/lease.rs`, 10 tests, both builds: L32 (child exclusive and shared, and in this process), L33, L34 (killed child), zero wait, FR-015 fresh folder, L36 missing folder, and a `Debug` with no path)
- [x] T020 [P] [US4] In `crates/kafkade-store/tests/inspect.rs` and `crates/kafkade-store/tests/create.rs` (SQLCipher only): L35. With the lease's file beside a library, and alone, `inspect` reports exactly what it reports without it, `create` succeeds where no library file is, and no leftover cleanup removes it; `LibraryPaths::leftover` returns `None` for its name (verified: `tests/inspect.rs` l35_the_lease_s_file_changes_nothing_inspecting_reports; `tests/create.rs` l35_creating_beside_the_lease_s_file_keeps_it, which also removes a creation leftover beside it)

### Implementation for User Story 4

- [x] T021 [US4] In `crates/kafkade-store/src/files.rs`: `LibraryPaths::lease` (`.lease` after the database's file name). Create `crates/kafkade-store/src/lease.rs` with `Lease` and `LeaseError` (`data-model.md` Lease) as [contracts/store.md](contracts/store.md#the-lease-spec-d4-r5) and [research R5](research.md#r5-the-leases-mechanism-spec-d4) say: open or create the file without truncating, owner-only on Unix, never creating the folder; try, then retry with sleeps from 1 ms doubling to 50 ms until the limit; on Unix compare the open file's device and inode with the path's after locking, and retry if they differ; on Windows open it without delete sharing. Export both from `crates/kafkade-store/src/lib.rs`. No new dependency, no `unsafe`. T019 and T020 pass (verified: `LibraryPaths::lease`; `lease.rs` with `Lease` and `LeaseError`, std locks only, owner-only file, no folder made, `Debug` without the path; plain 92 and SQLCipher 197 passed; clippy clean in both builds; after review, a wait too large for the clock is a year instead of a panic, tested by a_wait_too_large_for_the_clock_doesnt_panic)
- [x] T022 [US4] In a unit test module of `crates/kafkade-store/src/lease.rs`: with a crate-only test point between opening and locking, the lease's file is replaced at that point, and the lease ends up held on the file now at the path (Unix); on Windows, removing the lease's file while it is held fails (verified: `lease.rs` tests a_file_replaced_before_it_is_locked_isnt_the_one_held (Unix) and the_file_cant_be_removed_while_held (Windows only: not run yet; CI's Store on Windows job runs it, and the lease tests, on the next push))
- [x] T023 [P] [US4] In `docs/conventions.md` "Using a release in an app" and `docs/design.md` "Safe opening": the app takes the lease exclusively for inspecting, creating, repairing and removing, and shared while the library is open; it needs no key; it holds on one device only; an app whose library is in an app group container releases a shared lease before it is suspended (research R5, deferred check #57); never remove the lease's file, nor the library's folder while another process of the app may hold the lease (research R5). In `crates/kafkade-store/src/lib.rs`: a "Lease" section in the crate docs with the same rule (FR-017) (verified: conventions "Using a release" and design "Safe opening" say when to hold which lease, no removal while held, one device, app group suspension with #57; crate docs "Lease" and the launch example take it; doc tests and markdown lint pass)

**Checkpoint**: two processes can't decide about one library at once, and a stopped process never leaves the lease
held.

---

## Phase 7: User Story 5 - An app can see and clean up its own Keychain items without a prompt (Priority: P2)

**Goal**: `KeychainStore.exists` and `list`; removing is listing, then `delete` by name
([research R6 to R9](research.md#r6-asking-whether-a-keychain-item-exists-without-a-prompt-spec-fr-018)).

**Independent Test**: `swift test` for the double and conformance; the hosted Simulator tests for the real Keychain.

### Tests for User Story 5

- [x] T024 [P] [US5] In `swift/Tests/KafkadeKeychainTests/KeychainDoubleTests.swift` and `KeychainDoubleControlsTests.swift`: the double's `exists` and `list` over saved, deleted and other-group items; an item after `simulateEnrolmentChange()` still exists and is listed; `failNextExists(with:)` and `failNextList(with:)` return their result once (`data-model.md` Keychain results). In `swift/Tests/KafkadeKeychainTests/ReadResultMappingTests.swift`: the status mapping for `exists` (`errSecSuccess`, `errSecItemNotFound`, `errSecInteractionNotAllowed`, others) and for `list`. In `swift/Tests/KafkadeKeychainTests/SecrecyTests.swift`: `ListResult`'s description shows a count, never a name. These fail until T026 and T027 (verified: KeychainDoubleControlsTests theDoubleSaysWhetherAnItemExistsWithoutReadingIt, anItemNoLongerUsableStillExistsAndIsListed, theDoubleListsOneServiceAndGroupSorted, existsAndListResultsCanBeMadeToHappenOnce; ReadResultMappingTests existsMapsEachStatus, listMapsEachStatusAndNeverComesBackShort; SecrecyTests aListShowsACountNotTheNames)
- [x] T025 [US5] In `swift/TestHost/Tests/SystemKeychainTests.swift` (hosted): an item of each `FaceID` and `Availability` exists with no prompt and no read of its bytes; a missing item is missing; `list` returns exactly the saved names, sorted, under its service and group, and none of another group's (`HostGroups.swift`); deleting each listed name, with a `KeychainItem` of any availability, empties the list and leaves other services' and groups' items; `KeychainConformance.problems(in: SystemKeychain(), …)` is empty (verified: hosted itemsExistAndListWithoutAPromptAndListedNamesDelete over both availabilities and all three Face ID settings, and theRealKeychainBehavesAsItMust with the new conformance checks; `xcodebuild test` on iPhone 17, iOS 26.5: 12 tests passed)

### Implementation for User Story 5

- [x] T026 [US5] In `swift/Sources/KafkadeKeychain/`: `ExistsResult` and `ListResult` (`data-model.md` Keychain results) in `Results.swift`, with descriptions that hide names; `exists` and `list` as requirements of `KeychainStore` in `KeychainStore.swift`, and the `delete` documentation of [contracts/keychain.md](contracts/keychain.md); `SystemKeychain.exists` from the existing `probe`, and `list` per [research R7](research.md#r7-listing-an-apps-items-spec-fr-019), with a static mapping function for each that T024 tests, in `SystemKeychain.swift`. Nothing in Swift decides what a result means for a library (FR-022) (verified: `exists` and `list` in `KeychainStore`; `ExistsResult`, `ListResult` (description "listed(N names)"); `SystemKeychain.exists` from `probe`, `list` with an attributes-only, no-prompt query, `existsResult` and `listResult` mappings; `delete`'s documentation; `swift build` clean)
- [x] T027 [US5] In `swift/Sources/KafkadeTestSupport/KeychainDouble.swift`: `exists`, `list` (`data-model.md` Keychain results), `failNextExists(with:)` and `failNextList(with:)`. In `swift/Sources/KafkadeTestSupport/KeychainConformance.swift`: the checks of [contracts/keychain.md](contracts/keychain.md#kafkadetestsupportkeychainconformance). `swift build` and `swift test` pass; T025 passes in the hosted Simulator tests (verified: double's `exists`, `list`, `failNextExists`, `failNextList`; conformance checks for exists, listing, other groups, deleting and Face ID items existing; `swift test` 18 passed; package tests in the Simulator passed; hosted tests passed)
- [x] T028 [P] [US5] In `docs/conventions.md` "Using a release in an app" (Swift): asking whether a key exists with `exists`, never by reading it; listing and removing an app's items during a reset the person confirmed, while the device is unlocked (research R7, deferred check #57); an app's own `KeychainStore` conformers add `exists` and `list` (verified: conventions "Using a release" Swift paragraph: `exists`, listing and deleting during a reset while unlocked, conformers add both calls, #57 for a locked device; markdown lint passed)

**Checkpoint**: an app needs no Keychain query of its own for these cases.

---

## Phase 8: Polish and checks

- [x] T029 In `CHANGELOG.md` under `Unreleased`: **Added** `Opened.header`, `StoreError::Busy` and `StepId`, `SqliteFailure` and `ErrorCategory`, `Lease`, `LeaseError` and `LibraryPaths::lease`, `KeychainStore.exists` and `list` with their results; **Changed** (marked **Breaking**) `StoreError::StepFailed` and `Database`, `OpenError::Database`, `Opened` (`#[non_exhaustive]`), `KeychainStore`'s new requirements, and the public `From<rusqlite::Error>` removed; and "Vault format, version 0: the lease's file, opening after a rollback, and rows L29 to L36. No byte changes." Keep the existing L15 entry (verified: Added and Changed (Breaking) entries, the format entry, and the existing L15 entry kept)
- [x] T030 In `docs/conventions.md` "Using a release in an app": the move from 0.3.x, one line per break: match `StoreError::Busy`; read `SqliteFailure`'s category instead of SQLite codes; take `opened.header` instead of inspecting again after a rollback; take the lease instead of an app's own lock file; add `exists` and `list` to any `KeychainStore` conformer (verified: "Moving from 0.3.x to 0.4.0" list in docs/conventions.md)
- [x] T031 Run every check in [quickstart.md](quickstart.md) and the repository's: `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `--features sqlcipher-tests`; `cargo test --locked` plain and with `--features sqlcipher-tests`; `cargo +1.91 check --locked`; `cargo deny check`; `scripts/check-crypt-deps.sh`; `npm run lint:markdown`; `npm run check:affected`; `swift build`; `swift test`; the hosted Simulator tests. Fix what fails (verified: fmt; clippy plain and SQLCipher; `cargo test --locked` 177 passed, 4 ignored; with `--features sqlcipher-tests` 284 passed, 4 ignored; the timing, 1 GiB scan and default-wait runs alone; `cargo +1.91 check`; `cargo deny check`; `scripts/check-crypt-deps.sh`; lint:markdown; check:affected; vectors 147 of 147 with the repository's ignored `.venv` (the system Python has no argon2); `swift build`, `swift test` 18 passed; package tests in the Simulator; hosted tests 12 passed. Windows runs in CI)
- [x] T032 Fill the plan's Verification table with each command, result and evidence. SC-005 on the Mac stays "Deferred: #57"; SC-006 stays "Pending: in the pilots' repositories" (verified: every FR and SC row filled; SC-005's Mac half deferred to #57; SC-006 pending in the pilots' repositories)
- [x] T033 **Maintainer**: commit, mark the pull request ready, and confirm CI passes in every job, including **Store on Windows**, **Swift** and **CI Pass**. The release (`v0.4.0`, its notes and the `security/affected.json` entry) is a separate pull request, as [conventions](../../docs/conventions.md#releases) describe (verified: pull request #58 merged on 2026-12-31 UTC with every check successful, and CI on `main` passed (run 52909035455); released as `v0.4.0` (#62) on 2026-12-31, GitHub release published and immutable, with a `security/affected.json` entry listing no fixes)

## Deferred

- [ ] TD01 **Maintainer**, once there is a signing team: the device checks in #57, with #40: `list` and `exists` on a locked iPhone (research R7), a shared lease held at suspension in an app group container (research R5), and `exists` in the real Keychain on the Mac (SC-005). Record each result in the plan's Verification and in research R5 and R7

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first. T002 can wait, but blocks T014.
- **Foundational (Phase 2)**: T003 → T004 → T005; blocks User Stories 1 to 3. User Stories 4 and 5 don't need it.
- **User Story 1 (Phase 3)**: after T005.
- **User Story 2 (Phase 4)**: after T005; T014 also after T002.
- **User Story 3 (Phase 5)**: after T014 and T015, since its tests read the new `StoreError`.
- **User Story 4 (Phase 6)**: after T001; independent of every other story.
- **User Story 5 (Phase 7)**: independent of every other story; Swift only.
- **Polish (Phase 8)**: after every story.

### Within each story

- The tests are written first and fail for the right reason before the code is written.
- Types before the code that returns them; code before its documentation.
- A phase ends at its checkpoint, with both builds passing.

### Parallel Opportunities

- User Stories 4 and 5 can run beside the foundation and User Stories 1 to 3: they touch other files.
- In User Story 3, T016 and T017 touch different test files.
- In User Story 4, T020 and T023 touch different files from T019 and T021.
- In User Story 5, T024 and T028 touch different files.

## Parallel Example: User Stories 4 and 5 beside the foundation

```text
Agent A: T003 → T004 → T005 → T007 → T008 → T009 → T010 → T011
Agent B: T019 → T020 → T021 → T022 → T023
Agent C: T024 → T025 → T026 → T027 → T028
```

## Implementation Strategy

### MVP first

1. Phase 1 and Phase 2.
2. User Story 1 (the hot journal) and User Story 2 (busy): the two cases every pilot handled in its own code.
3. Stop and validate with rows L29 to L31.

### Incremental delivery

1. Foundation, then User Story 1, then 2: each leaves both builds passing.
2. User Story 3 completes the error shape.
3. User Stories 4 and 5 in either order.
4. Polish, then one release for all of it, `v0.4.0`.

## Notes

- `inspect` and `open` share the header reading after T009; a change to one is a change to both.
- `SqliteFailure` is built in one place; every other module calls its constructor.
- The lease never opens a file SQLite uses, so it can't release SQLite's locks (research R5).
- Commit only through the maintainer, after each phase.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
