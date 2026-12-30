# Tasks: Inspect a library read-only, and create one that appears only when migrated

**Input**: Design documents from `/specs/010-store-inspect-create/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implemented on 2026-12-29 (implementation started when the maintainer ran `/speckit-implement`), and
released as `v0.3.0` on 2026-12-30. The spec is accepted with D1 to D4, and amended with FR-022, FR-023 and rows L27
and L28; the plan is accepted with P1 as A and P2 as B, and Revisions 1 to 3.

**Tests**: Included. The spec requires them: each new row is a test in the SQLCipher build, and the plain build
refuses both calls (FR-018); interruption tests stop creation at every step (FR-019); SC-001 to SC-003 and SC-005 are
test results. In each story, the tests are written first, and the test for the behaviour a task changes must fail
before the code is written.

**Organization**: By user story, after a foundation that the stories share: the library's names, a first look at the
database through SQLite only (research R11, FR-023), and the read that never writes (research R1), which opening also
moves onto (FR-022). User Story 1 (inspecting) and User Story 2
(creating a migrated library) are the MVP; User Story 3 makes the failure stages exact; User Stories 4 and 5 are the
guidance and the documents.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, pull request, tag and release is
  one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-store/`, `crates/kafkade-testkit/`, `docs/`,
  `specs/010-store-inspect-create/`.
- **The format is the contract.** Tasks cite the [vault format](../../docs/vault-format.md), the
  [contracts](contracts/) and [data-model.md](data-model.md) instead of repeating them.
- **Test data is made up**: `test-app`, fixed made-up keys, made-up migration sets such as `test-widgets`, libraries in
  temporary folders.
- **SQLCipher-only tests** live in files that start with `#![cfg(feature = "sqlcipher-tests")]`, or in unit test
  modules under `#[cfg(all(test, feature = "sqlcipher-tests"))]`. "Both builds" means `cargo test --locked -p
  kafkade-store` and the same with `--features sqlcipher-tests`.
- **Snapshots**: "unchanged" means `common::snapshot` (after T005: every entry's name and kind, and each regular
  file's size and SHA-256, never following a link) is equal before and after.
- **Two ways to stop**: a **kill** (`kafkade_testkit::interrupt`, at every `files::test_point`, including the runner's
  "before the commit of a step" and "after the commit of a step") and an **injected failure** (`files::tests::stop_at`,
  at `stop_point`s only, in unit tests). The runner's points can only be killed at. `expect_points` checks that the
  named points were seen in that order, not that no others were; a check closure is called for every point seen.
- **Preconditions** in every test: no other process changes the library's journal format during a call, and only one
  creation runs at a path (research R1, R12).

---

## Phase 1: Setup

**Purpose**: The format says what is promised and refused before any code does.

- [x] T001 In `docs/vault-format.md`: replace the "It is a file beside the database" paragraph of "Local library", add the "Creating", "Inspecting" and "Reusing a saved key" paragraphs after the key check table's paragraph, and add rows L21 to L28 after L20 in "Records that must be refused" → "Local library", worded exactly as in [contracts/refusal-rows.md](contracts/refusal-rows.md) (spec FR-016 to FR-018, FR-022, FR-023). Run `npm run lint:markdown` (verified: the names paragraph replaced, the "Creating", "Inspecting" and "Reusing a saved key" paragraphs added after the key check table's paragraph, and rows L21 to L28 added after L20, matching contracts/refusal-rows.md; `npm run lint:markdown` passed)
- [x] T002 **Maintainer**: read T001's wording in `docs/vault-format.md`. Agents stop here until the maintainer accepts it or asks for changes (verified: accepted by the maintainer on 2026-12-29, "I accept the wording")

**Checkpoint**: the format has the names, both calls, the preconditions, the key reuse rule and rows L21 to L28,
accepted by the maintainer.

---

## Phase 2: Foundational

**Purpose**: SQLite's behaviour pinned on every platform; test helpers; the public names; no descriptor of the database
outside SQLite (FR-023, L28); the read that never writes, and opening moved onto it (FR-022, L27).

### SQLite's behaviour

