# Tasks: Remove `adopt` from kafkade-store's migration runner

**Input**: Design documents from `/specs/006-store-remove-adopt/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/runner.md](contracts/runner.md), [quickstart.md](quickstart.md)

**Status**: Accepted by the maintainer on 2026-12-27, and implementation authorized the same day ("accept tasks
/speckit-implement /rubberduck"), with a review by a model from another family.

**Tests**: The runner's existing tests are the proof (FR-004, SC-002, SC-003). No new test is needed: the change only
removes code, and the refusal that stays already has tests that compare the file before and after.

**Organization**: By user story. User Story 1 removes the code; User Story 2 updates the documents.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Every commit, push, pull request, tag and release is one of these.

---

## Phase 1: Setup

**Purpose**: A baseline to compare against.

- [x] T001 Run `cargo test --locked -p kafkade-store` and `cargo test --locked -p kafkade-store --features sqlcipher-tests` on the unchanged code, and note the names of the tests in `crates/kafkade-store/tests/runner.rs` that pass, so T005 can show that every test not about `adopt` still passes (verified: 40 runner tests on plain SQLite and 41 on SQLCipher passed on the unchanged code; their names were saved for T005)

---

## Phase 2: Foundational

No shared prerequisites beyond T001.

---

## Phase 3: User Story 1 - The runner no longer offers a way to mark a database it didn't migrate (Priority: P1) 🎯 MVP

**Goal**: `adopt` and `NotAdoptable` are gone; every other behaviour is as in 0.1.0.

**Independent Test**: The crate and its tests build without `adopt`, and every remaining runner test passes on both
builds.

- [x] T002 [US1] In `crates/kafkade-store/tests/runner.rs`, remove the tests `adopt_carries_over_a_database_made_another_way`, `adopt_joins_the_apps_transaction` and `adopt_refuses_what_it_cant_carry_over`, the `AdoptCase` type and the `// adopt` section heading; in `a_connection_without_a_journal_is_refused`, `progress_works_on_a_read_only_connection_and_migrating_is_refused` and `check_refuses_badly_numbered_sets_before_anything_runs`, remove only the `adopt` assertion and any line that existed only to set it up (research R2). Run the tests: they must still pass against the current code (verified: `cargo test --locked -p kafkade-store --test runner` passed, 37 tests, against the unchanged code; the only names missing from T001's list are the three `adopt_*` tests)
- [x] T003 [US1] In `crates/kafkade-store/src/runner.rs`, remove `MigrationSet::adopt`, `mark_adopted`, the `has_tables` field of `Header` and the query column that fills it, and any import only they used (research R1, [contracts/runner.md](contracts/runner.md)) (verified: `cargo build -p kafkade-store` with no warnings; the diff removes only `adopt`, `mark_adopted`, `has_tables` and its query column)
- [x] T004 [US1] In `crates/kafkade-store/src/error.rs`, remove `StoreError::NotAdoptable` and its message, and change `UnmarkedNotEmpty`'s description to "The database has schema objects but no set's mark." ([contracts/runner.md](contracts/runner.md)) (verified: same build; `UnmarkedNotEmpty` reads "The database has schema objects but no set's mark.")
- [x] T005 [US1] Run `grep -rn "adopt\|NotAdoptable" crates/kafkade-store/src` (expect nothing), both test runs from T001 (every test noted there that isn't about `adopt` still passes, including `an_unmarked_database_with_tables_is_refused`), `cargo fmt --check` and both clippy runs with `-D warnings` (verified: the search found nothing; plain 37 and SQLCipher 38 runner tests passed, differing from T001 only by the three `adopt_*` tests; `--test runner unmarked` 4 passed; `cargo fmt --check` and both clippy runs passed)

**Checkpoint**: the runner is as in 0.1.0, minus `adopt`.

---

## Phase 4: User Story 2 - The documents say so (Priority: P2)

**Goal**: Readers find that `adopt` is gone and why.

**Independent Test**: Every remaining mention of `adopt` in the repository's documents is either history or points to
this spec.

- [x] T006 [P] [US2] Add an Unreleased "Removed" entry to `CHANGELOG.md`: `kafkade-store`'s `MigrationSet::adopt` and `StoreError::NotAdoptable`, which existed to carry over test libraries made with `refinery`; no app used them; an unmarked database with tables is still refused (verified: Unreleased "Removed" section added; `npm run lint:markdown` passed)
- [x] T007 [P] [US2] Add a one-line note pointing to [spec 006](spec.md), saying `adopt` was removed before `v0.2.0`, at the top of `specs/003-store-migration-runner/contracts/app-adoption.md`'s "Carrying over (D3)" section, beside `adopt` and `NotAdoptable` in `specs/003-store-migration-runner/contracts/runner.md`, and as a new entry in `specs/003-store-migration-runner/plan.md`'s Revisions. Don't rewrite what was decided then (verified: notes in `contracts/app-adoption.md`, `contracts/runner.md` (three places) and a new Revisions entry in spec 003's `plan.md`)
- [x] T008 [US2] Search the repository's Markdown and the crate's documentation comments for `adopt` (the method) and `NotAdoptable`, and check each remaining mention is history or points here; run `npm run lint:markdown` (verified: the remaining mentions are the changelog's Removed entry, spec 005's out-of-scope line, and spec 003's history, which now points here; `npm run lint:markdown` passed)

---

## Phase 5: Polish and verification

- [x] T009 Run the throwaway build of toku and fond against this checkout, as in [quickstart.md](quickstart.md) (SC-004). Neither app's checkout may change (verified: toku `eddce71` and fond `d88d448`, cloned to temporary folders, both `cargo check --workspace` passed with `kafkade-store` and `kafkade-crypt` built from this checkout; the apps' own checkouts unchanged)
- [x] T010 Run the repository's checks: `cargo +1.91 check --locked`, `scripts/check-crypt-deps.sh`, `cargo deny check`, `npm run check:affected` (verified: `cargo +1.91 check --locked`, `scripts/check-crypt-deps.sh`, `cargo deny check`, `npm run check:affected`, both test runs and `make.py --check` passed)
- [x] TV01 Fill the plan's Verification table with each command, result and evidence; mark CI and the release as pending (verified: the plan's Verification table is filled; CI and the release are pending; the review by Grok 4.7 is recorded in the plan's Revisions)
- [x] TV02 Set the spec's and plan's status to "Implemented", not released (verified: spec and plan set to "Implemented", not released)
- [x] TV03 **Maintainer**: review, commit and open the pull request; then #22 can release `v0.2.0` (verified: #32 merged with **CI Pass** succeeding; released as `v0.2.0` on 2026-12-27 (GitHub release, immutable))

---

## Dependencies and execution order

- T001 first: it is the baseline.
- T002 before T003 and T004: the tests stop using `adopt` before it goes, so every step compiles.
- T003 and T004 touch different files but must both be done before the crate builds again; do them together, then T005.
- T006 and T007 can run side by side, at any time after T001; T008 after both.
- T009 and T010 after T005; TV01 to TV03 last.

## Parallel example

```text
Task: "Add the Removed entry to CHANGELOG.md"            (T006)
Task: "Add the notes in spec 003 pointing to spec 006"   (T007)
```

## Implementation strategy

User Story 1 is the whole change to the code and the MVP; User Story 2 only documents it. Both are small enough for one
pull request, which #22's release then carries.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task line.
- If the implementation contradicts the plan, stop and propose a revision for the plan's "Revisions" section.
- Follow the repository's Git policy. Never commit: stage each finished phase and propose a commit as
  `/speckit-git-commit` describes.
