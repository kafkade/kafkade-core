# Tasks: Let an app write its first rows before a new library appears

**Input**: Design documents from `/specs/014-store-create-first-rows/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implemented on 2027-01-02 (#76), and released as `v0.4.2` on 2027-01-02 (#80). The spec is accepted with
D1 to D3 and its amendments, and the plan with the format wording in
[contracts/format.md](contracts/format.md) and Revision 1. Implementation authorized on 2027-01-01, when the maintainer
ran `/speckit-implement`.

**Tests**: Included. The spec requires them: each new row (L46 to L50) is a test with its exact result (FR-010), the
interruption test stops creating at every point (FR-009), and SC-001 to SC-004 are test results. In each story the
tests are written first, and fail for the right reason before the code is written.

**Organization**: By user story, after a foundation they share: the vault format's new text, the new types, and
`create_with` sharing `create`'s body. User Stories 1 (the rows appear with the library) and 2 (a failing step leaves
nothing) are P1 and the MVP; User Story 3 (protected values) is P2.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, pull request, tag and release is
  one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-store/`, `docs/`, `specs/014-store-create-first-rows/`.
- **The format is the contract.** Tasks cite the [vault format](../../docs/vault-format.md), the
  [contracts](contracts/) and [data-model.md](data-model.md) instead of repeating them.
- **Test data is made up**: `common::app()`, `common::key(n)`, a made-up migration set with a table such as
  `device (id INTEGER PRIMARY KEY, name TEXT NOT NULL)`, and made-up first rows such as `(1, 'made-up device')`.
- **SQLCipher-only tests**: `tests/create.rs` already starts with `#![cfg(feature = "sqlcipher-tests")]`; unit tests go in
  `src/create.rs`'s `#[cfg(all(test, feature = "sqlcipher-tests"))]` module.

## Phase 1: Setup

**Purpose**: The format says what is promised before any code does.

- [x] T001 In `docs/vault-format.md` "Local library": add the first-rows paragraph to "Creating" after "A library at the path has always reached that step.", and rows L46 to L50 after L45, worded exactly as in [contracts/format.md](contracts/format.md) (spec FR-010; accepted by the maintainer with the plan on 2027-01-01). Run `npm run lint:markdown` (verified: the first-rows text and rows L46 to L50 are in `docs/vault-format.md`, worded as in contracts/format.md. The text is its own paragraph at the end of "Creating", not after "A library at the path has always reached that step.": there it would have come between that sentence and "If creating stops before then", which refers to it. `npm run lint:markdown` passed)

**Checkpoint**: the format promises first rows with the library, and has rows L46 to L50.

---

## Phase 2: Foundational

**Purpose**: The new types, and one creating body that `create` and `create_with` share, with the step optional.
Nothing in the stories can start before T004.

