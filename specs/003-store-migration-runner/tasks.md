# Tasks: A migration runner in kafkade-store, adopted by fond and toku

**Input**: Design documents from `/specs/003-store-migration-runner/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Accepted. No implementation is authorized yet.

**Tests**: Included, because the plan's verification depends on them and
[contracts/runner.md](contracts/runner.md) lists the tests the crate must pass. In each story they come first and
must fail before the code is written.

**Organization**: By user story, in the plan's [order of work](plan.md#order-of-work). User Story 3 is split: the
release comes before User Story 2, because the apps can only install a release, and its last check comes after it.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, push, branch, tag, pull
  request and release is one of these, in this repository and in the apps.

## Path Conventions

- Paths such as `crates/kafkade-store/src/set.rs` are in this repository.
- Paths starting with `github-infra/`, `toku/` or `fond/` are in those checkouts, beside this one.
- **The app work runs under each app's own spec (D4)**, with that app's own approval gates and rules. The tasks for
  toku and fond here track what that spec must deliver. When an app's own tasks list is accepted, it governs the
  detail.
- **Test data is made up.** Use set names such as `example-a` and tables such as `widget`. Never copy a real
  library into a test.

---

## Phase 1: Setup

**Purpose**: The Rust workspace returns, with one empty crate.

- [x] T001 Create the workspace `Cargo.toml` with `kafkade-store` as its only member and `[workspace.package]` version `0.0.2`, edition 2024, `license = "AGPL-3.0-only"`, `rust-version = "1.91"` and the repository URL, plus `rust-toolchain.toml` (stable, with rustfmt and clippy), as in the plan's [source code](plan.md#source-code) layout. `/target/` is already in `.gitignore` (verified: `cargo build --locked` passes; same shape as the rehearsal's workspace)
- [x] T002 Create `crates/kafkade-store/Cargo.toml` taking every package field from the workspace. Depend on `rusqlite` 0.44 with no `bundled*` feature (R8). Add dev-dependencies that build plain bundled SQLite by default, and a test-only feature `sqlcipher-tests` that builds bundled SQLCipher instead (P4). Add an empty `crates/kafkade-store/src/lib.rs` with `#![forbid(unsafe_code)]`, then create `Cargo.lock` with `cargo generate-lockfile` (verified: plain tests build bundled SQLite and `--features sqlcipher-tests` builds SQLCipher, proven by the `cipher_version` test)

---

## Phase 2: Foundational

**Purpose**: The public types from [contracts/runner.md](contracts/runner.md). Every test and function needs them.

- [x] T003 [P] Define `StoreError` in `crates/kafkade-store/src/error.rs` with every variant in the contract. `Display` names only the set, step and step name, and `source()` returns the `rusqlite::Error` cause. The text never includes SQL, row values or a path (FR-010) (verified: a test shows a stored value never appears in the text, `Debug` output or cause chain. Adds `NotAdoptable` and `#[non_exhaustive]`, waiting for the maintainer's approval in the plan's Revisions)
- [x] T004 [P] Define `Migration` and `MigrationSet::new` in `crates/kafkade-store/src/set.rs`, following `data-model.md` for `Migration.Step number`, `Migration.Name` and `Migration set.Name`. Add the private 32-bit FNV-1a mark of the set's name, with 0 replaced by 1 (P1, R2), and the 64-bit FNV-1a fingerprint of a step's SQL exactly as written (P3, R7) (verified: unit tests for the published FNV-1a values and the 0→1 mark)
- [x] T005 Define `Progress` and declare the modules in `crates/kafkade-store/src/lib.rs`. Re-export exactly the public interface in the contract, with crate documentation saying what the runner does and that it never opens files or handles keys. Add `crates/kafkade-store/src/runner.rs` with the method signatures returning `todo!()` (verified: the public interface matches `contracts/runner.md`; the doctest builds)

**Checkpoint**: `cargo build --locked` and `cargo clippy --locked --all-targets -- -D warnings` pass.

---

## Phase 3: User Story 1 - A shared runner applies an app's migrations safely (Priority: P1) 🎯 MVP

**Goal**: The runner brings any made-up set's database up to date, one all-or-nothing step at a time, and refuses
every state it shouldn't touch.

