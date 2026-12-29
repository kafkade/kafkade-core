# Tasks: Keep SQLite's temporary storage in memory in kafkade-store

**Input**: Design documents from `/specs/009-store-temp-memory/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implemented on 2026-12-28 (implementation started when the maintainer ran `/speckit-implement`), and
released as `v0.2.2` on 2026-12-29. The plan is accepted with P1 decided as A.

**Tests**: Included. The spec requires them: each new refusal row is a test in both builds (FR-008), and SC-001 to
SC-003 are test results. In each story, the tests are written first and must fail before the code is written.

**Organization**: By user story, in the order the code needs them. User Story 2 (refusing code that can't keep
temporary storage in memory) comes first, because it extends the engine check that runs before anything else. User
Story 1 (setting memory on every connection) follows, then User Story 3 (refusing a setting that didn't hold), then
User Story 4 (rows and documentation).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, push, pull request, tag and
  release is one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-store/`, `crates/kafkade-testkit/`, `docs/`,
  `specs/009-store-temp-memory/`.
- **The format is the contract.** Tasks cite the [vault format](../../docs/vault-format.md), the
  [contracts](contracts/) and [data-model.md](data-model.md) instead of repeating them.
- **Test data is made up**, as in spec 005: `test-app`, fixed made-up keys, libraries in temporary folders.
- **SQLCipher-only tests** live in files that start with `#![cfg(feature = "sqlcipher-tests")]`, such as
  `tests/refusals.rs`. Decision-function tests in `src/engine.rs` run in both builds.

---

## Phase 1: Setup

**Purpose**: The format says what must be refused before any code does.

