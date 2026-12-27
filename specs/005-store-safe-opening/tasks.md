# Tasks: Safe opening of an encrypted library in kafkade-store

**Input**: Design documents from `/specs/005-store-safe-opening/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Accepted by the maintainer on 2026-12-27, and implementation authorized the same day ("accept tasks and
/speckit-implement").

**Tests**: Included. The spec requires them: every refusal row is a test (FR-020, D3), and SC-001 to SC-007 are
test results. In each story, the tests are written first and must fail before the code is written.

**Organization**: By user story, in the order the code needs them. User Story 2 (opening) comes before User Story 1
(creating), because `create` hands its new library back through the open path. The tests build their libraries with
a helper that uses SQLCipher directly, so opening can be tested before `create` exists. User Stories 3 and 4 build on
opening. User Story 5 closes the proof.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, push, pull request, tag and
  release is one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-store/`, `docs/`, `specs/005-store-safe-opening/`.
- **The format is the contract.** Tasks cite the [vault format](../../docs/vault-format.md), the
  [contracts](contracts/) and [data-model.md](data-model.md) instead of repeating them.
- **Test data is made up.** App ids such as `test-app` and `other-app`, and keys from `DatabaseKey::generate()` or
  fixed made-up bytes. Every library lives in a temporary folder the test makes and removes.
- **SQLCipher-only tests** start with `#![cfg(feature = "sqlcipher-tests")]`. Plain-build tests start with
  `#![cfg(not(feature = "sqlcipher-tests"))]`.

---

## Phase 1: Setup

**Purpose**: The format says what must be refused, and the crate builds with its new features, still with no
opening code.