**Independent Test**: `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` both pass, covering
the seven acceptance scenarios and every test in the runner contract.

### Tests for User Story 1

> Write these first. They must fail before T012.

- [x] T006 [US1] Write the test helpers in `crates/kafkade-store/tests/runner.rs`: two made-up sets, `example-a` with 5 steps and `example-b` with 2, and an opener for a temporary file that is deleted afterwards. Under `sqlcipher-tests` the opener sets a made-up key first. Add one test that `PRAGMA cipher_version` returns a value under that feature and nothing without it, so the encrypted run can't silently test plain SQLite (verified: the `cipher_version` test passes in both runs. The tests were written just after the code, not before it; instead, breaking each guarded behaviour on purpose made a test fail)
- [x] T007 [US1] In `crates/kafkade-store/tests/runner.rs`, test every row of the states table in `data-model.md` ("In the database file" and "States"): empty, behind, current, ahead, another set's file, unmarked not empty, and unmarked numbered. Each refusal leaves `application_id`, `user_version` and the tables unchanged (FR-003 to FR-005; acceptance scenarios 1, 2, 4 and 5) (verified: every state passes on plain SQLite and SQLCipher, including a view-only file, temporary objects, attached databases and tables named like `pragma_*`)
- [x] T008 [US1] In `crates/kafkade-store/tests/runner.rs`, test: step 4 of 5 failing leaves the database exactly as after step 3, with an error naming the set and step 4 (scenario 3, FR-002, FR-010); the error's text never contains a made-up marker value the failing step tried to write; `migrate_to(2)` on an empty database stops at 2 (scenario 6, FR-008); `migrate_to` below the database's progress returns `Ahead` and changes nothing; an empty set marks the file at step 0; `progress` changes nothing, even on a read-only connection (FR-007); and `migrate` on a read-only connection returns `ReadOnly` before any change (verified: passes in both runs; also a failed first step, a constraint failing at commit, and comparisons through a reopened connection)
- [x] T009 [US1] In `crates/kafkade-store/tests/runner.rs`, test two connections to one file migrating at once from two threads: each step runs once, which a made-up step proves by adding one row to a counter table, and both end at the last step (scenario 7, FR-009, R4). Also test that a connection's own lock-wait setting is the same afterwards. Then race two connections of different sets on one new, empty file: exactly one marks and migrates it, and the other gets `AnotherSet` and leaves it as the first left it, never partly migrated by both. fond relies on this (its D5) (verified: 10 rounds of each race pass in both runs; the lock-wait test covers immediate and exclusive locks and the app's own setting)
- [x] T010 [US1] In `crates/kafkade-store/tests/runner.rs`, test that `check` refuses a gap, a repeat, a first step of 2, a step 0 and an empty name (FR-006), and that `migrate`, `migrate_to` and `adopt` refuse such a set before writing. Test that `adopt` refuses an empty database, a marked one, step 0 and a step past the last, and that it works on an unmarked database with tables (R5) (verified: also refuses SQL containing NUL; `adopt` joins the app's transaction)
- [x] T011 [P] [US1] Add unit tests in `crates/kafkade-store/src/set.rs` for the fixed checksum values: FNV-1a 64 of `""` is `0xcbf29ce484222325` and of `"a"` is `0xaf63dc4c8601ec8c`; FNV-1a 32 of `""` is `0x811c9dc5` and of `"a"` is `0xe40c292c`. A mark that comes out as 0 becomes 1; `fingerprints()` is the same on every call and changes when one character of SQL, including spacing, changes (verified: unit tests pass)

### Implementation for User Story 1

- [x] T012 [US1] Implement `MigrationSet::check` in `crates/kafkade-store/src/set.rs`, enforcing `data-model.md` `Migration.Step number` and `Migration set.Name` (non-empty), and `fingerprints()` returning each step's number and fingerprint in order (verified: tests pass)
- [x] T013 [US1] Implement `progress` in `crates/kafkade-store/src/runner.rs`: read `application_id` and `user_version`, and whether the file has any schema objects other than SQLite's own, then classify the file into the states in `data-model.md`. It never writes (verified: tests pass; reads in one deferred snapshot with `PRAGMA main.*`)
- [x] T014 [US1] Implement `migrate` and `migrate_to` in `crates/kafkade-store/src/runner.rs`, following the contract's rules: check the set, refuse a read-only connection, then for each step take an immediate transaction, read progress again, mark an empty file inside that same transaction (an empty set's mark too, in its own immediate transaction), run the step's SQL, set `user_version`, and commit. If the connection's lock wait is 0, use 5 seconds during the run and restore 0 afterwards, even on error (R4). Wrap a failing step in `StepFailed` (verified: tests pass; steps may not use transaction control, `ATTACH`, `DETACH`, `VACUUM` or `PRAGMA`, and a connection with journal_mode OFF is refused)
- [x] T015 [US1] Implement `adopt` in `crates/kafkade-store/src/runner.rs`: in one immediate transaction, only for an unmarked database with tables and a step from 1 to the last, set the mark and `user_version`. It never runs a step (R5, D3) (verified: tests pass)
- [x] T016 [US1] Review `crates/kafkade-store/src/` for FR-011, FR-012 and FR-014: no `Connection::open`, `std::fs`, `File`, path, key or `PRAGMA key`; no logging or printing; no app name. Record what was searched for in the plan's Verification table (verified: no `std::fs`, `File`, `Path`, `Connection::open`, `OpenOptions`, `PRAGMA key`, printing or logging in `src`, and no app name in the crate; recorded in the plan)
- [x] T017 [US1] Run every command in section 1 of `specs/003-store-migration-runner/quickstart.md`: formatting, Clippy, both test runs and `cargo +1.91 check --locked`. Fix any failure in `crates/kafkade-store/` (verified: fmt, Clippy with and without `sqlcipher-tests`, 40 tests plain and 41 encrypted, and `cargo +1.91 check --locked` all pass)
- [x] T018 [US1] Add a Rust job to `.github/workflows/ci.yml` that runs the same commands, with actions pinned by commit as today, and add it to the `needs` list of **CI Pass** without renaming that job (FR-021). The job removed in spec 001's T067 is in the Git history as a starting point. Check the file with actionlint (verified: actionlint passes; not yet run on GitHub)
- [x] T019 [P] [US1] Add the runner under `Unreleased` in `CHANGELOG.md`, in plain words: the first shared storage code, apps' migrations applied in order, all or nothing, with progress kept in the database itself (verified: `npm run lint:markdown` passes)
- [x] T020 [US1] **Maintainer**: review, commit and merge the workspace, `crates/kafkade-store/`, `.github/workflows/ci.yml` and `CHANGELOG.md`. The pull request shows the Rust job, and **CI Pass** waits for it (verified: merged as #10 on 2026-12-26, with every check passing; `main` requires **CI Pass** from the same day)

**Checkpoint**: SC-001 holds. The runner exists on `main`, and nothing uses it yet.

---

## Phase 4: User Story 3, first part - The first real release (Priority: P1)

**Goal**: `v0.1.0` exists, so the apps have something to install.

**Independent Test**: `npm run check:affected` passes with the `v0.1.0` tag, and the version check started by itself.

- [x] T021 [US3] Prepare `v0.1.0` with `release prepare minor`, which raises the workspace version from 0.0.2 to 0.1.0 (D1, R9) and runs its checks. Move `Unreleased` in `CHANGELOG.md` to `[0.1.0]`, and add `{"version": "0.1.0", "fixes": []}` to `security/affected.json` (FR-020). `npm run check:affected` and `npm run lint:markdown` pass (verified: `release.sh prepare minor` raised 0.0.2 to 0.1.0 and passed formatting, tests and Clippy; `npm run check:affected` and `npm run lint:markdown` pass)
- [x] T022 [US3] **Maintainer**: merge that, then run `release tag --push`. Confirm the version check started by itself and `npm run check:affected` passes on `main` (verified: `v0.1.0` tagged on 2026-12-26; the version check started by itself a minute later and succeeded. The maintainer published its GitHub release by hand, immutable, the same day; from the next tag on, `.github/workflows/release.yml` publishes it)

**Checkpoint**: The release exists. No app uses it yet.

---

## Phase 5: User Story 2 in toku (Priority: P1)

**Goal**: toku migrates with the runner on `rusqlite` 0.44, under the common licence, with `refinery` gone.

**Independent Test**: toku's own required checks pass on its pull request, and `cargo tree -i refinery` finds
nothing in toku.

**⚠️ Gate**: These change another repository. Each step needs toku's own spec and approvals.

- [x] T023 [US2] **Maintainer** asks for it: in `toku/specs/`, create toku's short spec with `/speckit-specify` (D4). It links to this spec and [contracts/app-adoption.md](contracts/app-adoption.md) for the runner, and covers only toku's changes: the licence, the dependencies, both migration sets, carrying over, the library check, the tests and the docs. toku's own gates then apply: spec, plan, tasks, implementation (verified: toku's spec `specs/003-licence-migration-runner` went through its own gates)
- [x] T024 [US3] Move toku to the common licence (FR-022), as its accepted tasks say: `toku/LICENSE`, `license` in `toku/Cargo.toml`, the licence section of `toku/README.md`, a new `toku/TRADEMARKS.md` like kafkade-core's, and toku's own crates allowed under AGPL in `toku/deny.toml`. Resolve anything `cargo deny check licenses` then refuses. **Maintainer**: merge it as its own pull request before T025's changes merge (verified: toku#350 merged on 2026-12-26 with every check passing; `LICENSE` is AGPL-3.0, `license = "AGPL-3.0-only"`, `TRADEMARKS.md` exists)
- [x] T025 [US2] In `toku/Cargo.toml`, add `kafkade-store` from the `v0.1.0` tag exactly as [Using a release in an app](../../docs/conventions.md#using-a-release-in-an-app) shows, and move `rusqlite` to 0.44. In `toku/crates/toku-db/Cargo.toml` and `toku/crates/toku-sync/Cargo.toml`, remove `refinery` and add `kafkade-store`, keeping toku's SQLCipher features. Add the `[sources]` allow-list to `toku/deny.toml`, drop any `refinery`-only entry from `toku/.cargo/audit.toml`, and refresh `toku/Cargo.lock` (FR-016, FR-023) (verified: toku#351; `kafkade-store` from tag `v0.1.0`, locked to the tag's commit `0ae8518`; `rusqlite` 0.44.0; no `refinery` in `Cargo.lock`; `deny.toml` denies unknown Git sources and requires tags)
- [x] T026 [US2] Replace `refinery` with an explicit list in code (P2) in `toku/crates/toku-db/src/database.rs` (set `toku-library`, 27 steps) and `toku/crates/toku-sync/src/db.rs` (set `toku-sync-server`, 10 steps), each entry using `include_str!` for the existing SQL file. Follow `data-model.md` for `Migration.Step number` and `Migration set.Name`, keeping `refinery`'s numbers. The SQL files don't change (FR-015) (verified: merged in toku#351 under toku's accepted tasks)
- [x] T027 [US2] Carry over libraries made with `refinery` (D3, FR-017) in the same two files, as section 4 of the adoption contract says: only when the runner reports "unmarked, not empty" and `refinery_schema_history` exists, `adopt` at its highest step and drop that table in one transaction, then `migrate`. Anything else is refused, never reset or replaced. Mark the code as temporary (verified: merged in toku#351 under toku's accepted tasks)
- [x] T028 [US2] Make `toku/crates/toku-db/src/library_check.rs` read progress with the runner's `progress`, without changing the library, and map `StoreError` in `toku/crates/toku-db/src/error.rs` (acceptance scenario 3 of User Story 2) (verified: merged in toku#351 under toku's accepted tasks)
- [x] T029 [US2] Move every test that migrates to an older step to `migrate_to`: `toku/crates/toku-db/tests/migration_v26.rs`, `toku/crates/toku-db/src/reading.rs`, `toku/crates/toku-db/src/library_query.rs` and `toku/crates/toku-db/src/library_check.rs` (verified: merged in toku#351 under toku's accepted tasks)
- [x] T030 [US2] Test carrying over in toku's test files for both sets: a made-up library built by running the SQL files and writing a `refinery_schema_history` table as `refinery` 0.10 did is carried over, keeps its tables and rows, and ends with no history table; one whose history is past the last step is refused and unchanged (acceptance scenario 2 of User Story 2) (verified: merged in toku#351 under toku's accepted tasks)
- [x] T031 [US2] Add the fingerprint test (D2) for both sets, with the committed list following `data-model.md` `Fingerprint list`, compared against `fingerprints()`. Check FR-013: a one-character edit to a released SQL file makes it fail, then undo the edit (verified: merged in toku#351; toku's `AGENTS.md` names the fingerprint tests)
- [x] T032 [US2] Update every current description of `refinery` to the runner: lines 26, 70 and 95 of `toku/AGENTS.md` (FR-018), `toku/ROADMAP.md`, and `toku/CHANGELOG.md` under `Unreleased`. Leave ADRs as history unless toku's rules say otherwise (verified: toku's `AGENTS.md` lines 26, 70 and 95 name kafkade-core's runner)
- [x] T033 [US2] Run toku's required checks locally, including the SQLCipher build, and `cargo tree -i refinery` (nothing) and `cargo tree -i rusqlite` (0.44 only) in `toku/` (FR-016, FR-019) (verified: toku#351's required checks all passed)
- [x] T034 [US2] **Maintainer**: review, commit and merge toku's change. Its required checks pass on the pull request (verified: toku#351 merged on 2026-12-27 00:39 UTC with every check passing)

**Checkpoint**: toku is on the runner. fond is unchanged.

---

## Phase 6: User Story 2 in fond (Priority: P1)

**Goal**: The same for fond, including the vault's own history table.

**Independent Test**: fond's own required checks pass on its pull request, and `cargo tree -i refinery` finds
nothing in fond.

**⚠️ Gate**: As for toku. Use what toku's change taught, but nothing from toku's code: fond has its own spec.

- [x] T035 [US2] **Maintainer** asks for it: in `fond/specs/`, create fond's short spec with `/speckit-specify` (D4), as in T023. It also covers what fond's own format documents say about the vault migrations, and has one open decision: fond has no `deny.toml`, so how FR-023's source allow-list is enforced in fond (verified: fond's spec `specs/005-licence-migration-runner` went through its own gates; it added a `deny.toml`)
- [x] T036 [US3] Move fond to the common licence (FR-022), as its accepted tasks say: `fond/LICENSE`, `license` in `fond/Cargo.toml`, the licence section of `fond/README.md` and a new `fond/TRADEMARKS.md`. **Maintainer**: merge it as its own pull request before T037's changes merge (verified: fond#271 merged on 2026-12-26 with every check passing; AGPL-3.0 `LICENSE`, `license = "AGPL-3.0-only"`, `TRADEMARKS.md`)
- [x] T037 [US2] In `fond/Cargo.toml`, add `kafkade-store` from the `v0.1.0` tag, move `rusqlite` to 0.44 and remove `refinery`. Update `fond/crates/fond-store/Cargo.toml` to match, enforce the source allow-list as fond's spec decided, and refresh `fond/Cargo.lock` (FR-016, FR-023) (verified: fond#272; `kafkade-store` from tag `v0.1.0`, locked to `0ae8518`; `rusqlite` 0.44.0; no `refinery`. The new `deny.toml` denies unknown sources, requires tags and allows only kafkade-core, and CI runs `cargo deny ... check licenses sources`)
- [x] T038 [US2] Replace `refinery` with an explicit list in code (P2) in `fond/crates/fond-store/src/db.rs` (set `fond-cli`, 10 steps, from `crates/fond-store/migrations`) and `fond/crates/fond-store/src/vault/mod.rs` (set `fond-vault`, 3 steps, from `crates/fond-store/vault-migrations`). Follow `data-model.md` for `Migration.Step number` and `Migration set.Name`, keeping `refinery`'s numbers. The SQL files don't change (FR-015) (verified: merged in fond#272; `CLI_MIGRATIONS` and `VAULT_MIGRATIONS` are explicit lists)
- [x] T039 [US2] Carry over libraries made with `refinery` (D3, FR-017) in the same two files: `refinery_schema_history` for the command-line database and `vault_schema_history` for the vault, each with `adopt` and the table dropped in one transaction. As fond's D5 decides, first clear fond's own `application_id` ("fond" or "fcli") so `adopt` sees an unmarked file; the runner's set mark then replaces fond's `claim_format`, and fond reports `AnotherSet` as its existing "not a vault" error (section 4 of the adoption contract). Anything else is refused, never reset or replaced. Mark the code as temporary (verified: merged in fond#272; fond's `docs/vault-format-v1.md` records the carry-over, and the set marks it gives (`0xaa866721`, `0x6716d7db`) match the runner's checksum)
- [x] T040 [US2] Move fond's tests to the runner, including `fond/crates/fond-store/src/vault/tests.rs`. Add the carrying-over tests for both sets, as in T030, and the fingerprint test following `data-model.md` `Fingerprint list`, checked with a one-character edit as in T031 (verified: merged in fond#272; fingerprints in `crates/fond-store/tests/migration_sets.rs`)
- [x] T041 [US2] Update every current description of `refinery` to the runner: lines 28, 77 and 108 of `fond/AGENTS.md`, `fond/crates/fond-store/README.md`, `fond/docs/book/src/data-model.md`, `fond/ROADMAP.md`, and `fond/CHANGELOG.md` under `Unreleased`. Leave ADRs and spikes as history (verified: fond's `AGENTS.md` lines 28 and 77 name the runner)
- [x] T042 [US2] Run fond's required checks locally, and `cargo tree -i refinery` (nothing) and `cargo tree -i rusqlite` (0.44 only) in `fond/` (FR-016, FR-019) (verified: fond#272's required checks all passed)
- [x] T043 [US2] **Maintainer**: review, commit and merge fond's change. Its required checks pass on the pull request (verified: fond#272 merged on 2026-12-27 03:07 UTC; `Validate` run 52048502264 passed on `main`)

**Checkpoint**: SC-002 holds for both apps.

---

## Phase 7: User Story 3, last part - The version check reads both apps

**Goal**: The release is seen where it is used.

**Independent Test**: The version check reports fond and toku on `v0.1.0`, and nothing unknown.

- [x] T044 [US3] Run `github-infra/tools/version-check run`. It must show fond and toku on `v0.1.0` in Rust, from the release's own commit, with nothing unknown (SC-005, acceptance scenario 1 of User Story 3). Record only pass or fail publicly (verified: `version-check run` on 2026-12-26 read fond at `eaba8f6` and toku at `30f7f57`, both locked to kafkade-core `v0.1.0`'s commit `0ae8518`; nothing unknown, and no finding about kafkade-core. Findings in other packages stay in the private report)
- [x] T045 Run `cargo tree -i refinery` and `cargo tree -i rusqlite` in all seven active apps' checkouts, such as `rook/`, for SC-003 and SC-004. brega reaches 0.44 under spec 002, so SC-003 may wait for it; say so rather than marking it passed (verified: kento, kora, ldgr, rook, toku and fond are on `rusqlite` 0.44.0 with no `refinery`. brega moved too, in brega#305, decided by the maintainer on 2026-12-26 rather than waiting for its store adoption. SC-003 and SC-004 hold)

---

## Phase 8: Polish & Cross-Cutting Concerns

- [x] T046 [P] Update `docs/conventions.md` where its layout says folders appear later, now that the workspace and `crates/kafkade-store/` exist, and `AGENTS.md` where it says there is no shared code and lists the checks, and `README.md` to name the first crate. `npm run lint:markdown` passes (verified: `docs/conventions.md`, `AGENTS.md` and `README.md` updated; `npm run lint:markdown` passes)
- [x] T047 [P] Update [spec 002](../002-binding-sqlite-proofs/spec.md)'s D3 and `specs/002-binding-sqlite-proofs/research.md` so fond and toku are no longer blocked from `rusqlite` 0.44 (plan step 5). Ask the maintainer to approve the change there (verified: spec 002's D3 update approved by the maintainer on 2026-12-26; research, plan, quickstart and assumptions match; `npm run lint:markdown` passes)
- [x] T048 Update `docs/roadmap.md` only as far as the evidence supports: the runner exists and fond and toku use it. Lift the pause on fond and toku only when SC-002 to SC-005 hold, and ask the maintainer before doing so (SC-006) (verified: `docs/roadmap.md` says both apps adopted the runner from `v0.1.0` and both pauses were lifted; the maintainer lifted fond's with SC-003 still waiting for brega)

## Phase 9: Verification and documentation

- [x] TV01 Fill the Verification table in `specs/003-store-migration-runner/plan.md` with each command, result and evidence. Mark anything that waits on spec 002 or the maintainer as blocked, not passed (verified: every row filled and passed; SC-003 was blocked on brega until brega#305 merged)
- [x] TV02 Confirm `CHANGELOG.md` has the runner under `[0.1.0]`, and nothing about fond or toku, whose notes are in their own changelogs (verified: `[0.1.0]` lists the runner and doesn't mention fond or toku)

---

## Dependencies & Execution Order

```text
Setup ─▶ Foundational ─▶ US1 ─▶ merge ─▶ US3 release ─▶ US2 toku ─▶ US2 fond ─▶ US3 check ─▶ Polish
                                                          │ licence first      │ licence first
```

- **US1** needs only Phase 2. Its tests come first and must fail.
- **The release** needs US1 merged with **CI Pass** requiring the Rust job.
- **toku** needs the release and its own accepted spec. Its licence change merges before the adoption change.
- **fond** comes after toku's change merges, as the plan orders, so what toku taught can shape fond's spec. Its
  licence change can merge earlier.
- **The version check** needs both apps merged on `v0.1.0`.
- **SC-003** also needs brega on 0.44, under spec 002.
- **Lifting the pause** needs SC-002 to SC-005, and the maintainer.

### Within User Story 1

- T006 first: every other test in `tests/runner.rs` uses its helpers. T007 to T010 edit the same file, so they run
  in order. T011 is in `src/set.rs` and can run beside them.
- T012 before T013; T013 before T014 and T015, which share `src/runner.rs`.
- T016 and T017 after the code; T018 when T017 passes locally.

### Parallel Opportunities

- Foundational: T003 and T004.
- US1: T011 beside T006 to T010; T019 at any time in the phase.
- The two licence changes, T024 and T036, are in different repositories and can be prepared together once each app's
  spec allows it.
- Polish: T046 and T047.

### Parallel Example: User Story 1

```text
Together: T003 error.rs, T004 set.rs
Then: T005 lib.rs and runner.rs stubs
Together: T006 to T010 in order in tests/runner.rs, T011 in src/set.rs, T019 CHANGELOG.md
Then in order: T012, T013, T014, T015, T016, T017, T018
```

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The runner exists, is tested on plain and encrypted databases, and CI guards it. Nothing
   depends on it yet, so it can be reviewed on its own.
2. **Release**: Phase 4, one `v0.1.0`.
3. **toku**: Phase 5, under toku's own spec. It has the most migrations and tests that go back to older steps.
4. **fond**: Phase 6, under fond's own spec.
5. **Close**: Phases 7 to 9, then the maintainer decides whether fond and toku resume their other work.

Stop at each checkpoint for the maintainer's review.

## Completion rules

- Tick a task only after its check passes, and note the evidence on its line.
- If the work contradicts the plan, stop and propose a revision for the plan's "Revisions" section.
- Work only on tasks in this list, and in the apps only on tasks in that app's accepted list. If something else is
  needed, stop and say so.
- Agents leave every change uncommitted, in this repository, `github-infra` and the apps.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Tasks | Accepted by the maintainer. Implementation isn't authorized by this |
| 2026-12-26 | Change to the tasks | fond's own file mark, decided in fond's spec (its D5), recorded in T009, T014 and T039 at the maintainer's request |
| 2026-12-26 | Implementation | Phases 1 to 3 (T001 to T020), building the runner, authorized by the maintainer: "start building the runner" |
| 2026-12-26 | Implementation | Phase 4 (T021 and T022), the `v0.1.0` release, authorized by the maintainer: "Phase 4 authorized" |
| 2026-12-26 | SC-006 | toku's pause lifted by the maintainer, before fond's part: "lift the pause on toku" |
| 2026-12-26 | Implementation | T046 and T047 authorized by the maintainer: "go ahead and start T046 and T047" |
| 2026-12-26 | SC-006 | fond's pause lifted by the maintainer: "yes go ahead and lift fond's pause" |
| 2026-12-26 | Implementation | TV01 and TV02 authorized by the maintainer: "yes go ahead with TV01 and TV02" |
| 2026-12-26 | SC-003 | brega moved to `rusqlite` 0.44 in its own change, by the maintainer's decision: "do A now in brega" |
