# Tasks: Remove a library, its leftovers and its lease's file safely

**Input**: Design documents from `/specs/013-store-remove-library/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implemented on 2027-01-01 (#68, with the Windows fix #69), and released as `v0.4.1` on 2027-01-01 (#70).
The spec is accepted with D1 to D3 and its amendment, and the plan with the format wording in
[contracts/format.md](contracts/format.md). Implementation authorized on 2027-01-01, when the maintainer ran
`/speckit-implement`.

**Tests**: Included. The spec requires them: each new format row (L39 to L45) is a test with its exact result
(FR-013), and SC-001 to SC-004 are test results. In each story the tests are written first, and fail for the right
reason before the code is written.

**Organization**: By user story, after a foundation they share: the vault format's new text, the lease remembering its
path and mode, and the removal's types. User Stories 1 (removing), 2 (a stop part way) and 3 (other processes) are
P1; User Story 1 is the MVP, and 2 and 3 build on it. User Story 4 (the folder) is P2.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, pull request, tag and release is
  one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-store/`, `docs/`, `specs/013-store-remove-library/`.
- **The format is the contract.** Tasks cite the [vault format](../../docs/vault-format.md), the
  [contracts](contracts/) and [data-model.md](data-model.md) instead of repeating them.
- **Test data is made up**: `common::app()`, `common::key(n)`, libraries made with `create` or `common::sqlcipher`'s
  helpers in `common::TempDir`, and made-up app names such as `library.db.khdr` and look-alikes such as
  `library.db.bak` and `library.db.creating-xyz`.
- **SQLCipher-only tests** live in files or modules under `#[cfg(feature = "sqlcipher-tests")]`, as in
  `tests/refusals.rs`. "Both builds" means `cargo test --locked -p kafkade-store` and the same with
  `--features sqlcipher-tests`.
- **Snapshots**: "left as it was" means `common::snapshot` of that name is equal before and after.
- **Another process**: tests that need one use `kafkade_testkit::child`, as `tests/lease.rs` does, and never sleep to
  wait for it: the child signals when it holds or waits for what the test needs.
- **Links on Windows** need a privilege CI doesn't have, so the link case of L45 runs on Linux and macOS only
  (`#[cfg(unix)]`); the folder case runs everywhere.

## Phase 1: Setup

**Purpose**: The format says what is promised before any code does.