- [x] T001 Add the key check's file name to "Local library", and a new "Local library" section with rows L1 to L18 to "Records that must be refused", in `docs/vault-format.md`, worded exactly as in [contracts/refusal-rows.md](contracts/refusal-rows.md) (spec D1, D3) (verified: added to `docs/vault-format.md` "Local library" and a new "Local library" section under "Records that must be refused", matching contracts/refusal-rows.md; `npm run lint:markdown` passed)
- [x] T002 **Maintainer**: read T001's wording in `docs/vault-format.md`. Agents stop here until the maintainer accepts it or asks for changes (verified: accepted by the maintainer on 2026-12-27, "accept the wording")
- [x] T003 In `crates/kafkade-store/Cargo.toml`: add `kafkade-crypt` (path `../kafkade-crypt`, the workspace version) and `zeroize = "1.9"`; add features `sqlcipher = []` and `sqlcipher-tests = ["sqlcipher", "rusqlite/bundled-sqlcipher-vendored-openssl"]`; add `sha2` to the dev-dependencies; replace `[lints] workspace = true` with `[lints.rust] unsafe_code = "deny"` (plan P1, P2; research R10). Update the description to mention opening. Run `cargo check --locked` after letting Cargo update `Cargo.lock` once with `cargo check` (verified: `cargo check --locked`, `cargo +1.91 check --locked`, `cargo deny check` and `scripts/check-crypt-deps.sh` passed; `Cargo.lock` gained only the new edges)
- [x] T004 In `crates/kafkade-store/src/lib.rs`: change `#![forbid(unsafe_code)]` to `#![deny(unsafe_code)]`, and declare the new modules `outcome`, `engine`, `key`, `files`, `open` and `create`, each empty for now (plan P1) (verified: both clippy runs with `-D warnings` passed; the modules hold only a doc comment)
- [x] T005 [P] Create `crates/kafkade-store/tests/common/mod.rs`: a temporary folder that removes itself; made-up app ids and keys; `snapshot(path)` recording, for the database and each file in [data-model.md](data-model.md#the-librarys-files) "The library's files", whether it exists, its size and its SHA-256; and, under `sqlcipher-tests`, a builder that makes a library directly with `rusqlite` (raw key, a small table, either rollback-journal or write-ahead-log mode), writes or omits its key check with `kafkade_crypt::KeyCheck`, flips one bit in page 1, and leaves a hot rollback journal by stopping a write part way (verified: a throwaway smoke test, since removed, passed on both builds: snapshots, a cleanly closed write-ahead-log library, a hot rollback journal and an exclusive hold)

**Checkpoint**: `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` still pass, with the
runner's tests unchanged.

---

## Phase 2: Foundational

**Purpose**: Verify SQLite's behaviour first, then build the pieces every story uses: the results, the engine checks,
the key call and the file helpers.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [x] T006 Verify first, research R3: in `crates/kafkade-store/tests/readonly_probe.rs` (SQLCipher only), pin down with tests what a read-only connection (`SQLITE_OPEN_READ_ONLY`, no `CREATE`, URI with `readonly_shm=1`) does on (a) a write-ahead-log library closed cleanly, (b) one with a `-wal` left by an open writer, (c) a hot rollback journal: which extended codes come back, and which side files appear, change or remain. Record the findings in `specs/005-store-safe-opening/research.md` R3 under "Verified". If a cleanly closed library can't be checked without leaving or changing files, and the files it creates can't be removed safely, stop and propose a revision to the plan (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests --test readonly_probe` passed, 7 tests; findings in research R3 "Verified". The approach doesn't hold for a cleanly closed write-ahead-log library, so work stopped here and a revision is proposed in the plan's "Revisions")
- [x] T007 Verify first, research R6: in the same file, find the statement that makes SQLCipher write page 1 of an empty keyed database without adding schema or changing `user_version` or `application_id`, and check that the migration runner then sees an empty, unmarked database. Record it in `research.md` R6 under "Verified" (verified: same run; `VACUUM` writes page 1 only, and the runner accepts the file; recorded in research R6 "Verified")
- [x] T008 [P] Create `crates/kafkade-store/src/outcome.rs` with `Provider`, `Repair`, `Opened`, `KeyCheckState`, `OpenError` and `UnsafeEngine`, as in [contracts/store.md](contracts/store.md). `Display` and `Debug` name the result only: never the path, the key or content (FR-005) (verified: both clippy runs with `-D warnings` passed; `Display` names the result only; `Library`'s `Debug` prints no path. `Library` lives here rather than in `open.rs`, which adds its methods)
- [x] T009 [P] Create `crates/kafkade-store/src/engine.rs`: on an in-memory connection, read `PRAGMA cipher_version`, refuse with `NotSqlcipher` when there's no row, parse the leading dotted number and refuse with `TooOld` below the minimum `4.21.0` (data-model.md "Validation", the minimum SQLCipher version); after keying a connection, compare `PRAGMA cipher_provider` with the app's `Provider` (`commoncrypto`, `openssl`, `libtomcrypt`) and refuse with `WrongProvider` (research R2, spec D2). Unit tests for the version parser: `4.21.0 community` passes, `4.20.9 community` and text without a number are refused (verified: `engine::tests` passed, including `l2_versions_below_the_minimum_or_unreadable_are_refused`; the provider is also checked on an in-memory connection keyed with a throwaway key, before any file, as research R2 now records)
- [x] T010 Create `crates/kafkade-store/src/key.rs`, the only module with `#![allow(unsafe_code)]`: under `feature = "sqlcipher"`, build `x'` + 64 lowercase hex digits + `'` from `DatabaseKey::expose()` in `zeroize::Zeroizing` memory, and pass it to `rusqlite::ffi::sqlite3_key_v2` for `main`, with a `SAFETY` comment on each `unsafe` block; without the feature, return `UnsafeEngine::KeySupportNotBuilt` (research R1, plan P1, P2, FR-003) (verified: compiles with and without `sqlcipher`; the only `allow(unsafe_code)` in the crate; every test that opens a library goes through it)
- [x] T011 Create `crates/kafkade-store/src/files.rs`: the names of the library's files from the database path (data-model.md "The library's files"); whether each exists; reading the first 16 bytes and telling empty, plain SQLite and other apart (research R5); writing the key check through a temporary name, sync, rename and folder sync (research R7); putting a file in place with a hard link that fails if the name exists, then removing the temporary name and syncing the folder (research R6). Unit tests for each, in temporary folders (verified: `files::tests` passed on both builds, 9 tests; the read mode follows plan Revision 1)
- [x] T012 [P] Create `crates/kafkade-store/tests/plain_build.rs` (plain build only): `create` and `open` return `UnsafeEngine` (`NotSqlcipher` or `KeySupportNotBuilt`), and the folder is still empty afterwards (L1, SC-004). It fails until T016 and T019 exist (verified: `cargo test --locked -p kafkade-store` --test plain_build passed, 2 tests)
- [x] T013 Create `crates/kafkade-store/tests/refusals.rs` (SQLCipher only), with one test named after each row, starting with `l1` to `l3`: L1 is covered in `plain_build.rs` and noted here; L2 through the version parser's unit tests, noted here; L3 by asking for a provider other than the build's, which must refuse before any file is touched (snapshots before and after) (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --test refusals: `l3_another_provider_is_refused_before_any_file_is_touched` passed; L1 and L2 noted at the top of the file)

**Checkpoint**: the engine checks and the key call compile on both builds; the verified behaviour is recorded.

---

## Phase 3: User Story 2 - An app opens its library, and every failure is told apart (Priority: P1) 🎯 MVP

**Goal**: `open` refuses unsafe database code, checks read-only first, answers with the format's key check table, and
changes nothing unless it opens.

**Independent Test**: Build each case with the test helper, open it, and compare the result and every file's
snapshot before and after.

### Tests for User Story 2

- [x] T014 [US2] In `crates/kafkade-store/tests/refusals.rs`, add tests `l4` to `l11` and `l15`, each with snapshots before and after and the exact result from [contracts/store.md](contracts/store.md); `l4` also with a key check and with a `-journal` beside a missing database; `l11` with a key check whose version byte is raised; and a test for acceptance scenario 1 (right key and matching key check open a writable library). They must fail first (verified: written before `open` existed, so they failed to compile; now pass)

### Implementation for User Story 2

- [x] T015 [US2] In `crates/kafkade-store/src/open.rs`, write the read-only check: engine checks (T009); `NotFound` if the database is missing, without opening anything; `NotEncrypted` for empty or plain files (T011); a read-only connection as verified in T006; key (T010); provider (T009); read page 1 (`SELECT count(*) FROM sqlite_schema`); map `SQLITE_NOTADB` to "doesn't open", busy and locked codes to `Busy`, and the read-only extended codes to `NeedsRepair` (research R3, R4); read the key check, `Missing` when absent, and compare with `kafkade_crypt::KeyCheck::compare`; decide as in [data-model.md](data-model.md#what-opening-decides) "What opening decides"; close, and remove side files only as T006 found safe (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --test refusals passed)
- [x] T016 [US2] In `crates/kafkade-store/src/open.rs`, after the read-only check says "opens", open for writing without `SQLITE_OPEN_CREATE`, key it, check the provider, read page 1 again, and return `Opened` with the key check state; a failure here is `CantWrite` or the mapped result, never a retry that creates (FR-013). Define `Library` (holds the connection, derefs to it, `into_connection`), and re-export the interface from `crates/kafkade-store/src/lib.rs` as in [contracts/store.md](contracts/store.md) (verified: the same run; the writable connection is opened only after the read-only check passes, without `SQLITE_OPEN_CREATE`)
- [x] T017 [US2] Run `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` until `l3` to `l11` and `l15` pass, and `cargo test --locked -p kafkade-store` for the plain build's `open` half of `plain_build.rs` (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --test refusals passed, and `cargo test --locked -p kafkade-store` passed)

**Checkpoint**: an app can open a library safely; every non-opening result leaves the files unchanged.

---

## Phase 4: User Story 1 - An app creates a new library (Priority: P1)

**Goal**: `create` makes a complete library or nothing, and refuses when anything of a library is already there.

**Independent Test**: Create in an empty folder, close, and open with the same key: it matches. Open the file with
plain `rusqlite` and no key: it doesn't read.

### Tests for User Story 1

- [x] T018 [P] [US1] In `crates/kafkade-store/tests/refusals.rs`, add `l16`: creating is refused, with every file unchanged, when each one of the database, `-journal`, `-wal`, `-shm` and `.kchk` exists in turn. In `crates/kafkade-store/tests/create.rs` (SQLCipher only), test acceptance scenario 1: a new library opens with `KeyCheckState::Matches`, its database file doesn't start with the plain SQLite header, and the migration runner sees it as empty and unmarked. They must fail first (verified: failed before `create` existed; now pass)

### Implementation for User Story 1

- [x] T019 [US1] Create `crates/kafkade-store/src/create.rs` following research R6's five steps, with the page-1 statement verified in T007: refuse with `AlreadyExists`; engine checks; remove leftover `<name>.creating-*` files; make the database under a new `.creating-` name, key it, check the provider, write page 1, close and sync; hard-link it into place (T011); write the key check (T011); open it through T016's writable path and return the `Library`. Use `SQLITE_OPEN_CREATE` only here (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --test create --test refusals passed)
- [x] T020 [US1] In `crates/kafkade-store/src/create.rs`, add a hook that exists only under `#[cfg(test)]` and stops `create` after each of its steps, and a `#[cfg(test)] mod interrupted` that, for every step, stops there and then opens the path with `open`: the result is `NotFound`, or `Opened` with `NeedsRepair`, never `ProbablyDamaged` or `WrongKeyOrDamaged` (research R8, SC-005, FR-010) (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --lib create::interrupted passed, stopping after each of five steps)
- [x] T021 [US1] Run `cargo test --locked -p kafkade-store --features sqlcipher-tests` (`refusals`, `create`, `--lib create::interrupted`) and `cargo test --locked -p kafkade-store` (`plain_build`) until they pass (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` and `cargo test --locked -p kafkade-store` passed)

**Checkpoint**: User Stories 1 and 2 together are what a pilot needs to encrypt through shared code.

---

## Phase 5: User Story 3 - A journal must be repaired first (Priority: P2)

**Goal**: A journal that must be repaired is reported, and repaired only when the app allows it and the key check
matches.

**Independent Test**: Leave a hot journal behind with the test helper, then open with and without repair allowed,
with a matching key check and without one.

### Tests for User Story 3

- [x] T022 [US3] In `crates/kafkade-store/tests/refusals.rs`, add `l12`, `l13` and `l14` with a hot rollback journal, and again with a write-ahead log if T006 found a case SQLite reports as needing recovery. `l12` and `l14` compare snapshots; `l13` checks `repaired == true` and that the table written before the interrupted change reads as SQLite's recovery leaves it. They must fail first (verified: failed before `repair_key_check` existed; L12 to L14 run with a hot rollback journal and with a log whose index is missing)

### Implementation for User Story 3

- [x] T023 [US3] In `crates/kafkade-store/src/open.rs`, when the read-only check says `NeedsRepair` and the app passed `Repair::AllowIfKeyCheckMatches`, repair only if the key check is `Matches` (spec D4, FR-017): open for writing as in T016, let SQLite recover, re-run the read of page 1, and return `Opened` with `repaired: true`. Otherwise return `NeedsRepair`, having changed nothing (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --test refusals: `l12`, `l13`, `l14` passed; the repair logic is in `open`)

**Checkpoint**: crash recovery is explicit and never happens with an unproven key.

---

## Phase 6: User Story 4 - An app repairs its key check (Priority: P2)

**Goal**: An app can rewrite a missing or wrong key check after the library opened, and never replaces a newer one.

**Independent Test**: Delete or change the key check, open, repair, and open again with a match.

### Tests for User Story 4

- [x] T024 [US4] In `crates/kafkade-store/tests/refusals.rs`, add `l17` (newer key check: `KeyCheckNewer`, file unchanged) and `l18` (matching key check: `KeyCheckFine`). In `crates/kafkade-store/tests/create.rs`, test acceptance scenario 1 of User Story 4: delete the key check, open (`NeedsRepair`), repair, open again (`Matches`). They must fail first (verified: failed to compile before `repair_key_check` existed; now pass)

### Implementation for User Story 4

- [x] T025 [US4] Add `Library::repair_key_check(&self, key, app)` in `crates/kafkade-store/src/open.rs`: prove `key` again with a read-only connection and page 1; read the current key check; refuse with `KeyCheckNewer` for `Unsupported` and `KeyCheckFine` for `Matches`; otherwise make a new one with `kafkade_crypt::KeyCheck::make` and write it with T011's atomic write (FR-018, data-model.md "Validation", the repaired key check) (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests` --test refusals --test create passed; `Library` keeps the provider so the key can be proved again)
- [x] T026 [US4] In `crates/kafkade-store/src/files.rs`, add `#[cfg(test)] mod key_check_write` tests that stop the write before and after the rename and check that the old or the new key check is there, whole (FR-019) (verified: written with T011, in `files::tests::key_check_write`; passed)

**Checkpoint**: every row of the key check table has a way forward that never replaces a library.

---

## Phase 7: User Story 5 - The refusal rows prove the rules (Priority: P1)

**Goal**: Every row in the format has its test, on both builds, under **CI Pass**.

**Independent Test**: Compare the format's "Local library" rows with the test names, and run both builds.

- [x] T027 [US5] Compare the rows L1 to L18 in `docs/vault-format.md` with the tests in `crates/kafkade-store/tests/refusals.rs`, `plain_build.rs` and `engine.rs`'s unit tests: every row has a test named after it, or a note there pointing to where it is tested. Add any that are missing (FR-020) (verified: every row L1 to L18 has a test named `l<N>_…`: L1 in `plain_build.rs`, L2 in `engine.rs`, L3 to L18 in `refusals.rs`)
- [x] T028 [US5] Confirm `.github/workflows/ci.yml`'s Rust job runs `cargo test --locked` and `cargo test --locked --features sqlcipher-tests`, and that clippy runs with both, so the new tests are under **CI Pass** with no workflow change (FR-021). If anything is missing, add it without renaming any job (verified: `.github/workflows/ci.yml` lines 75 to 79 run clippy and `cargo test --locked` plain and with `--features sqlcipher-tests`; no change needed)

**Checkpoint**: the proof runs on every pull request.

---

## Phase 8: Polish and cross-cutting concerns

- [x] T029 [P] Create `crates/kafkade-store/tests/lifecycle.rs` (SQLCipher only) for SC-007: a key from `kafkade_crypt::DatabaseKey::generate()`, `create`, migrate with a made-up `MigrationSet`, write, close, reopen (`Matches`); another key (`ProbablyWrongKey`); one bit of page 1 changed (`ProbablyDamaged`) on a copy; key check deleted (`NeedsRepair`), repaired, reopened (`Matches`) (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests --test lifecycle` passed)
- [x] T030 [P] Create `crates/kafkade-store/tests/secrecy.rs` (SQLCipher only) for SC-006: for every result the other tests can produce, its `Display` and `Debug` text contain no byte of the key as raw bytes, lowercase or uppercase hexadecimal or Base64, and not the path or folder name (verified: `cargo test --locked -p kafkade-store --features sqlcipher-tests --test secrecy` passed, 3 tests, two of which prove the check catches a planted leak)
- [x] T031 Review `crates/kafkade-store/src/`: `PRAGMA key` appears nowhere (FR-003); `SQLITE_OPEN_CREATE` only in `create.rs` (FR-001); `unsafe` only in `key.rs` (P1); no `remove_file` of the database, a journal file or `.kchk` (FR-006, SC-003); no app names (FR-007); no printing or logging. Record the findings in the plan's Verification table (verified: no `PRAGMA key`; `SQLITE_OPEN_CREATE` only in `create.rs`; `unsafe` only in `key.rs`; `remove_file` only on `.creating-*` and `.kchk.tmp-*`; no app names; no printing or logging; recorded in the plan's Verification table)
- [x] T032 [P] Update the crate's documentation in `crates/kafkade-store/src/lib.rs` (what opening does, the `sqlcipher` feature, an example with `no_run`); `docs/design.md` and `docs/conventions.md` where they say what is built or how apps build SQLite; the "Start here" sentence in `AGENTS.md` and `README.md`'s status, to say safe opening exists, unreleased (verified: crate docs, README, AGENTS.md, docs/design.md and docs/conventions.md updated; doctests passed on both builds; `npm run lint:markdown` passed)
- [x] T033 [P] Add an Unreleased "Added" entry to `CHANGELOG.md` for safe opening: what it does, the `sqlcipher` feature apps must turn on, that it isn't released alone (spec 004 D3), and that the key check's name and rows L1 to L18 are part of the format at version 0 (verified: Unreleased "Added" entry in `CHANGELOG.md`; `npm run lint:markdown` passed)

---

## Phase 9: Verification and documentation

- [x] TV01 Run every command in [quickstart.md](quickstart.md) and the repository's checks (`cargo fmt --check`, both clippy runs, `cargo test --locked` plain and with `--features sqlcipher-tests`, `cargo +1.91 check --locked`, `scripts/check-crypt-deps.sh`, `cargo deny check`, `npm run lint:markdown`, `npm run check:affected`), and fill the plan's Verification table with each command, result and evidence. Mark CI and the release as pending (verified: every command passed on 2026-12-27, including `make.py --check`; the plan's Verification table is filled, with CI and the release pending)
- [x] TV02 Update directly related documentation and the changelog's Unreleased section (T032, T033), and set the spec's and plan's status to "Implemented" only when every row but the release passes (verified: spec and plan set to "Implemented", not released)
- [x] TV03 Update issue #19's checklist only as far as the evidence supports, and only if the maintainer asks (verified: the maintainer asked on 2026-12-27; #19 has no checkboxes, so a [progress comment](https://github.com/kafkade/kafkade-core/issues/19#issuecomment-8128912851) maps each of its points to the evidence. The issue stays open until the release)
- [x] TV04 **Maintainer**: review, commit and open the pull request; then release `v0.2.0` with `kafkade-crypt` (#22), with its entry in `security/affected.json` (FR-022) (verified: #30 and #31 merged with **CI Pass** succeeding; released as `v0.2.0` on 2026-12-27 (GitHub release, immutable))

---

## Dependencies and execution order

### Phase dependencies

- **Setup (Phase 1)**: T001 and T002 come first: the format before the code. T003 to T005 can follow at once.
- **Foundational (Phase 2)**: T006 and T007 come first and may stop the work. T008, T009 and T012 can run side by
  side; T010 needs T008; T011 needs T008; T013 needs T009 and T010.
- **User Story 2 (Phase 3)**: needs Phase 2.
- **User Story 1 (Phase 4)**: needs User Story 2's writable open (T016).
- **User Stories 3 and 4 (Phases 5 and 6)**: need User Story 2; they don't need each other. User Story 4's
  scenario test uses `create` (User Story 1).
- **User Story 5 (Phase 7)**: needs every row's test, so it comes after Phases 3 to 6.
- **Polish and verification (Phases 8 and 9)**: last.

### Within each story

- Tests first, failing; then the code; then the run that makes them pass.
- `open.rs` is one file: T015, T016, T023 and T025 are done in that order, never side by side.

### Parallel opportunities

- T003, T004 and T005 (different files).
- T008, T009 and T012.
- T029, T030, T032 and T033.

---

## Parallel example: Phase 2

```text
Task: "Create outcome.rs with the result types from contracts/store.md"   (T008)
Task: "Create engine.rs with the SQLCipher version and provider checks"     (T009)
Task: "Create tests/plain_build.rs"                                          (T012)
```

---

## Implementation strategy

### MVP first

1. Phase 1, including the maintainer's reading of the format wording (T002).
2. Phase 2, stopping if T006 or T007 finds SQLite behaves differently from research R3 or R6.
3. Phase 3 (User Story 2) and Phase 4 (User Story 1): together, the smallest thing a pilot can use.
4. **Stop and validate**: run the quickstart's commands so far.

### Incremental delivery

1. Add User Story 3 (journal repair), then User Story 4 (key check repair).
2. Close the proof with User Story 5, then polish and verification.
3. The release waits for the maintainer and goes out with `kafkade-crypt` as `v0.2.0`.

---

## Notes

- [P] tasks touch different files and depend on nothing unfinished.
- The [Story] label maps a task to its user story.
- Verify that tests fail before writing the code they test.
- Stage each finished phase and propose its commit; never commit.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task line, for example
  `- [x] T017 … (verified: cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals passed)`.
- If the implementation contradicts the plan, stop and propose a revision for the plan's "Revisions" section instead
  of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is done, stage it and propose a commit as
  `/speckit-git-commit` describes.