- [x] T002 In `crates/kafkade-store/src/outcome.rs`: add `CreateWithError<E>` (`data-model.md` CreateWithError.Store, CreateWithError.FirstRows), `FirstRowsChange` (`data-model.md` FirstRowsChange) and the variant `CreateError::FirstRowsRefused(FirstRowsChange)` (`data-model.md` CreateError.FirstRowsRefused), with `Display` and `Debug` that hold no path, key or SQL, `CreateWithError`'s bounded on `E` as [contracts/store.md](contracts/store.md) says, and `CreateError::published` false for the new variant; export them from `crates/kafkade-store/src/lib.rs` (verified: `CreateWithError<E>` with `published`, `Display` and `Error` bounded on `E`, and `From<CreateError>`; `FirstRowsChange` without a journal-format value (Revision 1); `CreateError::FirstRowsRefused`, not published, with no source; exported)
- [x] T003 In `crates/kafkade-store/src/create.rs`: move `create`'s body into a private function that takes an optional first-rows step, and make `create` call it with none, so `create` behaves exactly as before and passes no new stop point (research R2, FR-007). Both builds pass, and `create.rs`'s kill test still lists its 14 points (verified: `create` calls the private `build` with no step and `Infallible`; `create.rs`'s kill test still lists its 14 points and passes; `tests/create.rs` 9 passed; an exhaustive match in `create.rs`'s SQLCipher unit tests gained the new variant)
- [x] T004 In `crates/kafkade-store/src/create.rs`: declare `create_with` as [contracts/store.md](contracts/store.md) gives it, with the step as `data-model.md` First-rows step.step defines it, calling the shared body with the step and returning `todo!()` where the step would run; export it from `crates/kafkade-store/src/lib.rs`. Both builds compile, and clippy is clean in both (verified: `create_with` declared and exported; `build` runs `todo!()` where the step goes; clippy clean in both builds; `cargo test --locked` 205 passed, with `--features sqlcipher-tests` 309 passed; `cargo +1.91 check` passed)
- [x] T005 **Maintainer**: commit T001 to T004, push, and run CI on the branch, with a draft pull request to `main` or `gh workflow run CI --ref 014-store-create-first-rows` (verified: committed as 06ad5cb; draft pull request #76; CI run 53266561274 passed)

**Checkpoint**: the new types and the call exist; `create` is unchanged.

---

## Phase 3: User Story 1 - A new library appears only with the app's first rows in it (Priority: P1) 🎯 MVP

**Goal**: `create_with` runs the step in its own transaction after the migrations, commits it before the library is
closed and published, and stops at two new points (research R1).

**Independent Test**: L46's finished case, and the kill test: after every stop, the path holds only leftovers or the
library with every first row.

### Tests for User Story 1

- [x] T006 [P] [US1] In `crates/kafkade-store/tests/create.rs`: `the_first_rows_are_in_the_new_library` (the library opens with the step's rows, at the creation step, with a matching key check) and `a_step_sees_the_creation_step_schema` (the step reads the migrated tables). They fail on `todo!()` (verified: both tests pass in the SQLCipher build)
- [x] T007 [P] [US1] In `crates/kafkade-store/src/create.rs`'s SQLCipher unit test module: `a_killed_create_with_leaves_leftovers_or_every_first_row`, an `Interruption` with `this_test!()` and `.secret(&KEY)`, whose operation calls `create_with` with a step writing made-up rows, and whose check asserts, after each point and at the end, the row for that point in [data-model.md](data-model.md#creating-with-first-rows-states-after-a-stop): none of the library's files, or a library that opens with every first row. `expect_points` lists creating's points, the runner's, and "first rows written" and "first rows committed", in order. It fails until T008 (verified: passes: 16 points, each a real kill)

### Implementation for User Story 1

- [x] T008 [US1] In `crates/kafkade-store/src/create.rs`'s shared body: after `migrate_to` and before `finish`, when there is a step, open an `IMMEDIATE` transaction, run the step once with it, stop at "first rows written", commit, and stop at "first rows committed" (research R1; `data-model.md` CreateWithError.Store for every existing failure). T006 and T007 pass in both builds, and `create`'s tests are unchanged (verified: `write_first_rows` in `build`; T006 and T007 pass)

**Checkpoint**: a library made with first rows always has them; L46 passes.

---

## Phase 4: User Story 2 - An app step that fails leaves nothing (Priority: P1)

**Goal**: a failing step returns the app's failure untouched, and the temporary database is removed (research R2).

**Independent Test**: row L47.

### Tests for User Story 2

- [x] T009 [P] [US2] In `crates/kafkade-store/tests/create.rs`: `l47_a_failing_step_returns_its_failure_and_nothing_appears` (a step that writes a row, then returns a made-up error type; the app gets `CreateWithError::FirstRows` with that value, and the folder holds no library files and no leftovers; `data-model.md` CreateWithError.FirstRows), and `a_second_create_with_after_a_failed_step_has_only_its_rows` (verified: both tests pass)
- [x] T010 [P] [US2] In `crates/kafkade-store/src/create.rs`'s SQLCipher unit test module: `an_injected_failure_at_each_first_rows_point_leaves_nothing`: a failure injected at "first rows written" and "first rows committed" returns `CreateWithError::Store(CreateError::NotCreated(_))`, and the path holds no library files (verified: passes at both points)

### Implementation for User Story 2

- [x] T011 [US2] In `crates/kafkade-store/src/create.rs`: when the step returns `Err(e)`, drop the transaction (rolling back), close the connection, remove the temporary database, and return `CreateWithError::FirstRows(e)`; a failure at either new stop point removes it too and returns `NotCreated` (`data-model.md` CreateWithError.FirstRows). T009 and T010 pass in both builds (verified: already true of T008's code: the dropped transaction rolls back and `build` removes the temporary database; T009 and T010 pass)

**Checkpoint**: no failing step leaves anything at the path.

---

## Phase 5: User Story 3 - The app step can't undo what the store promises (Priority: P2)

**Goal**: after the step, the store checks the transaction, the marks and temporary storage, then
reopens the temporary database with the key, and refuses on any change (research R3).

**Independent Test**: rows L48 to L50.

### Tests for User Story 3

- [x] T012 [P] [US3] In `crates/kafkade-store/tests/create.rs`: `l48_a_step_that_changes_what_the_store_protects_is_refused`, one case each for a step that runs `COMMIT` (`FirstRowsChange::Transaction`), sets `PRAGMA user_version` or `PRAGMA application_id` (`Marks`), and sets `PRAGMA temp_store = FILE` (`TemporaryStorage`); each is `CreateWithError::Store(CreateError::FirstRowsRefused(_))` with that change, and the folder holds no library files; and `l50_a_step_cant_change_the_journal_format`: a step that runs `PRAGMA journal_mode = WAL` still gets a library in rollback format with its rows (spec FR-012) (`data-model.md` FirstRowsChange, CreateError.FirstRowsRefused) (verified: both tests pass; the journal mode stays `delete`)
- [x] T013 [P] [US3] In `crates/kafkade-store/tests/create.rs`: `l49_a_step_that_changes_the_key_is_refused`: a step that runs SQLCipher's `PRAGMA rekey` with another made-up key, which succeeds inside the transaction (research R3); the result is `FirstRowsRefused(FirstRowsChange::Key)` and the folder holds no library files (verified: passes)
- [x] T014 [P] [US3] In `crates/kafkade-store/tests/secrecy.rs`: every `FirstRowsChange` in `CreateError::FirstRowsRefused`, and `CreateWithError::Store` of it, shows no path, no byte of the made-up key and no SQL (spec FR-008) (verified: `no_first_rows_refusal_shows_sql_a_path_or_the_key` passes)

### Implementation for User Story 3

- [x] T015 [US3] In `crates/kafkade-store/src/create.rs`: before the step, read the header with `runner::read_header` and `PRAGMA temp_store`; after it, refuse with `FirstRowsRefused(Transaction)` if the connection is in autocommit, and with `Marks` or `TemporaryStorage` if a value changed; after the commit and `finish`, reopen the temporary database with the key, as `make` keys it but without creating, and read its header, refusing with `Key` if it doesn't open or differs (`data-model.md` FirstRowsChange). Every refusal removes the temporary database. T012 to T014 pass in both builds (verified: `write_first_rows` and `opens_with_the_key`; T012 to T014 pass)

**Checkpoint**: nothing the store promises at the path can be changed by the step; L48 to L50 pass.

---

## Phase 6: Polish and checks

- [x] T016 [P] Documentation in `crates/kafkade-store/src/lib.rs` (crate docs "Creating": first rows, with the example in [contracts/store.md](contracts/store.md#calling-it)) and on `create_with` in `crates/kafkade-store/src/create.rs`. `RUSTDOCFLAGS="-D warnings" cargo doc -p kafkade-store --no-deps` passes, and the doc tests pass (verified: `cargo doc` with `-D warnings` and the doc tests pass)
- [x] T017 [P] In `docs/conventions.md` "Using a release in an app": how an app creates a library with its first rows, and that an app no longer needs a marker of its own for its rows (spec FR-011). Run `npm run lint:markdown` (verified: `npm run lint:markdown` passes)
- [x] T018 [P] In `CHANGELOG.md` under `Unreleased`: **Added** `create_with`, `CreateWithError`, `FirstRowsChange` and `CreateError::FirstRowsRefused`: an app's first rows written before a new library appears ([spec 014](specs/014-store-create-first-rows/spec.md)); **Changed** "Vault format, version 0: first rows in creating, and rows L46 to L50. No byte changes." (verified: done)
- [x] T019 Run every check in [quickstart.md](quickstart.md) and the repository's: `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `--features sqlcipher-tests`; `cargo test --locked` plain and with `--features sqlcipher-tests`; `cargo +1.91 check --locked`; `cargo deny check`; `scripts/check-store-features.sh`; `scripts/check-crypt-deps.sh`; `vectors/crypt/make.py --check vectors/crypt/v0.json`; `npm run lint:markdown`; `npm run check:affected`. Fix what fails (verified: all pass, 206 plain and 320 SQLCipher tests; the vectors check needs Python's `argon2`, not installed locally, and CI runs it; no vector file changed)
- [x] T020 Fill the plan's Verification table with each command, result and evidence. SC-005 stays "Pending: in the apps' repositories" (verified: every row filled; SC-004 and Checks await CI)
- [x] T021 **Maintainer**: commit, mark the pull request ready, and confirm CI passes in every job, including **Store on Windows** and **CI Pass**. The release (its number, notes and `security/affected.json` entry) is a separate pull request, as [conventions](../../docs/conventions.md#releases) describe (verified: #76 merged on 2027-01-02 as e5553dc with every check successful (run 53268297150); on `main`, run 53269154446 passed in every job, including Store on Windows, Swift and CI Pass; released as `v0.4.2` (#80), GitHub release published and immutable, with a `security/affected.json` entry listing no fixes)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first; no code before it.
- **Foundational (Phase 2)**: T002 → T003 → T004 → T005. Blocks every story.
- **User Story 1 (Phase 3)**: after T004.
- **User Story 2 (Phase 4)**: after T008, since its tests need a step that runs.
- **User Story 3 (Phase 5)**: after T008.
- **Polish (Phase 6)**: after every story.

### Within each story

- The tests are written first and fail for the right reason before the code is written.
- Types before the code that returns them; code before its documentation.
- A phase ends at its checkpoint, with both builds passing.

### Parallel Opportunities

- T006 and T007 touch different files.
- After T008: T009 and T012 to T014 are tests in different files or functions; T010 shares `src/create.rs`'s test
  module with T007, and T011 and T015 both change `src/create.rs`, so those run one at a time.
- T016, T017 and T018 touch different files.

## Parallel Example: after User Story 1

```text
Agent A: T010 → T011 → T015
Agent B: T009 → T012 → T013 → T014   (tests in tests/create.rs and tests/secrecy.rs)
```

## Implementation Strategy

### MVP first

1. Phase 1 and Phase 2.
2. User Story 1: the first rows appear with the library, or nothing does.
3. Stop and validate with L46 and the kill test.

### Incremental delivery

1. Foundation, then User Story 1.
2. User Story 2 makes a failing step safe; User Story 3 guards what the store promises.
3. Polish, then the release, numbered by the maintainer.

## Notes

- `create` and `create_with` share one body; `create` passes no step and none of the new points.
- The step gets `&Transaction`, so it can't call `commit` or `rollback`; SQL that ends the transaction is caught after
  it (research R2, R3). SQLite keeps the journal mode inside the transaction, so it isn't checked (Revision 1).
- Commit only through the maintainer, after each phase.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