- [x] T001 Add rows L19 and L20 after L18 in the "Local library" section of "Records that must be refused", and the sentence after the key check table in "Local library", in `docs/vault-format.md`, worded exactly as in [contracts/refusal-rows.md](contracts/refusal-rows.md) (spec FR-008). Run `npm run lint:markdown` (verified: rows L19 and L20 added after L18, and the sentence after the key check table's paragraph, matching contracts/refusal-rows.md; `npm run lint:markdown` passed)
- [x] T002 **Maintainer**: read T001's wording in `docs/vault-format.md`. Agents stop here until the maintainer accepts it or asks for changes (verified: accepted by the maintainer on 2026-12-28, "accept the wording")

**Checkpoint**: the format has L19 and L20, accepted by the maintainer.

---

## Phase 2: Foundational

**Purpose**: The result every story returns.

- [x] T003 In `crates/kafkade-store/src/outcome.rs`: add `UnsafeEngine::TemporaryFiles` with the doc comment in [contracts/store.md](contracts/store.md), and its `Display` text from [data-model.md](data-model.md#the-new-unsafe-database-code-kind) "The new unsafe-database-code kind". Run `cargo clippy --locked --all-targets -- -D warnings` (verified: `cargo clippy --locked -p kafkade-store --all-targets -- -D warnings` passed)

**Checkpoint**: both builds still pass `cargo test --locked -p kafkade-store`, with no behaviour changed.

---

## Phase 3: User Story 2 - Database code that can't keep temporary storage in memory is refused (Priority: P1) 🎯 MVP

**Goal**: `create` and `open` refuse built-in setting 0, a missing, repeated or unknown one, before any file is
touched (row L19).

**Independent Test**: `cargo test --locked -p kafkade-store --lib engine` passes the L19 test in both builds; the
plain build's L1 tests and the SQLCipher build's L3 test are unchanged.

### Tests for User Story 2

- [x] T004 [US2] In `crates/kafkade-store/src/engine.rs` tests: add `l19_code_that_cant_keep_temporary_storage_in_memory_is_refused`, giving the built-in decision function lists of compile options: refused for none, no `TEMP_STORE=` entry, `TEMP_STORE=0`, two `TEMP_STORE=` entries, `TEMP_STORE=4`, `TEMP_STORE=`, `TEMP_STORE=x` and `TEMP_STORE=22`; and a passing test for `TEMP_STORE=1`, `=2` and `=3` among other options ([data-model.md](data-model.md#what-decides) "What decides", research R3). Confirm it fails to compile or fails before T005 (verified: failed to compile before T005, `cannot find function built_in_allows_memory`)

### Implementation for User Story 2

- [x] T005 [US2] In `crates/kafkade-store/src/engine.rs`: add the built-in decision function that T004 tests, taking the compile option texts and answering yes only as [data-model.md](data-model.md#what-decides) "What decides" says (verified: `built_in_allows_memory` in `engine.rs`; T004's tests passed)
- [x] T006 [US2] In `engine::check` in `crates/kafkade-store/src/engine.rs`: after `check_provider`, read every row of `PRAGMA compile_options` on the in-memory connection and return `OpenError::UnsafeEngine(UnsafeEngine::TemporaryFiles)` unless T005's function answers yes. A failed read is `OpenError::Database` as elsewhere in that function. Update the module and function doc comments to name L19. Run `cargo test --locked -p kafkade-store` and `cargo test --locked -p kafkade-store --features sqlcipher-tests` (verified: `cargo test --locked -p kafkade-store` and with `--features sqlcipher-tests` passed, L1 to L18 unchanged)

**Checkpoint**: L19 refused in both builds; L1 to L18 results unchanged.

---

## Phase 4: User Story 1 - A library's connection keeps temporary storage in memory (Priority: P1)

**Goal**: every connection `kafkade-store` opens, and the one it returns, has `temp_store` 2 (research R1, R5).

**Independent Test**: `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals temporary_storage`
passes.

### Tests for User Story 1

- [x] T007 [US1] In `crates/kafkade-store/tests/refusals.rs`: add `temporary_storage_stays_in_memory_on_every_library`, checking that `PRAGMA temp_store` is 2 and `PRAGMA compile_options` holds `TEMP_STORE=2` on a library from `create`, from `open`, from `open` that repaired a journal (using the existing `journals_to_repair` cases), and on the connection from `Library::into_connection` (spec User Story 1, SC-001). Confirm it fails before T008 and T009 (verified: failed before T008 and T009, `temp_store` was 0)

### Implementation for User Story 1

- [x] T008 [US1] In `crates/kafkade-store/src/engine.rs`: add `pub(crate) fn keep_temporary_storage_in_memory(conn: &Connection) -> Result<(), OpenError>` that runs `PRAGMA temp_store = MEMORY`, mapping a failure to `OpenError::Database`, with a doc comment citing research R1 and R2 (verified: `keep_temporary_storage_in_memory` in `engine.rs`)
- [x] T009 [US1] Call T008's function: in `engine::check` on the in-memory connection after T006's check; first in `prove` in `crates/kafkade-store/src/open.rs`, before `busy_timeout` and the key, mapping its error to `Probe::Failed` so it is never read as "doesn't open"; and in `make` in `crates/kafkade-store/src/create.rs`, before the key (research R5). `create` keeps its existing cleanup when `make` fails. Run both builds' tests (verified: called in `engine::check`, `open::prove` (as `Probe::Failed`) and `create::make`; both builds passed, including `temporary_storage_stays_in_memory_on_every_library`, `shared_checks` and the interruption tests)

**Checkpoint**: SC-001 passes; the shared checks in `tests/shared_checks.rs` and the interruption tests still pass.

---

## Phase 5: User Story 3 - A setting that didn't hold is refused (Priority: P2)

**Goal**: after setting memory, read it back and refuse anything other than 2 (row L20).

**Independent Test**: `cargo test --locked -p kafkade-store --lib engine` passes the L20 test in both builds.

### Tests for User Story 3

- [x] T010 [US3] In `crates/kafkade-store/src/engine.rs` tests: add `l20_a_setting_that_didnt_hold_is_refused`, giving the read-back decision function no row, 0 and 1 (refused) and 2 (passes) ([data-model.md](data-model.md#what-decides) "What decides", research R2 and R4). Confirm it fails before T011 (verified: failed to compile before T011, `cannot find function setting_held`)

### Implementation for User Story 3

- [x] T011 [US3] In `crates/kafkade-store/src/engine.rs`: add the read-back decision function, and make `keep_temporary_storage_in_memory` read `PRAGMA temp_store` with `.optional()` after setting it and return `OpenError::UnsafeEngine(UnsafeEngine::TemporaryFiles)` unless the function answers yes. Doc comments name L20. Run both builds' tests (verified: `setting_held` and the read-back in `keep_temporary_storage_in_memory`; both builds passed)
- [x] T012 [US3] Review the refusal paths for L20 against [data-model.md](data-model.md#the-new-unsafe-database-code-kind): in `open`, every caller of `prove` returns before a connection is handed over; in `create`, a refusal from `make` removes the temporary database. Note the result on this task line (plan FR-007, SC-003) (verified: reviewed; `prove`'s errors in `read_only_check`, `open_writable` and `repair_key_check` return before any connection is handed over, and `create` calls `remove_temporary` when `make` fails)

**Checkpoint**: L19 and L20 both refused, each with its exact result.

---

## Phase 6: User Story 4 - The refusal rows and the documentation prove the rules (Priority: P2)

**Goal**: apps can read what the connection guarantees, and the design and testkit say it.

**Independent Test**: `cargo doc --locked -p kafkade-store --no-deps` builds, and its pages for `create`, `open`,
`Library` and `Library::into_connection` say what [contracts/store.md](contracts/store.md) "The returned connection"
lists (SC-005).

- [x] T013 [P] [US4] In `crates/kafkade-store/src/lib.rs` "Opening", and on `create` in `src/create.rs`, `open` in `src/open.rs`, and `Library` and `into_connection` in `src/outcome.rs`: document what [contracts/store.md](contracts/store.md) "The returned connection" lists, in the crate's plain style (verified: `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps` passed)
- [x] T014 [P] [US4] In `docs/design.md` "Safe opening": add one line saying every connection keeps SQLite's temporary storage in memory, and that code which can't is refused, linking to [spec 009](spec.md) (FR-010) (verified: `npm run lint:markdown` passed)
- [x] T015 [P] [US4] In `crates/kafkade-testkit/README.md` "What the checks can't show": say that `kafkade-store` keeps temporary storage in memory from this release, and that a connection an app opens itself must too (spec 009) (verified: `npm run lint:markdown` passed)
- [x] T016 [P] [US4] In `crates/kafkade-store/tests/refusals.rs` module comment: add that L19 and L20 are tested by `engine.rs`'s unit tests, as L2 is (research R6) (verified: module comment updated)

**Checkpoint**: documentation matches the code.

---

## Phase 7: Verification and documentation

- [x] TV01 Run every command in [quickstart.md](quickstart.md), plus `cargo deny check`, `scripts/check-crypt-deps.sh` and `npm run check:affected`; fill the plan's Verification table with each command, result and evidence. SC-004 stays "Blocked" until the pilots move (verified: the plan's Verification table is filled; every check passed locally except the vector check, which needs Python's `argon2` and touches nothing here)
- [x] TV02 In `CHANGELOG.md` under `Unreleased`: a "Changed" entry for `kafkade-store` keeping temporary storage in memory and refusing code that can't, with the new `UnsafeEngine::TemporaryFiles`, and a second "Changed" entry for the vault format's rows L19 and L20 (no byte changes) (FR-012) (verified: two Changed entries under Unreleased)
- [x] TV03 Update `specs/009-store-temp-memory/spec.md` and `plan.md` **Status** to "Implemented" with the date, only once TV01 passes (verified: spec and plan say implemented on 2026-12-28, not released)
- [x] TV04 Stage the work and propose a commit as `/speckit-git-commit` describes (verified: staged; commit proposed)
- [x] TV05 **Maintainer**: commit, push and open the pull request; CI, including **Store on Windows**, must pass (verified: pull request #46 merged on 2026-12-29; every CI job succeeded, including **Store on Windows**, **Vectors** and **CI Pass**)
- [x] TV06 **Maintainer**: at release, add the `security/affected.json` entry with no fixes (plan P1, decided A), and cut the release (research R8) (verified: released as `v0.2.2` (#47) on 2026-12-29, GitHub release immutable, with its `security/affected.json` entry listing no fixes)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (T001, T002)**: first. Nothing else starts until the maintainer accepts the format's wording.
- **Foundational (T003)**: after T002. Blocks every story.
- **User Story 2 (T004 to T006)**: after T003.
- **User Story 1 (T007 to T009)**: after T006, because T009 adds its call after T006's check in `engine::check`.
- **User Story 3 (T010 to T012)**: after T008, which it extends.
- **User Story 4 (T013 to T016)**: after T011, so the documentation describes the finished behaviour.
- **Verification (TV01 to TV06)**: last, in order.

### Within Each User Story

- Tests first, and they must fail before the code.
- `engine.rs` before `open.rs` and `create.rs`.

### Parallel Opportunities

- T013 to T016 touch different files and can be done together.
- Otherwise the work is in `engine.rs` and is sequential.

## Parallel Example: User Story 4

```text
Task: "T013 Document the returned connection in lib.rs, create.rs, open.rs and outcome.rs"
Task: "T014 Add the line to docs/design.md Safe opening"
Task: "T015 Update kafkade-testkit/README.md What the checks can't show"
Task: "T016 Update the module comment in tests/refusals.rs"
```

## Implementation Strategy

### MVP first

1. T001 to T003.
2. User Story 2 (T004 to T006): code that can never keep temporary storage in memory is refused.
3. Stop and validate both builds.

### Incremental delivery

1. Add User Story 1: every connection asks for memory.
2. Add User Story 3: a request that didn't hold is refused.
3. Add User Story 4 and the verification phase. One pull request for all of it, then a release.

## Notes

- `create`, `open`, `repair_key_check` and the migration runner keep their signatures. The runner is not touched
  (spec D2).
- No new `unsafe` code and no new dependency (plan Technical Context).

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