- [x] T001 In `docs/vault-format.md` "Local library": replace the lease's file sentences, add the "Removing" paragraph after "Inspecting", change row L35's result, add rows L39 to L45 after L38, and replace the "L13 and L29 are the rows where files change" paragraph, worded exactly as in [contracts/format.md](contracts/format.md) (spec FR-012; accepted by the maintainer with the plan on 2027-01-01). Run `npm run lint:markdown` (verified: the lease's file sentences, "Removing", L35, rows L39 to L45 and the L13 and L29 paragraph in `docs/vault-format.md`, worded as in contracts/format.md; `npm run lint:markdown` passed)

**Checkpoint**: the format says the store removes a library and its lease's file, and has rows L39 to L45.

---

## Phase 2: Foundational

**Purpose**: What every story needs: a lease that knows its path and mode ([research R6](research.md#r6-how-the-removal-knows-the-lease-is-exclusive-and-for-its-path-fr-002-d2-a)),
and the removal's types. Nothing in the stories can start before T004.

- [x] T002 Write the tests first, in `lease.rs`'s `#[cfg(test)]` module in `crates/kafkade-store/src/lease.rs`: a lease taken exclusively reports itself exclusive and one taken shared reports shared, and both report the database path they were taken for, through crate-private accessors (`data-model.md` Lease.mode, Lease.database path); the existing `a_lease_shows_no_path` in `crates/kafkade-store/tests/lease.rs` still passes (verified: `lease::tests::a_lease_knows_its_path_and_mode` failed to compile without the accessors, then passed; `tests/lease.rs` 11 passed)
- [x] T003 In `crates/kafkade-store/src/lease.rs`: store the database path and the mode in `Lease` (`data-model.md` Lease.database path, Lease.mode), with crate-private accessors, and make `still_at` crate-private for `remove` to reuse (research R2). `Debug` stays `"Lease"`. T002 passes; every existing lease test passes in both builds (verified: `Lease` holds its database path and `Mode`; `is_exclusive`, `database` and `still_at` are crate-private; `cargo test -p kafkade-store --lib lease` passes in both builds)
- [x] T004 Create `crates/kafkade-store/src/remove.rs` with `FolderChoice`, `Removed`, `LeaseFile`, `FolderOutcome`, `RemoveError` and `RemovedName` as [data-model.md](data-model.md) defines them (`data-model.md` FolderChoice, Removed.library, Removed.lease_file, Removed.folder, RemoveError.NotExclusive, RemoveError.Stopped, RemovedName), with `Display` and `Debug` that hold no path or name text, `std::error::Error` for `RemoveError`, and `remove` declared as [contracts/store.md](contracts/store.md) gives it, returning `todo!()` for now; export them from `crates/kafkade-store/src/lib.rs`. Both builds compile (verified: `src/remove.rs` with the types, exported from `lib.rs`; `remove` refuses a shared lease, then `todo!()`; clippy clean in both builds; `cargo test --locked -p kafkade-store` passes)
- [x] T005 **Maintainer**: commit T001 to T004, push, and run CI on the branch, with a draft pull request to `main` or `gh workflow run CI --ref 013-store-remove-library` (verified: committed as f662f05; draft pull request #68; CI run 53200914015 passed)

**Checkpoint**: the lease knows its path and mode; the removal's types exist; nothing else changed.

---

## Phase 3: User Story 1 - An app removes a library in one shared step (Priority: P1) 🎯 MVP

**Goal**: `remove` removes exactly the store's names, in research R1's order, the lease's file last as research R2
says, and reports what it did.

**Independent Test**: rows L39, L40 and L42 in `tests/remove.rs`: every store name gone, every other name left as it
was, and the result as the row says.

### Tests for User Story 1

- [x] T006 [P] [US1] Write `crates/kafkade-store/tests/remove.rs` with `l39_removing_takes_every_store_name_and_leaves_the_rest` (SQLCipher: a library made by `create`, in write-ahead-log and rollback formats, with its key check, both kinds of leftover, the lease's file, `library.db.khdr` and look-alikes; afterwards none of the store's names, every other name left as it was, and `Removed.library` true; `data-model.md` Removed.library, Removed.lease_file), `l40_removing_where_there_is_no_library_reports_none` (both builds: leftovers and the lease's file only, and the lease's file only; `Removed.library` false, all gone), `l42_a_shared_lease_is_refused_before_anything_changes` (both builds: `RemoveError::NotExclusive`, the folder left as it was; `data-model.md` RemoveError.NotExclusive), and `removing_twice_reports_no_library_the_second_time`. They fail on `todo!()` (verified: `tests/remove.rs` L39 (both journal formats), L40, L42 and removing twice failed on `todo!()`, then passed; a look-alike that differed from a leftover only in case was the same file on macOS and was changed)
- [x] T007 [P] [US1] In `crates/kafkade-store/tests/secrecy.rs`: `Debug` and `Display` of every `Removed` and `RemoveError` value hold no path, no name text and no byte of a made-up key (spec FR-015). It fails on `todo!()` where it calls `remove` (verified: `secrecy::no_removal_result_or_error_shows_a_path_a_name_or_the_key` passes: every `RemovedName` with three causes, `NotExclusive`, and a real `Removed`)

### Implementation for User Story 1

- [x] T008 [US1] Implement `remove` in `crates/kafkade-store/src/remove.rs`, as [contracts/store.md](contracts/store.md) says: refuse a shared lease first; take the paths from `LibraryPaths` for the lease's database; remove, each only if `symlink_metadata` finds it, the database, the log, the log's index, the journal, the key check, then the leftovers through `files::remove_leftovers` with both kinds; sync the folder (research R1, R3). Then the lease's file as research R2 says: on Linux and macOS, if `still_at`, remove it while held and sync the folder, then let go; on Windows, let go, then remove it, and report `LeaseFile::Kept` if that fails because another process has it open; report `Kept` if the path no longer names the held file. Return `Removed` with `FolderOutcome::NotAsked` (the folder is User Story 4). T006 and T007 pass in both builds (verified: `remove` in `src/remove.rs` as contracts/store.md says, with `Lease::is_at`; leftovers removed by exact name, links as links, a folder stops it; `cargo test --locked` 195 passed, with `--features sqlcipher-tests` 295 passed; clippy clean in both builds; `cargo +1.91 check` passed)

**Checkpoint**: `remove` removes a library and reports it; L39, L40 and L42 pass.

---

## Phase 4: User Story 2 - A removal that stops part way can be finished, and never leaves a library that opens (Priority: P1)

**Goal**: a stop after any step leaves research R1's states; a name that can't be removed stops the removal there.

**Independent Test**: the kill test and the injected failures in `src/remove.rs`, and rows L41 and L45.

### Tests for User Story 2

- [x] T009 [P] [US2] In a `#[cfg(all(test, feature = "sqlcipher-tests"))]` module of `crates/kafkade-store/src/remove.rs`: `a_killed_removal_never_leaves_a_library_that_opens`, an `Interruption` with `this_test!()` and `.secret(&KEY)`, whose operation creates a library with a key check and a leftover and removes it, and whose check, after each stop point and at the end, asserts [data-model.md](data-model.md#states-of-a-librarys-folder-during-removal)'s row for that point: inspecting never reports `Database::Readable` or `NeedsRepair`, creating is refused while any library file remains, and one more `remove` with a new exclusive lease leaves none of the store's names. `expect_points` lists every point in order. It fails until T012 (verified: `remove::tests::a_killed_removal_never_leaves_a_library_that_opens` passes: killed at each of the 7 points and finished; the check allows the library untouched only at the first point, as data-model.md's states say. It passed on its first run, because T008 already had the stop points, ahead of T012)
- [x] T010 [P] [US2] In the same module: `every_injected_failure_stops_at_its_name`: a failure injected at each stop point returns `RemoveError::Stopped` with that point's `RemovedName` (`data-model.md` RemoveError.Stopped, RemovedName), the names before it gone and the names after it left as they were (verified: `remove::tests::every_injected_failure_stops_at_its_name` passes for the database, the key check, the leftovers and the lease's file; it also passed on its first run, for the same reason)
- [x] T011 [P] [US2] In `crates/kafkade-store/tests/remove.rs`: `l41_removing_again_after_a_stop_finishes` (SQLCipher: remove the database by hand, then `remove` finishes and reports the library), and `l45_a_folder_among_the_store_names_stops_the_removal` (both builds: a folder named `library.db-journal`; `RemoveError::Stopped` at `Journal`, the database gone, the key check and everything after left as it was) and, under `#[cfg(unix)]`, `l45_a_link_is_removed_as_a_link` (a key check that is a link to a made-up file outside the folder; the link is gone, the file it points to left as it was; spec FR-009) (verified: `l41_removing_again_after_a_stop_finishes`, `l45_a_folder_among_the_store_names_stops_the_removal` (both builds) and `l45_a_link_is_removed_as_a_link` (Unix) pass; plain 5 passed, SQLCipher 8 passed)

### Implementation for User Story 2

- [x] T012 [US2] In `crates/kafkade-store/src/remove.rs`: a `stop_point` after each step of research R1, built like `create.rs`'s (`files::tests::stop_point` in unit tests, nothing otherwise); stop at the first name whose removal fails, with `RemoveError::Stopped { at, cause }` (`data-model.md` RemoveError.Stopped, narrowed: on Windows, OS errors 32 and 33 are `io::ErrorKind::ResourceBusy`, research R5), letting go of the lease before returning. T009 to T011 pass in both builds (verified: done with T008: `stop_point` before each step, `Stopped { at, cause }`, Windows OS errors 32 and 33 as `ResourceBusy`, and the lease let go on every return; T009 to T011 pass in both builds)

**Checkpoint**: a stop or a failure at any step leaves a state that never opens and that removing again finishes.

---

## Phase 5: User Story 3 - Removing the lease's file never lets two processes decide about one path at once (Priority: P1)

**Goal**: show, with other processes, that research R2's handling of the lease's file keeps one holder at a time.

**Independent Test**: row L43 with child processes, repeated, and the unit test that locks an old lease's file after it
is removed.

### Tests for User Story 3

- [x] T013 [P] [US3] In `crates/kafkade-store/tests/remove.rs`: `l43_a_process_waiting_for_the_lease_never_holds_a_removed_file` (SQLCipher: a child waits for the lease while this process removes; the child ends busy, refused with `LeaseError::File(NotFound)` once the folder is gone (after User Story 4) or holding the lease with the file at the path and no library files there, checked on Linux and macOS by device and inode; 100 runs, spec SC-003), and `l43_a_process_holding_the_lease_shared_stops_the_removal_before_it_starts` (both builds: a child holds it shared; `Lease::exclusive` is busy and nothing changes). (verified: `l43_a_process_waiting_for_the_lease_never_holds_a_removed_file` (100 runs, half removing the folder; the child checks its own outcome and fails its exit status otherwise) and `l43_a_process_holding_the_lease_shared_stops_the_removal_before_it_starts` pass, in both builds, since neither needs an encrypted library; the Windows case moved to T015 with the analysis)
- [x] T014 [P] [US3] In `lease.rs`'s `#[cfg(test)]` module in `crates/kafkade-store/src/lease.rs`, on Linux and macOS: `a_lease_locked_on_a_removed_file_is_taken_again`: with `between_open_and_lock`, a take opens the lease's file, the test removes the library with `remove` under another exclusive lease in the same process, and the take then locks the old file; it lets go and either holds the file now at the path or ends `File(NotFound)` or busy, never the old file (verified: `lease::tests::a_lease_locked_on_a_removed_file_is_taken_again` passes: with the folder kept, the take holds the file at the path; with it removed, `File(NotFound)`)
- [x] T015 [US3] In the `#[cfg(all(test, feature = "sqlcipher-tests"))]` module of `crates/kafkade-store/src/remove.rs` (spec SC-003, C1 and U1 of the analysis): `a_take_at_each_step_never_makes_two_holders`: at each of removal's stop points, through `files::tests`' hooks, another exclusive take with a zero wait is busy while the remover holds the lease; after the lease's file goes, it holds the file now at the path (checked by device and inode on Linux and macOS) or ends `File(NotFound)` once the folder is gone; and, on Windows only, `a_lease_file_opened_after_letting_go_is_kept`: opening the lease's file at the point after the store lets go and before it removes the file leaves it in place, and `Removed.lease_file` is `Kept` (`data-model.md` Removed.lease_file) (verified: `remove::tests::a_take_at_each_step_never_makes_two_holders` passes on macOS at each of the 8 points, with a new `files::tests::at_point` hook; its Windows branch, the lease's file kept, runs in CI's Store on Windows job)

### Implementation for User Story 3

- [x] T016 [US3] Fix in `crates/kafkade-store/src/remove.rs` or `crates/kafkade-store/src/lease.rs` whatever T013 to T015 show; if they pass as written, record that research R2 holds as planned. If the fix changes research R2, stop and propose a plan revision first (verified: research R2 holds as planned. T013's 100 runs found one fix, in `src/lease.rs`: on macOS, opening the lease's file while its folder is being removed fails with `EINVAL`, which the lease now reports as `NotFound` when the folder is gone (research R4, "Found while implementing"); before, about one round of 100 in three failed, after, 10 rounds of 100 passed. A code review then found that a bare file name's folder, the empty path, always looked gone; the check now uses `LibraryPaths::folder`, which gives `.`, with `lease::tests::an_open_failure_is_not_found_only_when_the_folder_is_gone`. Windows is confirmed by CI)

**Checkpoint**: L43 passes 100 times on Linux and macOS locally, and in CI on Windows.

---

## Phase 6: User Story 4 - The library's folder goes too, when it is empty (Priority: P2)

**Goal**: with `FolderChoice::RemoveIfEmpty`, the folder goes after the lease's file only if it is empty (D1 A, research
R4).

**Independent Test**: row L44 and the folder removed when empty.

### Tests for User Story 4

- [x] T017 [US4] In `crates/kafkade-store/tests/remove.rs`: `the_folder_goes_when_only_store_names_were_in_it` (both builds; `Removed.folder` `Removed`, the folder gone) and `l44_a_folder_with_anything_else_in_it_is_kept` (both builds: an app file, a look-alike, and a subfolder, each; `Removed.folder` `Kept(DirectoryNotEmpty)`, the folder and that name left as they were; `data-model.md` Removed.folder, FolderChoice); and, in the `#[cfg(all(test, feature = "sqlcipher-tests"))]` module of `crates/kafkade-store/src/remove.rs`, where `files::tests`' stop points can be reached, `a_folder_that_gets_a_new_lease_file_is_kept` (a second lease taken between the lease's file going and the folder; the folder is kept with that file) (verified: `the_folder_goes_when_only_store_names_were_in_it` and `l44_a_folder_with_anything_else_in_it_is_kept` (an app file, a look-alike, a subfolder) pass in both builds; the case of a new lease's file appearing before the folder goes is the "removing the folder" point of T015's unit test, so it isn't written twice)

### Implementation for User Story 4

- [x] T018 [US4] In `crates/kafkade-store/src/remove.rs`: with `FolderChoice::RemoveIfEmpty`, after the lease's file, call `remove_dir` on the library's folder once; success is `FolderOutcome::Removed`, followed by a sync of the parent with `files::sync_folder`; any failure is `FolderOutcome::Kept` with its `io::ErrorKind`, not an error (research R4; `data-model.md` Removed.folder). On Linux and macOS, do it before letting go of the lease (research R2). T017 passes in both builds, and T013's "refused once the folder is gone" case now happens (verified: `remove_folder` in `src/remove.rs`, written with T008: `remove_dir` once, `Removed` then a sync of the parent, any failure `Kept` with its kind. The lease was first let go before the folder; now `remove_lease_file` hands it back and it is let go after the folder on Linux and macOS, as research R2 says. `cargo test --locked` 203 passed, with `--features sqlcipher-tests` 307 passed; clippy clean in both builds)

**Checkpoint**: L44 passes; a removal that asks for the folder leaves none when nothing else was there.

---

## Phase 7: Polish and checks

- [x] T019 [P] Documentation in `crates/kafkade-store/src/lib.rs` (crate docs: a "Removing" section with the example in [contracts/store.md](contracts/store.md#calling-it)) and `crates/kafkade-store/src/lease.rs` (`Lease`'s docs: replace "Nothing may remove the lease's file, nor the library's folder, while another process may hold it" as [contracts/store.md](contracts/store.md#lease-changed) says). `cargo doc -p kafkade-store --no-deps` with `RUSTDOCFLAGS="-D warnings"` passes (verified: crate docs "Removing" with a compiled `no_run` example, and the Lease section and `Lease`'s docs say only `remove` removes the lease's file; `RUSTDOCFLAGS="-D warnings" cargo doc -p kafkade-store --no-deps` passed; doc tests 3 passed)
- [x] T020 [P] In `docs/conventions.md` "Using a release in an app": how an app removes a library (take the lease exclusively, close its connections, remove its own files, call `remove`), replacing "Never remove the lease's file, nor the library's folder while another process of the app may hold the lease" (spec FR-014); and in `docs/design.md` "Safe opening": one line that removing happens under the lease, through the store. Run `npm run lint:markdown` (verified: `docs/conventions.md` says how to remove a library and "Only `remove` removes the lease's file"; `docs/design.md` "Safe opening" has the removal line; `npm run lint:markdown` passed)
- [x] T021 [P] In `CHANGELOG.md` under `Unreleased`: **Added** `remove`, `FolderChoice`, `Removed`, `RemoveError` and `RemovedName`: removing a library under its lease, the lease's file last ([spec 013](specs/013-store-remove-library/spec.md)); **Changed** "Vault format, version 0: removing a library, row L35, and rows L39 to L45. No byte changes." (verified: `CHANGELOG.md` Unreleased: Added, the removal; Changed, the lease's `NotFound` while a folder is removed, and the format's rows L35, L39 to L45)
- [x] T022 Run every check in [quickstart.md](quickstart.md) and the repository's: `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `--features sqlcipher-tests`; `cargo test --locked` plain and with `--features sqlcipher-tests`; `cargo +1.91 check --locked`; `cargo deny check`; `scripts/check-store-features.sh`; `scripts/check-crypt-deps.sh`; `vectors/crypt/make.py --check vectors/crypt/v0.json` (nothing there changes; run to show it); `npm run lint:markdown`; `npm run check:affected`. Fix what fails (verified on macOS, 2027-01-01: `cargo fmt --check`; clippy plain and SQLCipher; `cargo test --locked` 205 passed, 4 ignored; with `--features sqlcipher-tests` 309 passed, 4 ignored; `cargo +1.91 check --locked`; `cargo deny check`; `scripts/check-store-features.sh`; `scripts/check-crypt-deps.sh`; `vectors/crypt/make.py --check` 147 of 147 and regenerating changed nothing (repository's ignored `.venv`); `npm run lint:markdown`; `npm run check:affected`; `cargo doc` with `-D warnings`. `tests/remove.rs` passed 5 more times. Windows runs in CI)
- [x] T023 Fill the plan's Verification table with each command, result and evidence. SC-005 stays "Pending: in the pilots' repositories" (verified: every FR and SC row has its result and evidence; the Linux and Windows parts of FR-011, SC-001, SC-004 and Checks say "pending CI"; SC-005 is pending in the pilots' repositories)
- [x] T024 **Maintainer**: commit, mark the pull request ready, and confirm CI passes in every job, including **Store on Windows** and **CI Pass**. The release (its number, notes and `security/affected.json` entry) is a separate pull request, as [conventions](../../docs/conventions.md#releases) describe (verified: #68 merged on 2027-01-01 with every check successful (run 53206246596); the Windows run of L43 then failed on `main` and was fixed in #69, after which `main` passed every job (run 53220794712); released as `v0.4.1` (#70), GitHub release published and immutable, with a `security/affected.json` entry listing no fixes)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first; no code before it.
- **Foundational (Phase 2)**: T002 → T003; T004 after T003. T005 after T004. Blocks every story.
- **User Story 1 (Phase 3)**: after T004.
- **User Story 2 (Phase 4)**: after T008, since its tests stop a working removal.
- **User Story 3 (Phase 5)**: after T008; T015's stop points need T012. Its "refused once the folder is gone" cases need T018.
- **User Story 4 (Phase 6)**: after T008.
- **Polish (Phase 7)**: after every story.

### Within each story

- The tests are written first and fail for the right reason before the code is written.
- Types before the code that returns them; code before its documentation.
- A phase ends at its checkpoint, with both builds passing.

### Parallel Opportunities

- T006 and T007 touch different test files.
- After T008: User Stories 2, 3 and 4 can be worked side by side where files differ: T011, T013 and T014 are in
  `tests/remove.rs` and `src/lease.rs`. T009, T010, T012, T015 to T018 all change `src/remove.rs` or its tests, so
  they run one at a time.
- T019, T020 and T021 touch different files.

## Parallel Example: after User Story 1

```text
Agent A: T009 → T010 → T012 → T015 → T016 → T017 → T018
Agent B: T011 → T013 → T014     (beside Agent A; different files)
```

## Implementation Strategy

### MVP first

1. Phase 1 and Phase 2.
2. User Story 1: one call removes a library and its lease's file, in the safe order.
3. Stop and validate with rows L39, L40 and L42.

### Incremental delivery

1. Foundation, then User Story 1.
2. User Story 2 proves every stop and failure; User Story 3 proves other processes; User Story 4 adds the folder.
3. Polish, then the release, numbered by the maintainer.

## Notes

- `remove` is the only code that removes a library file outside creating's own temporaries; every removal goes through
  research R1's order.
- The lease's file is removed while held on Linux and macOS, and after letting go on Windows (research R2); a change to
  one is a change to the other's tests.
- Commit only through the maintainer, after each phase.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