- [x] T003 In `crates/kafkade-store/tests/readonly_probe.rs`, add tests pinning [research R1, R2 and R11](research.md), each checking the snapshot: (a) `mode=ro&nolock=1` reads a rollback-format library with no side files and with a stray journal (empty, and 512 zero bytes), and fails with exactly `SQLITE_CANTOPEN` for a WAL-format library with no side files, with only `-shm`, and with a stray journal; all unchanged; (b) plain `mode=ro` on a WAL-format library with a stray journal creates `-shm` and `-wal` (why opening can't use it); (c) the hot journal from `common::library_with_hot_journal` copied beside a WAL-format library gives `SQLITE_READONLY_ROLLBACK` under both `nolock=1` and plain `mode=ro`, unchanged; (d) an immutable connection reports `journal_mode` `delete` for a WAL-format library; (e) with a writer in another process part way through a rollback write with spilled pages (the test binary re-run as a child: `std::env::current_exe()` with `--exact <child test>`, an environment variable naming the folder, and a ready file, as in research R4), `nolock=1` reads without error and plain `mode=ro` with a zero busy timeout gives `SQLITE_BUSY`, and the readers change nothing; (f) with a WAL writer in another process, `readonly_shm=1` reads and changes nothing; (g) `readonly_shm=1` with an empty stray `-wal` and no `-shm`: on Unix, it reads a rollback-format library and gives `SQLITE_CANTOPEN` for a WAL-format one, unchanged; on Windows, record what it does (the existing Windows rule refuses a log without an index before SQLite sees it), and T004 settles the expectation there; (h) a keyless read-only connection, immutable and with `nolock=1`, reads an unencrypted SQLite database and gives `SQLITE_NOTADB` for an encrypted library of each format and for a file of other bytes, unchanged. The existing `a_log_with_a_usable_index_reads_with_readonly_shm_without_any_change` (an index of zeros) stays. Run `cargo test --locked -p kafkade-store --features sqlcipher-tests --test readonly_probe` (verified: eight tests added in `readonly_probe.rs`, among them two that hold the library from a child process; `cargo test --locked -p kafkade-store --features sqlcipher-tests --test readonly_probe` passed, 16 tests, on macOS; `cargo clippy --locked -p kafkade-store --all-targets -- -D warnings` passed plain and with `--features sqlcipher-tests`. Windows is T004)
- [x] T004 **Maintainer**: commit T001 to T003, push, and run CI on the branch, with a draft pull request to `main` or `gh workflow run CI --ref 010-store-inspect-create` (CI doesn't run on a pushed branch alone). An agent then reads the **Store on Windows** job's `readonly_probe` results. If any T003 test fails on Windows, stop and propose a plan revision before T009 (verified: the maintainer committed 199d9d6 and ran CI, run 52619497484. On **Store on Windows** every T003 test passed except (g)'s WAL-format case, where Windows reads an empty stray `-wal` and creates `-shm`, as SQLite's Windows code already does for a log without its index; opening's Windows rule refuses that state first. Settled as plan Revision 3: the test's Windows expectation follows Windows, and research R1 and R2 record it. The design doesn't change; T009 can rely on the probe. The updated test runs on Windows with the next CI run)

### Test helpers and names

- [x] T005 [P] In `crates/kafkade-store/tests/common/mod.rs`: make `snapshot` record every entry's name and kind (file, folder, link) using `symlink_metadata`, and size and SHA-256 only for regular files, never following a link; add a helper that holds a library from another process (the child-process pattern of T003 (e)) until told to stop. Existing tests pass unchanged in both builds (verified: `Snapshot` records each entry as a file with size and SHA-256, a folder, a link with its target, or other, through `symlink_metadata`; `hold_in_another_process` (rollback write, log write, exclusive) and `read_from_another_process` in `tests/common/mod.rs`, with signals in a folder of their own; `readonly_probe.rs` uses them. `cargo test --locked -p kafkade-store`, plain and with `--features sqlcipher-tests`, passed)
- [x] T006 In `crates/kafkade-store/src/files.rs`: make `LibraryFiles` the public `LibraryPaths` of [contracts/store.md](contracts/store.md#names), with the paths of [data-model.md](data-model.md#library-paths) "Library paths", the constants `CREATING` and `WRITING_KEY_CHECK`, and `Leftover` with `LibraryPaths::leftover` matching only the data model's exact grammar, on the name's bytes. Make `remove_leftovers` remove only names that grammar matches, as regular files. Move `create.rs`'s `MARKER` and `write_in_one_step`'s `MARKER` onto the constants, and every internal user onto `LibraryPaths`. Export them in `crates/kafkade-store/src/lib.rs`. Add unit tests in `files.rs` for `leftover` and `remove_leftovers`: each kind; a name for another database (`library.db2.creating-…`); the database and its four files; a name with only the prefix; `library.db.creating-archive`, 15 or 17 digits, upper-case digits, and `-wal` after a creation leftover (all `None`, never removed). Update the two existing tests that use short names, `leftovers_are_only_this_package_s_own_temporary_names` and `a_leftover_temporary_file_is_removed_by_the_next_write`, to 16 lowercase hexadecimal digits, keeping their short names as names that stay. Run both builds (verified: `LibraryPaths`, `CREATING`, `WRITING_KEY_CHECK` and `Leftover` public and exported; `leftover` matches the exact grammar on encoded bytes; `remove_leftovers` takes kinds and removes only exact names; `only_the_exact_generated_names_are_leftovers` and the two updated tests pass; both builds, clippy, `cargo doc -D warnings` and `cargo +1.91 check --locked` passed)

### No descriptor of the database outside SQLite (FR-023, L28)

- [x] T007 Write the L28 test first, in `crates/kafkade-store/tests/refusals.rs`: for each journal format, a connection in this process holds the library (`common::hold`); `open` returns busy (on Windows, a WAL holder's result as row L15's test expects); then a second process (T005's helper) trying to read with a zero busy timeout must still get busy. Repeat with `inspect` once it exists (T016). Confirm the `open` case fails before T008 on Linux or macOS (verified: `l28_opening_keeps_the_locks_a_connection_in_this_process_holds` failed before T008 on macOS: "Rollback: opening released the holder's locks", left `Ok(())`, right `Err(5)`. The `inspect` case is added with T016)
- [x] T008 In `crates/kafkade-store/src/files.rs` and `crates/kafkade-store/src/open.rs`: remove `read_start`'s `File::open` of the database ([research R11](research.md#r11-opening-the-database-file-outside-sqlite)). Take "not found" and "empty" from `symlink_metadata` (any error other than not found is `OpenError::File`, never absence); when the keyed read-only check finds that the database doesn't open, and before any repair, run a keyless immutable read-only SQLite read, with temporary storage in memory: it reads → `NotEncrypted`; exactly `SQLITE_NOTADB` → the existing decision; anything else → that database error, with no repair ([research R11](research.md#r11-opening-the-database-file-outside-sqlite)). Keep rows L4 to L6 exact. Add tests in `crates/kafkade-store/tests/refusals.rs`: an unencrypted database with a hot journal is `NotEncrypted`, unchanged, with repair refused and with repair allowed. T007's `open` case passes; every existing refusal test passes in both builds (verified: `read_start` and its `File::open` removed; `open` takes not found and empty from `metadata`, and `refuse_unencrypted` (keyless immutable read, temporary storage in memory) runs before the key check table and before any repair; L28 passes, and `an_unencrypted_database_with_a_hot_journal_is_not_encrypted_and_never_repaired` passes for both repair policies; every refusal test passes in both builds; clippy plain and with `sqlcipher-tests`, `cargo doc -D warnings` and `cargo +1.91 check --locked` passed)

### The read that never writes (FR-022, L27)

- [x] T009 In `crates/kafkade-store/src/files.rs` and `crates/kafkade-store/src/open.rs`: implement the read steps of [research R1](research.md#r1-how-to-read-a-library-without-changing-any-file) "Decision" as one shared function: `readonly_shm=1` with a log (keeping the Windows rule in `read_only_check`); otherwise the `nolock=1` probe, keeping SQLite's extended code: exactly `SQLITE_CANTOPEN` is write-ahead log; a read, `SQLITE_READONLY_ROLLBACK` or `SQLITE_NOTADB` is rollback; anything else is that database error; then a locked read-only open with a zero busy timeout for rollback format, or an immutable one for write-ahead log. Add `nolock=1` to `read_uri`'s modes. Introduce the public `JournalFormat` here ([contracts/store.md](contracts/store.md#inspecting); [data-model.md](data-model.md#inspection) `Header.journal`), and keep why a read needs repair (rollback journal, or log without index) instead of one `Probe::NeedsRepair`. It returns the open read-only connection after `prove`, with its journal format, or the failure. No caller changes yet. Run both builds (verified: `read_without_writing` and `connect` in `open.rs`, `ReadMode::NoLock` in `files.rs`; public `JournalFormat` and `RepairReason` in `outcome.rs`, exported; `Probe::NeedsRepair` carries the reason (`READONLY_ROLLBACK` → rollback journal; `READONLY_RECOVERY`, `READONLY_CANTINIT` and a log-mode `CANTOPEN` → log index); only exactly `SQLITE_CANTOPEN` from the probe means write-ahead log. Written together with T011, so `open` used it from the start)
- [x] T010 Write the L27 tests first, in the `interrupted` module of `crates/kafkade-store/src/open.rs`, for a WAL-format library with a stray journal (empty, and 512 zero bytes) and no log: stopped by a kill at "before the writable open", the check compares every file's name and bytes to the setup's (not only `witness`'s 16 bytes); and with an injected failure at a new test-only `stop_point` "after the read-only check" (one call, which also emits the point), `open` returns the injected error and every file's bytes are unchanged. The existing `a_killed_repair_needs_repair_or_opens_as_before` test then also sees "after the read-only check": classify it as before the repair. Also in `crates/kafkade-store/tests/refusals.rs`: the same library opens with the right key, and with a wrong key is refused unchanged. Confirm the two `open.rs` tests fail before T011 (the wrong-key test may already pass) (verified: three unit tests in `open.rs` (a real kill after the read-only check for an empty and a zeroed stray journal, comparing every file's bytes to copies made by the setup; an injected failure at the new `stop_point` "after the read-only check") and `l27_a_write_ahead_library_with_a_stray_journal_is_read_without_writing` in `refusals.rs`; the existing repair test classifies the new point. Run against the previous commit's `open` in a throwaway copy of the tree, the three unit tests failed; the wrong-key test already passed there, as expected)
- [x] T011 In `crates/kafkade-store/src/open.rs`: `read_only_check` uses T009's function when a journal is present without a log; with neither it keeps its immutable read, and with a log its `readonly_shm` read (FR-022). Update its doc comment, including the precondition of research R1. T010 passes in both builds, and every existing test for rows L1 to L20 passes unchanged (verified: `read_only_check` reads immutable with neither a journal nor a log, and through `read_without_writing` otherwise; T010 passes; `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` passed for the workspace, every L1 to L20 test unchanged; clippy plain and with `sqlcipher-tests`, `cargo doc -D warnings` and `cargo +1.91 check --locked` passed)

**Checkpoint**: both builds pass; opening creates no file for a WAL-format library with a stray journal (L27) and
keeps this process's locks (L28, `open` case); the names are public.

---

## Phase 3: User Story 1 - An app learns what is at a library's path without changing anything (Priority: P1) 🎯 MVP

**Goal**: `inspect` reports the files, the key check, the database's state, its header and its standing against a
set, and changes nothing (rows L21, L22, L28).

**Independent Test**: `cargo test --locked -p kafkade-store --features sqlcipher-tests --test inspect` passes, every
state with an unchanged snapshot; `--test plain_build` refuses `inspect` with nothing touched.

### Tests for User Story 1

- [x] T012 [US1] In `crates/kafkade-store/src/runner.rs` tests: one test per row of [data-model.md](data-model.md#inspection) "Standing against a migration set", calling a function that classifies `(application_id, user_version, has_objects)` against a set and returns `Standing` ([contracts/store.md](contracts/store.md#inspecting)); and that an invalid set gives `StoreError::InvalidSet`. Confirm it fails to compile before T015 (verified: `the_standing_follows_the_three_header_values` (every data-model row, including marked at step 0 and an unmarked numbered file with no objects) and `an_invalid_set_has_no_standing` in `runner.rs`; failed to compile before T015 (`unresolved import super::standing`, `crate::Standing`))
- [x] T013 [US1] Create `crates/kafkade-store/tests/inspect.rs` (SQLCipher only), each test comparing the exact `Inspection` and an unchanged snapshot with no connection open in this process (L21): an empty folder; each kind of leftover alone, and a folder named with a leftover prefix; a rollback-format library, clean, with a stray journal and with an empty stray `-wal`; a WAL-format library with a log and an index (copied, no connection open), with a log and an index of zeros (readable), with no side files, with only `-shm`, and with a stray journal; each kind of leftover beside a library, and a creation leftover that is a second hard link to the database; the key check absent, matching, made from another key, truncated, newer (version byte raised), a dangling link and a folder ([data-model.md](data-model.md#inspection) `Inspection.key_check`); the database a link and a folder (`Database::NotAFile`); not encrypted (empty file, plain SQLite); doesn't open, for each of the three answers ([data-model.md](data-model.md#database-states) "Doesn't open"); and a library migrated by a made-up two-step set to each standing. L22: a hot journal, the same beside a WAL-format database, a log without its index, and a WAL-format library with an empty stray `-wal`, each `NeedsRepair` with its `RepairReason` and no header. Where a raw probe differs on Windows (T003 (g)), the inspection result follows the Windows rule, and the test says so per platform, as row L15's test does. Busy: a rollback-format library another process holds gives `Err(OpenError::Busy)`, unchanged (a WAL holder: as row L15's test expects per platform). Same process: with a connection to a WAL-format library open in this process, the database, log and key check are unchanged (research R4). Confirm it fails to compile before T016 (verified: `tests/inspect.rs`, 14 tests covering every listed state, each comparing the folder before and after; failed to compile before T016 (`cannot find function inspect`); all pass after it. Windows-specific expectations: a rollback library with an empty stray log, and a write-ahead library held in exclusive mode, follow the Windows rule)
- [x] T014 [P] [US1] In `crates/kafkade-store/tests/plain_build.rs`: `inspect` returns the plain build's unsafe-database-code result, as `open` does there, with the folder unchanged (FR-007) (verified: `l1_inspecting_without_sqlcipher_is_refused_and_touches_nothing` in `plain_build.rs`; failed to compile before T016, passes in the plain build)

### Implementation for User Story 1

- [x] T015 [US1] In `crates/kafkade-store/src/runner.rs`: split `classify` into a function over the three header values that both `classify` and T012's function use, so the runner and `inspect` can't disagree; make the header read, inside its read transaction and with its conversion of signed numbers, callable by `inspect` ([research R7](research.md#r7-where-a-library-stands-against-a-migration-set-without-a-writable-connection)); add the public `Standing` of [contracts/store.md](contracts/store.md#inspecting) and export it in `lib.rs`. T012 passes; the runner's tests pass unchanged (verified: `Standing` public and exported; `standing_of` is the one classification, which `classify` maps to the runner's results and `runner::standing` returns; `read_header_snapshot` reads the three values in one read transaction and serves `progress` too; T012 and every runner test pass in both builds)
- [x] T016 [US1] Create `crates/kafkade-store/src/inspect.rs` with `inspect`, `Inspection`, `Present`, `Database` (including `NotAFile`), `RepairReason`, `Header` and `Header::standing` as in [contracts/store.md](contracts/store.md#inspecting), following [data-model.md](data-model.md#inspection): `engine::check` first; `Inspection.present` from `symlink_metadata` on each `LibraryPaths` path and one `read_dir` of the folder through `LibraryPaths::leftover`, never following a link, any metadata error other than not found being `OpenError::File`; `Inspection.key_check` `None` only when nothing has the name, `NeedsRepair` when it isn't a readable regular file, otherwise `open::read_key_check`'s result; `Inspection.database`: `NotAFile` without reading when the name isn't a regular file, then T008's first look and T009's read, with `Header.application_id`, `Header.user_version` and `Header.has_objects` from T015's transactional header read on its connection, and `Database::DoesntOpen` from the key check table function `open` uses (share it). Never open the database file outside SQLite (FR-023). Export in `lib.rs`. Doc comments: inspect before opening; the app serializes launch; a report is a snapshot; this process's own connection may update the log's index (research R4). Add `inspect` to T007's test. T013, T014 and T007 pass (verified: `inspect.rs` with `inspect`, `Inspection`, `Present`, `Database` (with `NotAFile`), `Header` and `Header::standing`, exported with `RepairReason` and `JournalFormat`; presence from `symlink_metadata` and the exact leftover grammar; `read_without_writing` and `read_header_snapshot` for the header; `refuse_unencrypted` before "doesn't open" or "needs repair". The L28 test also inspects: `l28_opening_and_inspecting_keep_the_locks_a_connection_in_this_process_holds` passes. `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` passed for the workspace; clippy plain and with `sqlcipher-tests`, `cargo doc -D warnings` and `cargo +1.91 check --locked` passed)
- [x] T017 [US1] Review `inspect.rs`, `open.rs` and `files.rs` against FR-008, FR-015 and FR-023: no write, rename or removal in `inspect`; no `File::open` or other descriptor of the database path anywhere in them; every message and `Debug` output names a state only. Note the result on this line (verified: reviewed: `inspect.rs` has no write, rename, removal or folder creation; no `File::open` or other handle on the database in `inspect.rs`, `open.rs` or `files.rs` (the two left are the folder sync and the key check's temporary file); `inspect` adds no message text, and `Inspection`'s `Debug` holds states only, never a path, key or content)

**Checkpoint**: `inspect` works and changes nothing; User Story 1 is done on its own.

---

## Phase 4: User Story 2 - A new library appears only once it is migrated (Priority: P1)

**Goal**: `create` takes the set and creation step, migrates the temporary database, and publishes only then (spec D1;
rows L23, L25, L26).

**Independent Test**: `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create` and `--test create`
pass: every stop leaves no library file or a library at the creation step; bad sets and steps touch nothing.

### Tests for User Story 2

- [x] T018 [US2] In `crates/kafkade-store/tests/create.rs` (needs T016 for `inspect`): `create` with a made-up two-step set and `last_step()` returns a library at step 2 whose key check matches (FR-009); with step 1, at step 1. L26: an invalid set, step 0 and step 3 give `CreateError::Migration(StoreError::InvalidSet { .. })` with the snapshot unchanged, including leftovers already there. L25: a set whose second step fails gives `CreateError::Migration(StoreError::StepFailed { step: 2, .. })`, `inspect` then finds no library file, and the next `create` with a good set succeeds and leaves only the library's files. L16 on the new signature: any library file present gives `CreateError::NotCreated(OpenError::AlreadyExists)`, unchanged. Confirm it fails to compile before T021 (verified: `tests/create.rs` rewritten for the new signature: 8 tests, among them `l25_a_failing_step_is_reported_and_nothing_appears`, `l26_an_invalid_set_or_step_is_refused_before_any_file_is_touched` and `l16_creating_where_a_library_file_is_refused_unchanged`; failed to compile before T021 (`takes 4 arguments but 6 were supplied`, no `CreateError`, no `last_step`); all pass after it)

### Implementation for User Story 2

- [x] T019 [P] [US2] In `crates/kafkade-store/src/set.rs`: add `MigrationSet::last_step` ([contracts/store.md](contracts/store.md#creating)); the crate's own `last` uses it or is replaced (verified: `MigrationSet::last_step` public; `last` calls it)
- [x] T020 [P] [US2] In `crates/kafkade-store/src/outcome.rs`: add `CreateError` with its four variants and their documentation relative to this call, `published()`, `Display` text that names the stage only, and `Error::source` giving the `StoreError` for `Migration` ([contracts/store.md](contracts/store.md#creating); [data-model.md](data-model.md#creation)). Export in `lib.rs` (verified: `CreateError` with `NotCreated`, `Migration`, `PublishedWithoutKeyCheck` and `Published`, `published()`, a `Display` naming the stage only, and `source` giving the cause; exported)
- [x] T021 [US2] In `crates/kafkade-store/src/create.rs` and `crates/kafkade-store/src/files.rs`: the new `create` signature. Check the set (`check`, then step 1 to `last_step`) before `engine::check`, so L26 touches nothing; refuse any library file present, and stop with `NotCreated(OpenError::File(_))` on any metadata error other than not found; remove leftovers; `make` keeps its connection open, then `migrate_to(step)` runs on it, a failure removing the temporary database and its journal and returning `Migration`; close, sync, then a new point "migrated under a temporary name"; publish as today, with a new `stop_point` "linked" (which also emits the point; no separate `test_point`) right after the hard link in `link_into_place`. Errors before the link are `NotCreated`; any error after it is `Published` for now (User Story 3 makes it exact). Update the doc comment: the library appears only at the creation step; the app serializes creating at one path. T018 passes (verified: `create(path, key, app, provider, set, step)`: checks the set and step, then the database code, then the library files (any metadata error but not found stops it), removes leftovers, migrates the temporary database on its own connection, closes and syncs it, and only then links it; new points "migrated under a temporary name" and "linked" (a `stop_point`, which also emits the point). The stages were made exact at once with T025 and T026 rather than mapped to `Published` first)
- [x] T022 [US2] Move every caller to the new `create`, and drop a `migrate` that only followed `create`: `crates/kafkade-store/tests/create.rs` (existing tests), `refusals.rs`, `lifecycle.rs`, `secrecy.rs`, `plain_build.rs` (refused as unsafe database code, folder unchanged), `inspect.rs`, and `crates/kafkade-testkit/tests/example_app.rs` at `last_step()`; the unit test helpers in `crates/kafkade-store/src/open.rs` at `last_step()`; and the fixtures whose operation is migrating, so later steps are still there to interrupt: `crates/kafkade-store/src/runner.rs`'s interruption test keeps its three-step set, creates at step 1 and expects two remaining commit pairs; `crates/kafkade-store/tests/shared_checks.rs`'s migration check creates at step 1 of its set. Where a test checks an empty library's header (`user_version` 0), it now checks the creation step. Run `cargo test --locked` and `cargo test --locked --features sqlcipher-tests`; the shared checks C1 to C4 pass and still interrupt a migration (verified: every caller moved: `tests/create.rs`, `refusals.rs`, `lifecycle.rs` (its `migrate` dropped), `secrecy.rs`, `plain_build.rs` (a creation refused as `NotCreated` of unsafe database code), `shared_checks.rs` and the runner's interruption test at step 1 (the runner's `expect_points` now lists two commit pairs), the unit helpers in `open.rs` at `TWO_STEPS.last_step()`, and the testkit example app (first launch at the last step; its interrupted first launch at step 1, so the migration is still interrupted). `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` passed for the workspace, the shared checks included)
- [x] T023 [US2] In the `interrupted` module of `crates/kafkade-store/src/create.rs` (L23, L24, FR-010 to FR-012, FR-019): the real-kill test creates with a made-up two-step set, and its `expect_points` lists, in order: "made under a temporary name", "before the commit of a step", "after the commit of a step", "before the commit of a step", "after the commit of a step", "migrated under a temporary name", "linked", "put in place", "after the temporary file", "after the rename", "key check written", "after the read-only check", "before the writable open", "after the writable open". Its check classifies every label it is given: before "linked#1", `inspect` finds no library file; from "linked#1", opening succeeds and `progress` is at step 2, with the key check `NeedsRepair` before "after the rename#1"; in every case, every name in the folder is a library file or recognised by `LibraryPaths::leftover`. Before "linked#1", a following `create` succeeds and leaves only the library's files, no leftover (A3); from "linked#1" on, it gives `NotCreated(OpenError::AlreadyExists)` and the snapshot, leftovers included, is unchanged. Update the injected-failure loop `every_step_leaves_no_library_or_one_that_opens` the same way, over `create`'s own stop points only. Run `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create` (verified: `a_killed_create_leaves_only_leftovers_or_a_library_at_its_step` kills at all 14 points, the runner's twice each, and checks every label: before "linked#1" no library file and a clean next creation; from it, a refused next creation with nothing changed and a library at step 2 whose key check needs repair until "after the rename#1"; every name is a library file or a recognised leftover. Passes)

**Checkpoint**: a library at the path has always reached the creation step; User Stories 1 and 2 work on their own.

---

## Phase 5: User Story 3 - A failure after publishing says what is on disk (Priority: P1)

**Goal**: every failure names the stage of [research R6](research.md#r6-when-the-library-counts-as-published-and-what-a-failure-says),
relative to this call, and it matches what is on disk (FR-013, SC-003).

**Independent Test**: `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create` passes the stage
test: each injected failure returns its stage, and `inspect` shows the matching files.

### Tests for User Story 3

- [x] T024 [US3] In the `interrupted` module of `crates/kafkade-store/src/create.rs`: a test that injects a failure with `stop_at` at each of `create`'s and `files.rs`'s own stop points and checks the variant against R6's table and the disk with `inspect`: "made under a temporary name" and "migrated under a temporary name" → `NotCreated`, no library file; "linked" (the temporary name not yet removed, the folder not synced) and "put in place" (after the folder sync) → `PublishedWithoutKeyCheck`, database present, key check absent; "after the temporary file" → `PublishedWithoutKeyCheck`; "after the rename" (before the folder sync) and "key check written" (before the final open) → `Published`, both present. A failure inside a migration step is L25's test (T018). Also: a second `create` racing to a database that appears after its temporary file is made gives `NotCreated(OpenError::AlreadyExists)` and leaves the other library unchanged. Confirm the stage cases fail before T025 (verified: `every_injected_failure_says_what_it_left` (all eight of creating's stop points, each stage and the disk checked with `inspect`, then `left_as_it_should`) and `a_library_that_appears_while_creating_is_left_alone` (a test-only hook writes a file at the path before the link). Written after T025 and T026, so they weren't seen failing first; both pass)

### Implementation for User Story 3

- [x] T025 [US3] In `crates/kafkade-store/src/files.rs`: split `link_into_place` so the caller knows whether the link happened (the link's failure, `AlreadyExists` included, is before; removing the temporary name and syncing the folder are after), and make `write_in_one_step` report whether its rename happened. `Library::repair_key_check` keeps its behaviour and errors (verified: `link_into_place` and `write_in_one_step` return `Failed { error, in_place }`, converted to `OpenError` for their other callers; `repair_key_check` unchanged)
- [x] T026 [US3] In `crates/kafkade-store/src/create.rs`: map each failure to its stage from T025's results, per R6's table. Document each `CreateError` variant's next step for the app, and that `published() == false` never means the path is empty. T024 passes; T023 still passes (verified: `create` maps each failure to R6's stage, and each variant's documentation says what to do next and that `published() == false` never means the path is empty. Checks: clippy plain and with `sqlcipher-tests`, `cargo doc -D warnings`, `cargo +1.91 check --locked`, 41 SQLCipher test binaries)

**Checkpoint**: an app always knows whether this call published, and what to do next.

---

## Phase 6: User Story 4 - An app knows when it may reuse a saved key (Priority: P2)

**Goal**: the key reuse rule (spec D2) is stated in the crate's documentation as in the format, and the tests show it
never leads to creating over a library file.

**Independent Test**: `cargo test --locked -p kafkade-store --features sqlcipher-tests --test inspect key_reuse` passes.

- [x] T027 [US4] In `crates/kafkade-store/tests/inspect.rs`: a `key_reuse` test over every state T013 builds: a fresh `inspect` finds `present.any_library_file()` false exactly for the empty folder and the leftovers-only states, and `create` with the same key then succeeds; whenever it is true, `create` gives `NotCreated(OpenError::AlreadyExists)` and changes nothing ([data-model.md](data-model.md#inspection) "Key reuse rule") (verified: `key_reuse_follows_the_library_files_present` over 16 states: reusable exactly for the empty folder, each kind of leftover, all of them, and a name that only looks like one; refused unchanged as `NotCreated(AlreadyExists)` for a library, a library with a leftover, a database alone, an empty or unencrypted file, a folder at the database's name, and each other library file alone. Passes)
- [x] T028 [US4] In `crates/kafkade-store/src/inspect.rs` (`Present::any_library_file`) and `crates/kafkade-store/src/lib.rs` (crate docs): state the key reuse rule with the format's wording ([contracts/refusal-rows.md](contracts/refusal-rows.md)), including that a `CreateError` alone never decides it; the preconditions (the app serializes launch and creating at one path); and what an app does at launch for each `Database` state: absent → create if no library file, else refuse; not a file, not encrypted, doesn't open → refuse, never create; needs repair → open with repair allowed; readable → open, then migrate (verified: `Present::any_library_file` states the rule, and that a creation's error alone never decides it; the crate docs' "Creating" section states it with the format's wording, the preconditions, and the "Launching" example gives the step for each `Database` state)

**Checkpoint**: the rule is documented and tested.

---

## Phase 7: User Story 5 - The names are public, and the rows and documents prove the rules (Priority: P2)

**Goal**: the documents describe both calls, the names, the preconditions and the key reuse rule (FR-016, FR-020), and
every row has its test (FR-018).

**Independent Test**: `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps` passes; each of L21
to L28 has a named test, listed on T032's line.

- [x] T029 [P] [US5] In `docs/design.md` "Safe opening": add lines for inspecting, creating a migrated library, opening never creating files before it decides and never opening the database outside SQLite, and the app serializing launch, linking to this spec (FR-020) (verified: `docs/design.md` "Safe opening" has a line for inspecting, creating a migrated library, never opening the database outside SQLite, and the serialized launch, linking to spec 010)
- [x] T030 [P] [US5] In `docs/conventions.md` "Using a release": how an app launches (serialized; inspect, then open or create), creating with the set and `last_step()` at one path at a time, the key reuse rule, and moving from 0.2.x as in [contracts/store.md](contracts/store.md#moving-an-app) (FR-020) (verified: `docs/conventions.md` "Using a release": the launch steps, creating with the set and `last_step()` one at a time at a path, the key reuse rule, and moving from 0.2.x)
- [x] T031 [P] [US5] In `crates/kafkade-testkit/README.md`: C3's row says creating's steps include the migrations, and "not found" is correct before the library is linked into place (verified: `crates/kafkade-testkit/README.md`: C3 says "not found" holds until the library is linked into place, after its migrations, and that `create`'s migrations are among the steps the store's own tests stop at)
- [x] T032 [US5] In `crates/kafkade-store/src/lib.rs`: the crate docs gain "Inspecting" and "Creating" sections and an example of each, and the existing example and the "Opening" text use the new `create`. Run `cargo test --locked -p kafkade-store --doc` and `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps`. List each row L21 to L28 and its test names on this line (verified: crate docs gain "Inspecting", "Creating" and "Launching" (an example that inspects, then creates or opens), and "Opening" names `inspect` and `LibraryPaths`; `cargo test --locked -p kafkade-store --doc` (2 passed, both builds) and `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps` passed. Rows and tests: L21 and L22 `tests/inspect.rs` (15 tests, L22 in `l22_a_journal_to_roll_back_or_a_log_without_its_index_needs_repair`); L23 and L24 `create.rs` `a_killed_create_leaves_only_leftovers_or_a_library_at_its_step`; L25 `tests/create.rs` `l25_a_failing_step_is_reported_and_nothing_appears`; L26 `l26_an_invalid_set_or_step_is_refused_before_any_file_is_touched`; L27 `open.rs` `an_empty_stray_journal_beside_a_write_ahead_library_is_read_without_writing`, `a_zeroed_stray_journal_beside_a_write_ahead_library_is_read_without_writing`, `a_refusal_after_the_read_only_check_leaves_a_stray_journal_library_unchanged` and `refusals.rs` `l27_a_write_ahead_library_with_a_stray_journal_is_read_without_writing`; L28 `refusals.rs` `l28_opening_and_inspecting_keep_the_locks_a_connection_in_this_process_holds`)

**Checkpoint**: every user story is done, and the documents match the code.

---

## Phase 8: Polish and checks

- [x] T033 In `CHANGELOG.md` under `Unreleased`: **Added** `inspect` and its types, `LibraryPaths`, `CREATING`, `WRITING_KEY_CHECK`, `Leftover`, `MigrationSet::last_step`; **Changed** (breaking) `create` takes the set and step and returns `CreateError`, with how to move, and apps serialize launch and creating at one path; **Fixed** opening no longer creates `-shm` and `-wal` for a write-ahead-log library with a stray journal, and no longer opens the database file outside SQLite, which on Linux and macOS released the locks of the app's own open connections. Say whether it fixes a security problem as plan P1 decides. Run `npm run lint:markdown` (verified: `CHANGELOG.md` Unreleased: a summary that says it breaks `create` and fixes no security problem (P1), Added, Changed (breaking, with the one-line move) and Fixed (the lock release, the stray-journal side files); `npm run lint:markdown` and `npm run check:affected` passed)
- [x] T034 Run every check in [quickstart.md](quickstart.md) and the repository's: `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `--features sqlcipher-tests`; `cargo test --locked` and `cargo test --locked --features sqlcipher-tests`; `cargo +1.91 check --locked`; `scripts/check-crypt-deps.sh`; `cargo deny check`; `vectors/crypt/make.py --check vectors/crypt/v0.json`; `npm run lint:markdown`; `npm run check:affected` (verified: on macOS, 2026-12-29: `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` plain and with `--features sqlcipher-tests`, `cargo test --locked` and `cargo test --locked --features sqlcipher-tests`, `cargo +1.91 check --locked`, `scripts/check-crypt-deps.sh`, `cargo deny check`, `npm run lint:markdown`, `npm run check:affected` and `cargo doc -D warnings` all exited 0. `vectors/crypt/make.py --check vectors/crypt/v0.json` couldn't run locally (`No module named 'argon2'` in the system Python, which the repository's rules say not to install into); nothing under `crates/kafkade-crypt` or `vectors/` changed on this branch, and CI's **Vectors** job passed on every run)
- [x] T035 Fill the plan's Verification table with each command, result and evidence; SC-004 stays "Blocked: needs kora" until kafkade/kora#82 resumes on the release (verified: the plan's Verification table has a result and evidence for every row, with real CI run ids; SC-004 is "Blocked: needs kora")
- [x] T036 **Maintainer**: commit, mark the pull request ready, and confirm CI passes in every job, including **Store on Windows** and **CI Pass**. The release (its number, `security/affected.json` entry per P1, and tag) is the maintainer's, later (verified: pull request #51 merged on 2026-12-30 UTC with every check successful, and CI on `main` passed (run 52656963601); released as `v0.3.0` (#52) on 2026-12-30, GitHub release published and immutable, with a `security/affected.json` entry listing no fixes)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T002 waits for the maintainer.
- **Foundational (Phase 2)**: after T002. T004 (Windows) must pass before T009 relies on the probe. T005 and T006 can
  start while T004 waits; T007 needs T005; T008 needs T007; T010 and T011 need T009.
- **User Story 1 (Phase 3)**: after Phase 2.
- **User Story 2 (Phase 4)**: after Phase 2 and T016, because its tests use `inspect` (T018, T023).
- **User Story 3 (Phase 5)**: after User Story 2.
- **User Story 4 (Phase 6)**: after User Stories 1 and 2.
- **User Story 5 (Phase 7)**: T029 to T031 any time after T002; T032 after User Stories 1 and 2.
- **Polish (Phase 8)**: after everything.

### Within each story

- Tests first, failing, then the code. Types (`JournalFormat`, `Standing`, `CreateError`, `last_step`) before the
  functions that return them.

### Parallel Opportunities

- T005 beside T006 (different files). T006, T008 and T009 all touch `files.rs`: one after the other. T003 runs beside
  them.
- T014 beside T013; T019 beside T020; T029, T030 and T031 beside each other and any code task.

---

## Parallel Example: User Story 2

```bash
Task: "Add MigrationSet::last_step in crates/kafkade-store/src/set.rs"
Task: "Add CreateError in crates/kafkade-store/src/outcome.rs"
```

## Parallel Example: User Story 5

```bash
Task: "Safe opening lines in docs/design.md"
Task: "Using a release in docs/conventions.md"
Task: "C3 in crates/kafkade-testkit/README.md"
```

---

## Implementation Strategy

### MVP first

1. Phase 1 and the maintainer's acceptance of the format text.
2. Phase 2, with Windows confirming the probe and the keyless read.
3. User Story 1, then User Story 2: kora's pilot needs both (P14 and P15).
4. Stop and validate with the quickstart.

### Incremental delivery

User Story 3 makes the failure results exact, User Story 4 states the rule apps rely on, User Story 5 completes the
documents. Each leaves both builds passing.

---

## Notes

- `inspect` and `open` share the first look (R11) and the read of research R1; a change to one is a change to both.
- A runner test point fires once per step; `kafkade-testkit` numbers repeats (`#1`, `#2`), and `expect_points` names
  them without numbers, once per expected occurrence.
- Commit only through the maintainer, after each phase.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
