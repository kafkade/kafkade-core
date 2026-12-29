# Tasks: kafkade-testkit with the plaintext scanner and the shared checks

**Input**: Design documents from `/specs/008-testkit-shared-checks/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implementation authorized by the maintainer on 2026-12-27 ("/speckit-implement /rubberduck"), with a review
by a model from another family.

**Tests**: Included. The spec's success criteria are test results, and the plan's Verification table names a test for
each requirement. In each story, tests come first and must fail before the code is written.

**Organization**: By user story. User Stories 1 and 2 share `src/scan.rs` and run in order. The shared checks in
`kafkade-store` and the example app need User Stories 1 to 4, so they have their own phase after the stories.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Every commit, push, pull request, tag and release is one of these.

## Path Conventions

- The crate is `crates/kafkade-testkit/` ([plan](plan.md#source-code)); paths below without a crate are inside it.
- Contracts: [scanner.md](contracts/scanner.md), [interruption.md](contracts/interruption.md),
  [vectors.md](contracts/vectors.md), [cli.md](contracts/cli.md), [shared-checks.md](contracts/shared-checks.md). Fields
  and rules: [data-model.md](data-model.md).
- **Test data is made up.** Markers such as `KTKMARK7Q2X9ZZ`, keys such as 32 copies of one byte or a printable made-up
  text, app ids such as `test-app`. Each test works in its own temporary folder and removes it.

---

## Phase 1: Setup

**Purpose**: An empty crate builds, passes every existing check, and says it is for tests only.

- [x] T001 Create `crates/kafkade-testkit/Cargo.toml` and `src/lib.rs`: workspace package fields, `[lints] workspace = true`; dependencies `aho-corasick = "1"`, `serde_json = "1"`, `zeroize = "1.9"`; dev-dependencies `kafkade-store`, `kafkade-crypt` and `rusqlite = { version = "0.44", features = ["bundled", "hooks"] }`; feature `sqlcipher-tests = ["kafkade-store/sqlcipher-tests"]`; a `[[bin]]` named `kafkade-scan` with a stub `src/bin/kafkade-scan.rs`. Declare every module in `src/lib.rs` now (`pattern`, `redact`, `scan`, `secrecy`, `interrupt`, `vectors`), each an empty file, so later tasks don't share `lib.rs`. In the root `Cargo.toml`, add the member, `kafkade-testkit = { path = "crates/kafkade-testkit", version = "0.2.0" }` under `[workspace.dependencies]`, and `opt-level = 3` for `aho-corasick` and `memchr` in the dev profile (research R4, R8). Refresh `Cargo.lock` with `cargo update -p kafkade-testkit` (or `cargo generate-lockfile` limited to the new entries), and check that no existing crate's version changed (verified: `cargo build --locked` passes; `Cargo.lock` gained only `aho-corasick` 1.1.5 and `kafkade-testkit`)
- [x] T002 [P] Write `crates/kafkade-testkit/README.md`: what the crate is, that apps add it only under `[dev-dependencies]` from a release tag as the [conventions](../../docs/conventions.md#using-a-release-in-an-app) show, that it never ships in an app, and a "Shared checks" heading that T029 fills (FR-001) (verified: README written; its Shared checks section waits for T029)
- [x] T003 Run `cargo build --locked`, `cargo build --locked --features sqlcipher-tests`, `cargo +1.91 check --locked`, `cargo deny check`, `scripts/check-crypt-deps.sh`, the web build of `kafkade-crypt` as CI runs it, and `cargo tree --locked -e normal -i kafkade-testkit` (no crate depends on it normally); change `deny.toml` only if a check fails, and say why (FR-001, FR-005) (verified: plain and `sqlcipher-tests` builds, `cargo +1.91 check --locked`, `cargo deny check` (advisories, bans, licenses, sources ok), `scripts/check-crypt-deps.sh` and the web build pass; `cargo tree -e normal -i kafkade-testkit` lists no dependent)

**Checkpoint**: The workspace builds with three crates, and every existing check passes.

---

## Phase 2: Foundational

**Purpose**: Check the research's assumptions first, then the patterns and redaction every story uses.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [x] T004 Verify first (research R3): in `tests/verify_first.rs` and in a `#[cfg(test)]` module of `crates/kafkade-store/src/files.rs`, run the current test binary again with `--exact <name> --nocapture --test-threads=1`, the name taken from a first version of `this_test!()`, and check that the child sends a framed `started` message on standard error and that the parent's setup didn't run in it. This tries both an integration-test target and `kafkade-store`'s unit-test target, so it first adds `kafkade-testkit` to `crates/kafkade-store/Cargo.toml`'s dev-dependencies. If either fails, stop and propose a plan revision (verified: `verify_first::the_child_runs_this_test_and_never_the_setup` and `kafkade-store` `files::tests::an_interruption_check_reaches_this_crate_s_unit_tests`, plain and `sqlcipher-tests`, pass)
- [x] T005 Verify first (research R1): in `tests/verify_first.rs`, count the progress handler's calls over a fixed `rusqlite` operation on made-up data twice and compare; then stop a child at the same tick twice and compare the files left (sizes and hashes) and a phase recorded by the operation. If they differ, stop and propose a plan revision (verified: `verify_first::a_tick_is_the_same_moment_in_every_run` passes)
- [x] T006 Verify first (research R2): in `tests/verify_first.rs`, make a **hot** rollback journal on an unencrypted made-up database: commit rows holding the marker, set a small `cache_size`, start a transaction that changes those pages until SQLite writes to the database file, then kill the child with `Child::kill`. Check that the journal exists, holds the marker (the pages it saved) and that reopening rolls it back. Do the same for WAL mode with checkpoints off (`wal_autocheckpoint = 0`). Record T004 to T006's results in `research.md` under a new "Verified" heading (verified: `verify_first::a_killed_transaction_leaves_a_hot_journal` and `a_killed_wal_writer_leaves_its_commit_in_the_log` pass; recorded in research.md under Verified)
- [x] T007 [P] Create `src/pattern.rs`: `Marker` (data-model.md `Marker.text`, `Marker.number`), `Secret` (`Secret.bytes`, `Secret.number`, wiped on drop with `zeroize`) and `Form` (`Form`'s eight values); each marker's UTF-8, UTF-16LE and UTF-16BE bytes; each secret's raw, hexadecimal, base64 (standard and URL-safe, the stable middle of each of the three alignments) and decimal-list forms (research R5). `Debug` prints only the number. Unit tests in the same file check each form against values worked out by hand (verified: `cargo test -p kafkade-testkit --lib pattern` passes, including RFC 4648 base64 values and overlapping matches)
- [x] T008 [P] Create `src/redact.rs`: replace every part of a path and every line of text that holds a marker in any letter case or a secret in any form with `<name with marker N>` or `<secret N>` ([scanner contract](contracts/scanner.md#the-report), plan Revision 1); unit tests in the same file (verified: `cargo test -p kafkade-testkit --lib redact` passes)

**Checkpoint**: Children run and stop as the research says; patterns and redaction are tested.

---

## Phase 3: User Story 1 - An app proves no content is readable at rest (Priority: P1) 🎯 MVP

**Goal**: A scan finds every marker and secret in every listed form and place, and finds nothing in a clean folder.

**Independent Test**: Scan made-up folders with and without the marker in each encoding and place.

### Tests for User Story 1

- [x] T009 [P] [US1] Write `tests/scan.rs`: for each form in [contracts/scanner.md](contracts/scanner.md#what-is-searched), a folder with the pattern gives exactly one finding and the same folder without it gives none, with base64 both padded and unpadded at each alignment (SC-001); a marker inside another pattern, and a secret whose hexadecimal form contains a marker-like run, each give their own finding (overlapping matches); a marker and a secret across a 1 MiB boundary are found (FR-013); an unencrypted SQLite library with the marker, once with its WAL and once with a hot rollback journal made as in T006, gives a finding in each file holding it, after asserting both files exist (User Story 1, scenario 3); the report's sections and searched-forms line (FR-012); a scanned folder's file contents, sizes, modification times and permissions are unchanged afterwards (FR-004) (verified: `cargo test -p kafkade-testkit --test scan` passes, 9 tests: every marker and secret form, base64 at each offset padded and unpadded in both alphabets, overlapping patterns, a piece boundary, an unencrypted library with its WAL and with a hot journal, the report, and nothing changed)
- [x] T010 [P] [US1] Write `tests/cli.rs`: `kafkade-scan` (`env!("CARGO_BIN_EXE_kafkade-scan")`) on a clean folder exits 0, on a folder with a finding exits 1, and with a bad option, weak marker or short secret exits 2; markers and secrets are read only from files; `--exclude` and `--reason` show in the report ([contracts/cli.md](contracts/cli.md), FR-014) (verified: `cargo test -p kafkade-testkit --test cli` passes, 4 tests)
- [x] T011 [P] [US1] Write `tests/large.rs`: one `#[ignore]` test that writes 1 GiB of made-up files in a temporary folder, scans it, prints the time and fails above 60 seconds (SC-008) (verified: `cargo test -p kafkade-testkit --test large -- --ignored --show-output` scanned 1.00 GiB in 2.4 s, debug build, on an Apple silicon Mac)

### Implementation for User Story 1

- [x] T012 [US1] Implement `src/scan.rs`: `Root` (data-model.md `Root.path`, `Root.may_be_empty`), `Exclusion` (`Exclusion.path`, `Exclusion.reason`), `Finding` (`Finding.path` redacted with `src/redact.rs`, `Finding.pattern`, `Finding.form`; kept as a set) and `Report` (`Report.passed`): walk each root without following links, read regular files in 1 MiB pieces with an overlap of the longest pattern less one, search with two `aho-corasick` automata built with `MatchKind::Standard` and searched with `find_overlapping_iter` (one ignoring ASCII case), map each automaton pattern to every pattern number and form it belongs to, search names, and print the report as the [contract](contracts/scanner.md#the-report) sets out; `Report::assert_passed` (FR-006, FR-007, FR-012, FR-013) (verified: by T009 and T011)
- [x] T013 [US1] Implement `src/bin/kafkade-scan.rs` with the standard library's argument parsing, as [contracts/cli.md](contracts/cli.md) sets out (FR-014) (verified: by T010)
- [x] T014 [US1] Add a step to the **Rust** job in `.github/workflows/ci.yml`, after the timing step: "Scan 1 GiB in under a minute (run alone)", `cargo test --locked -p kafkade-testkit --test large -- --ignored` (SC-008) (verified: step added after the timing step in the Rust job; the CI run is pending)

**Checkpoint**: `cargo test --locked -p kafkade-testkit --test scan --test cli` passes, and so does the 1 GiB test.

---

## Phase 4: User Story 2 - A scan can't pass by mistake (Priority: P1)

**Goal**: Every way a scan could read nothing, or less than everything, fails it.

**Independent Test**: Scan a missing folder, an empty folder, a folder with an unreadable file and one with a link.

### Tests for User Story 2

- [x] T015 [P] [US2] Write `tests/fails_closed.rs`: markers under 12 characters or with other characters, and secrets under 16 bytes, are refused (FR-008); a missing root, a root that is a file, a root that is a symbolic link (refused), a root reached through a linked parent folder (scanned at its real path), an exclusion that is or passes through a link below the root (refused, so excluding a link to a file holding the marker never hides it), an empty root unless allowed, a root whose only file is excluded, a folder that can't be listed (Unix, `chmod 000`) and an unreadable file (Unix, `chmod 000`), the last two skipped when run as root, each fail (FR-009); a link to a folder holding the marker isn't followed and is listed (FR-010); a FIFO fails as not regular, and passes when excluded by its exact path (Unix); an exclusion is listed with its reason code; a path that only looks like a pattern matches only itself; an exclusion outside every root or of a folder is refused (FR-011) (verified: `cargo test -p kafkade-testkit --test fails_closed` passes, 11 tests)
- [x] T016 [P] [US2] Write a `#[cfg(test)]` unit test in `src/scan.rs`, through a test-only hook after each file is read, that a file grown, touched or removed during its read fails the scan as `Changed`, and that a file added to a folder already listed fails it at the second listing (FR-009) (verified: `cargo test -p kafkade-testkit --lib scan` passes, 4 tests: grown, removed, touched and added)

### Implementation for User Story 2

- [x] T017 [US2] Add the fail-closed rules to `src/scan.rs`: input checks for data-model.md `Marker.text`, `Secret.bytes`, `Exclusion.path` and `Exclusion.reason`; each root resolved to its real path once, before the scan, a root that is itself a link refused, and an exclusion with a link below its root refused; `ScanFailure`'s six cases (data-model.md `ScanFailure`), with length and modification time compared before and after each read and a second listing at the end; emptiness counted by files read (data-model.md `Root.may_be_empty`); listing errors as `Unreadable`; links below a root and excluded non-regular files listed; `Report.passed` false on any failure (verified: by T015 and T016)

**Checkpoint**: `cargo test --locked -p kafkade-testkit --test fails_closed` and the unit test pass.

---

## Phase 5: User Story 3 - An interrupted operation leaves a library that opens, or none (Priority: P1)

**Goal**: A child process is stopped at every named point and at seeded ticks; after each, the test's check, a witness
and a scan run, and any failure repeats from its number.

**Independent Test**: A test operation broken on purpose is caught; a correct one passes every stop.

### Tests for User Story 3

- [x] T018 [P] [US3] Write `tests/interrupt.rs`: an operation with named points and ticks from a progress handler on an unencrypted made-up database is stopped at each point and at seeded ticks, and the check sees each `Stop` (FR-015); `expect_points` and `expect_ticks` fail a run that reaches nothing, and a point reached twice is stopped at as `name#1` and `name#2`; an operation that writes the marker unencrypted before "encrypting" fails by the scan (FR-016, User Story 3, scenario 5); a control whose leaked journal disappears when the check reopens the database still fails, because the scan runs first; a stop replayed with `KAFKADE_TESTKIT_STOP=<test name>@tick:<k>` leaves the same files as the first time, and other tests in the binary ignore it (FR-017, SC-006); a witness catches a file made again in its place, and one removed (FR-018); an operation whose ticks end earlier on a replay (it reads a count the setup changes between runs) fails as "not repeatable"; a wrong test name fails as "child didn't run the test"; a child that panics fails as "child failed"; an operation that never stops fails as "timed out" with `timeout` set to one second, and leaves no child running; a check that fails gives only its fixed code, a check child that sends no result, two results or a malformed message fails as "bad message" with nothing from it shown, and one that panics fails as "check failed" with nothing it printed reaching the test's output, since checks run in a child; and the child's other output is dropped. Each failure is read through `Interruption::try_run`, which returns it instead of panicking (verified: `cargo test -p kafkade-testkit --test interrupt` passes, 16 tests and one run only by another)

### Implementation for User Story 3

- [x] T019 [US3] Implement `src/interrupt.rs` as [contracts/interruption.md](contracts/interruption.md) sets out: `point`, `tick`, `this_test!()`; `Interruption` (data-model.md `Interruption`, its timeout 60 seconds unless set) with `setup`, `operation`, `check`, `markers`, `secrets`, `extra_roots`, `witness` (data-model.md `Witness.path`, `Witness.bytes`), `expect_points`, `expect_ticks` and `timeout`; `Stop` (data-model.md `Stop`); the child dispatching before anything else; framed messages on standard error, with both pipes read at once; the count run, each named point, seeded runs with SplitMix64 from a fixed seed per test made from its name (plan P1) with `KAFKADE_TESTKIT_RUNS`, `KAFKADE_TESTKIT_SEED` and `KAFKADE_TESTKIT_STOP=<test name>@…`; the child's `TMPDIR`, `SQLITE_TMPDIR`, `TMP` and `TEMP` inside the run's folder; `Child::kill` then wait, also on timeout; then witness, scan and check, in that order; the check run in a second child, returning a fixed code; failures as the contract lists; every line from a child other than its framed messages dropped, never stored or shown; run folders removed after a pass and kept after a failure; `run` panics with the failure, `try_run` returns it (verified: by T018 and T004 to T006; the child also gets `--include-ignored`, so an ignored test can use it)

**Checkpoint**: `cargo test --locked -p kafkade-testkit --test interrupt` passes.

---

## Phase 6: User Story 4 - Text never carries a secret (Priority: P2)

**Goal**: A test can check any text it captured for a secret, and nothing the crate itself prints holds one.

**Independent Test**: Texts holding a made-up key in each form fail; clean texts pass.

### Tests for User Story 4

- [x] T020 [P] [US4] Write `tests/secrecy.rs`: `secrecy::check` fails for a secret in each form in text, passes for clean text, and its `Leak` (data-model.md `Leak`) shows no secret (FR-019); then gather every text the crate makes in tests (reports with findings, redacted paths and exclusion reasons, each `ScanError` and `ScanFailure`, `Leak`, interruption failures from a child that prints the marker on both streams and a check that panics with it, with the test's own captured output checked too, and the `Debug` of every public type) and check them all against every marker and secret used (FR-003, SC-004) (verified: `cargo test -p kafkade-testkit --test secrecy` passes, 5 tests)

### Implementation for User Story 4

- [x] T021 [US4] Implement `src/secrecy.rs` on `src/pattern.rs`'s secret forms, with `Leak` as data-model.md `Leak` gives it (text number, secret number, form) ([scanner contract](contracts/scanner.md#the-secrecy-check-for-text)) (verified: by T020)

**Checkpoint**: `cargo test --locked -p kafkade-testkit --test secrecy` passes.

---

## Phase 7: User Story 5 - The shared vectors are checked the same way everywhere (Priority: P3)

**Goal**: Vector files are read and run through one helper; `kafkade-crypt` uses it, and every case still runs.

**Independent Test**: `kafkade-crypt`'s tests pass through the helper, and a case changed on purpose fails by its id.

### Tests for User Story 5

- [x] T022 [P] [US5] Write `tests/vectors.rs` with made-up vector files: each refusal in [contracts/vectors.md](contracts/vectors.md#reading-a-file); an unread `expect` field fails the case by id and field; an unread `input` field fails a case that expects success and is allowed in one that expects a refusal; a route of `Elsewhere` with an empty reason is refused; `run` returns the ids run and routed elsewhere; all failures are reported together (FR-020) (verified: `cargo test -p kafkade-testkit --test vectors` passes, 6 tests)

### Implementation for User Story 5

- [x] T023 [US5] Implement `src/vectors.rs`: `VectorFile` (data-model.md `VectorFile.format`, `VectorFile.version`, `VectorFile.cases`), `Case` (`Case.id`, `Case.op`, `Case.input`, `Case.expect`, `Case.random`, `Case.covers`, `Case.fields read`) and `Route` (data-model.md `Route`: `Run`, or `Elsewhere` with a reason), as [contracts/vectors.md](contracts/vectors.md) sets out (research R9) (verified: by T022 and T024)
- [x] T024 [US5] Add `kafkade-testkit` as a dev-dependency of `crates/kafkade-crypt/Cargo.toml`, and move `crates/kafkade-crypt/tests/vectors.rs` and `crates/kafkade-crypt/src/vector_tests.rs` onto the helper, routing by case: the unit test runs every case with `random` or the operation `derive` (crate-private) and asserts it ran 23; the integration test runs the rest and asserts it ran 124, keeping its public round trip of `create_vault`. Check that `vectors/crypt/v0.json` is unchanged (`git diff --exit-code vectors/`, `vectors/crypt/make.py --check vectors/crypt/v0.json`), that `scripts/check-crypt-deps.sh` passes, and, by hand, that changing one expected value fails with that case's id, then undo it (FR-021, SC-007) (verified: `cargo test -p kafkade-crypt` passes: the unit test ran 23 cases and the integration test 124; changing `database_key/protected` by hand failed with that id, then the file was put back and `git diff --exit-code vectors/` passed; `.venv/bin/python vectors/crypt/make.py --check vectors/crypt/v0.json` confirmed 147 of 147; `scripts/check-crypt-deps.sh` and the no-file grep pass)

**Checkpoint**: `cargo test --locked -p kafkade-crypt` and `-p kafkade-testkit --test vectors` pass.

---

## Phase 8: The shared checks in kafkade-store and an example app

**Purpose**: `kafkade-store` passes C1 to C4 in CI (FR-023), and a made-up app runs them with only the shared crates
(FR-024). Needs User Stories 1 to 4.

- [x] T025 Add `rusqlite`'s `hooks` feature to `crates/kafkade-store/Cargo.toml`'s dev-dependencies (`kafkade-testkit` is there from T004). Make the test-only `stop_point` in `crates/kafkade-store/src/files.rs` also call `kafkade_testkit::interrupt::point(name)`, and add test-only points in `crates/kafkade-store/src/open.rs` (before and after a repair, and before the writable open) and `crates/kafkade-store/src/runner.rs` (before and after each step's commit), which do nothing outside the crate's own tests; existing tests unchanged (verified: `cargo test -p kafkade-store` passes plain and with `sqlcipher-tests`, existing tests unchanged; the new points do nothing outside the crate's unit tests)
- [x] T026 In `kafkade-store`'s unit tests (`mod interrupted` in `crates/kafkade-store/src/create.rs`, and new `#[cfg(all(test, feature = "sqlcipher-tests"))]` modules in `src/open.rs` and `src/runner.rs`), add `Interruption`s with `expect_points` over `create`, over `open` with repair allowed on a library left with a hot journal, and over migrating a made-up schema with ticks on the test's connection. The made-up key is a secret and the migrations' rows hold the marker. After each stop: `create` gives a library or "not found" only before "put in place", as the existing test expects; `open` gives a library or "needs repair", never "not found"; the migration is at the step before or after; and no run leaves the key or the marker in any file (C2, C3, C4) (verified: `cargo test -p kafkade-store --features sqlcipher-tests --lib interrupted` passes, 4 tests; the migration test also passed with `KAFKADE_TESTKIT_RUNS=300`)
- [x] T027 Write `crates/kafkade-store/tests/shared_checks.rs`. In both builds, the positive control: an unencrypted made-up database with the marker, its WAL and a hot rollback journal, each made as in T006 and asserted to exist, are found, and an `Interruption` over writing it fails by the scan (FR-023, SC-002). With `sqlcipher-tests`: create, migrate a made-up schema, then save rows holding the marker, leaving the library with its journal, WAL and `-shm` present as the mode gives (asserted), and its `.kchk`, then scan the folder clean (C1); scan for the key and check every `OpenError` and `StoreError` text with `secrecy::check` (C2); `Interruption`s around the public `create`, `open` and `migrate` calls, and over one save with named points before and after its commit and ticks on its connection, with `expect_points`, and `expect_ticks` only where the test holds the connection. For `create`, the library's folder may be empty and "not found" is correct at a stop before the call, and a library must open at a stop after it; there is no witness, since nothing existed before. For the others, a witness on the database, and the check, after the scan, reads the rows back, so the library opens or needs repair with the state before or after, never "not found" (C3, C4). These also run in the **Store on Windows** job (verified: `cargo test -p kafkade-store --test shared_checks` passes, 2 controls, and with `sqlcipher-tests`, 9 tests)
- [x] T028 [P] Write `crates/kafkade-testkit/tests/example_app.rs`, behind `sqlcipher-tests`: a made-up app, `example-notes`, with its own schema and migrations, runs C1 to C4 using only `kafkade-store`, `kafkade-crypt` and `kafkade-testkit`, around the public calls and with ticks on its own connections, as an app would. It builds its own fixtures and shares no code with T027 (FR-024, SC-009) (verified: `cargo test -p kafkade-testkit --features sqlcipher-tests --test example_app` passes, 4 tests)
- [x] T029 Fill the "Shared checks" section of `crates/kafkade-testkit/README.md` from [contracts/shared-checks.md](contracts/shared-checks.md), with how an app shows it passed, what points and ticks can reach, and the [research R6](research.md#r6-sqlites-temporary-files) limit (FR-022) (verified: README section written; `npm run lint:markdown` passes)

**Checkpoint**: `cargo test --locked --features sqlcipher-tests` passes, with the new store and example tests.

---

## Phase 9: Polish and documentation

- [x] T030 [P] Say the testkit exists: the "Built so far" line in `docs/design.md`, the folders that exist today in `docs/conventions.md` and a `kafkade-testkit` dev-dependency line under "Using a release in an app", the crate list in `README.md`, and the "Start here" list of built code in `AGENTS.md` (verified: `docs/design.md`, `docs/conventions.md`, `README.md` and `AGENTS.md` updated; `npm run lint:markdown` passes)
- [x] T031 [P] Add an `Unreleased` "Added" entry to `CHANGELOG.md`: `kafkade-testkit`, its scanner, `kafkade-scan`, interruption checks, secrecy check and vector helper, and the shared checks C1 to C4; `kafkade-crypt`'s vector tests and `kafkade-store`'s tests moved onto it, with no change to either crate's interface (verified: `CHANGELOG.md` Unreleased: one Added and one Changed entry)
- [x] T032 Run every command in [quickstart.md](quickstart.md#every-check-as-ci-runs-them), and `npm run lint:markdown` and `npm run check:affected`; review that `crates/kafkade-testkit/src` contains no app names, schemas or screens (FR-002) (verified: every quickstart command passes: `cargo fmt --check`, clippy plain and with `sqlcipher-tests`, `cargo test --locked` plain and with `sqlcipher-tests`, the timing and 1 GiB tests, `cargo +1.91 check --locked`, the web build, `scripts/check-crypt-deps.sh`, the no-file grep, `cargo deny check`, `npm run lint:markdown`, `npm run check:affected`, `make.py --check` and regeneration identical; no test leaves a folder behind; review of `crates/kafkade-testkit/src`: no app names, schemas or screens (FR-002))

## Phase 10: Verification and documentation

- [x] TV01 Fill the plan's Verification table with each command, result and evidence (verified: the plan's Verification table is filled; 33 rows passed, FR-025 waits for the release)
- [x] TV02 Check that T030 and T031 cover every document and changelog line the change touches (verified: T030 and T031 cover the documents and changelog; research R3 and the interruption contract also record `--include-ignored` and `try_run_stop`)
- [x] TV03 Nothing in the release contract or issues changes from an agent; the maintainer updates #24 and the Phase 1 roadmap issue, #26, as the evidence supports (verified: nothing changed by an agent; #24 and #26 are the maintainer's)
- [x] T033 **Maintainer**: review, commit, push and open the pull request; after it merges, release it with its `security/affected.json` entry (FR-025) (verified: pull request #37's **CI Pass** succeeded, with **Rust** and **Store on Windows**; released as `v0.2.1` (#39) on 2026-12-28 with its `security/affected.json` entry)

---

## Dependencies and execution order

- **Setup**: T001 first, then T002 and T003.
- **Foundational**: T004 to T006 first and may stop the work; T007 and T008 side by side after them.
- **User Story 1** needs Phase 2. **User Story 2** changes `src/scan.rs` after User Story 1. **User Story 3** needs
  Phase 2 and the scanner (T012), since every run ends with a scan. **User Story 4** needs T007 only for the check, and
  every other story for its sweep of the crate's texts, so it ends after them. **User Story 5** needs only Phase 1, and
  can run beside User Stories 1 to 4.
- **Phase 8** needs User Stories 1 to 4. **Phases 9 and 10** come last.
- `src/scan.rs` (T012, T016, T017) and `crates/kafkade-store/src/files.rs`, `open.rs`, `runner.rs` and `create.rs` (T004,
  T025, T026) are each changed in order, never side by side. `src/lib.rs` is written once, in T001.

### Parallel opportunities

- T002 beside T003; T007 beside T008.
- T009, T010 and T011; T015 beside T016.
- User Story 5 (T022 to T024) beside User Stories 1 to 4.
- T028 beside T027; T030 beside T031.

## Parallel example: after Phase 2

```text
Task: "Write tests/scan.rs"                   (T009)
Task: "Write tests/cli.rs"                    (T010)
Task: "Write tests/large.rs"                  (T011)
Task: "Write tests/vectors.rs"                (T022)
```

## Implementation strategy

### MVP first

1. Phases 1 and 2, stopping if a verify-first check differs from the research.
2. User Stories 1 and 2: a scanner an app can trust, and the command for containers.
3. **Stop and validate** with `cargo test --locked -p kafkade-testkit`.

### Incremental delivery

1. User Story 3, then User Story 4.
2. User Story 5 at any point after Phase 1.
3. Phase 8, then polish and verification; the release is the maintainer's.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task line, for example
  `- [x] T012 … (verified: cargo test -p kafkade-testkit --test scan passed)`.
- If the implementation contradicts the plan, stop and propose a revision for the plan's "Revisions" section instead of
  changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is done, stage it and propose a commit as
  `/speckit-git-commit` describes.
