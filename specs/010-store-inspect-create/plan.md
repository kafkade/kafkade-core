# Implementation Plan: Inspect a library read-only, and create one that appears only when migrated

**Branch**: `010-store-inspect-create` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/010-store-inspect-create/spec.md`

**Status**: Accepted on 2026-12-29, with P1 decided as A and P2 as B (Revision 1); Revision 2 applied the same day on
the maintainer's instruction. Implemented on 2026-12-29 (#51), and released as `v0.3.0` on 2026-12-30 (#52)

## Summary

`kafkade-store` gains `inspect`, which reports what is at a library's path without changing any file, and `create`
changes to take the app's migration set and creation step, running the migrations on the temporary database before it
appears at the path (spec D1). Inspecting reads in a way that never writes: a `readonly_shm` read when a log is
present, as opening does; otherwise a `nolock` read-only probe that only tells rollback from write-ahead-log format,
followed by a locked read for a rollback-format library or an immutable one for a write-ahead-log library
([research R1, R2](research.md)). Opening's read-only check uses the same steps when a journal is present without a
log, so it no longer creates files there (FR-022, row L27; P2), and neither call opens the database file outside
SQLite, so a connection the app already holds keeps its locks (FR-023, row L28; Revision 2). Both rely on the app
serializing launch. A hot journal is reported as needing repair, with its reason, and no header values
(spec D3; R3 found no safe in-memory rollback). `create`'s new `CreateError` says whether this call published the
library and whether its key check was written (R6); the key check stays after publishing (D4). The library's file names and
leftover prefixes become public (R8), and the format gains them, the two calls, the key reuse rule (D2) and rows L21 to
L28. The first task puts that text into the format, for the maintainer to read.

## Technical Context

**Language/Version**: Rust, edition 2024; oldest supported Rust 1.91, as for the rest of the workspace.

**Primary Dependencies**: unchanged: `rusqlite` 0.44 with no SQLite build feature of its own, `kafkade-crypt`,
`zeroize`. Tests: `rusqlite` with `bundled` or `bundled-sqlcipher-vendored-openssl`, `kafkade-testkit`, `sha2`, as
today.

**Storage**: no saved byte changes. The format's text gains the file names, creating, inspecting, key reuse and six
rows ([contracts/refusal-rows.md](contracts/refusal-rows.md)).

**Testing**: `cargo test` on the plain build and with `sqlcipher-tests`, on Linux, macOS and Windows CI. New:
`tests/inspect.rs` (L21, L22, byte-for-byte snapshots); `create`'s unit interruption tests extended to the migration
points (L23, L24) and to each stage of `CreateError`; L25 and L26 in `tests/create.rs`; the SQLite behaviours of R1 and
R2 pinned in `tests/readonly_probe.rs`.

**Target Platform**: where the apps build: macOS, iOS, Linux, Windows, and later Android. CI runs Linux and Windows.

**Project Type**: a Rust library, an existing member of this workspace.

**Performance Goals**: inspecting opens at most two read-only connections and reads page 1 and three header values;
creating adds the app's migrations before publishing, which it runs today right after. Nothing measurable.

**Constraints**: no new `unsafe` code; the key module stays the only one. No new dependency or `rusqlite` feature. No
path, key or content in any message. The results of rows L1 to L20 and the runner's behaviour unchanged; `open`'s
read-only check changes only when a journal is present without a log (FR-022).

**Scale/Scope**: about 400 lines of Rust and 500 of tests; the format's local library section; documentation in the
crate, design, conventions and testkit README; every caller of `create` in this repository (7 test files and two unit
test helpers).

Every unknown is answered in [research.md](research.md). One finding still needs Windows: the `nolock` probe (R2),
checked by its pinned test in the **Store on Windows** job before inspecting and opening rely on it.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | Names, inspecting and creating are mechanisms; the key reuse rule covers only the store's files, and leaves backups and sync to the app. No app names | Pass |
| Code earns its place: two apps and protects data | Every encrypting app creates and opens through it; it stops a blank library being mistaken for one that lost its data | Pass |
| Rust decides, Swift carries | Rust only. No bindings, no Swift | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged | Pass |
| Don't invent cryptography | None. Journal pages are never decrypted outside SQLCipher (R3) | Pass |
| Never fall back to plaintext, or create, reset or replace a library | Inspecting writes nothing; creating refuses any library file and removes only leftovers; no result creates where a library file exists | Pass |
| No telemetry; no secrets in logs or errors | No output. New messages name states and stages | Pass |
| Saved formats need a spec and approval first | No saved byte changes. The format's new text and rows go in first, worded in [contracts/refusal-rows.md](contracts/refusal-rows.md), for the maintainer to approve | Pass |
| Test vectors, including ones that must be refused | Each new row is a test with the exact result | Pass |
| No unfixed weakness written publicly | Only `kafkade-core`'s own behaviour (R10), no app's | Pass |
| Test data is made up | Made-up keys and libraries in temporary folders | Pass |
| Checks | Existing Rust jobs, plain and with `sqlcipher-tests`, Linux and Windows. No new job; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/010-store-inspect-create/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── store.md             # the public interface: names, inspect, the new create
│   └── refusal-rows.md      # the format additions, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                 # local library: names, creating, inspecting, key reuse; rows L21 to L28 (first task)
docs/design.md                       # "Safe opening": inspecting and creating (FR-020)
docs/conventions.md                  # "Using a release": launch with inspect, create with the set, key reuse (FR-020)
crates/kafkade-store/
├── src/
│   ├── files.rs                     # LibraryFiles becomes public LibraryPaths; CREATING, WRITING_KEY_CHECK, Leftover;
│   │                                #   the key check write reports whether its rename happened
│   ├── inspect.rs                   # new: inspect, Inspection, Present, Database, Header, JournalFormat, RepairReason
│   ├── open.rs                      # read-only check: R1's steps with a journal and no log (FR-022); shares the
│   │                                #   key check table and probe mapping with inspect
│   ├── create.rs                    # new signature; migrate before publishing; CreateError stages; interruption tests
│   ├── outcome.rs                   # CreateError, its messages
│   ├── runner.rs                    # classification over header values, shared with Header::standing; Standing
│   ├── set.rs                       # MigrationSet::last_step
│   └── lib.rs                       # exports; crate docs: inspecting, creating, key reuse
└── tests/
    ├── readonly_probe.rs            # pins R1 and R2
    ├── inspect.rs                   # new: L21, L22
    ├── create.rs                    # L25, L26; the new create
    └── refusals.rs (L27, L28), lifecycle.rs, secrecy.rs, shared_checks.rs, plain_build.rs   # move to the new create
crates/kafkade-testkit/
├── tests/example_app.rs             # moves to the new create
└── README.md                        # C3: creating's steps include the migrations
CHANGELOG.md                         # Unreleased: Added, Changed (breaking)
```

**Structure Decision**: all in the existing `kafkade-store` crate. One new module, `inspect.rs`, beside `open.rs`,
whose checks it shares. No new crate or dependency.

## Order of work

1. **The format**: add the text and rows L21 to L28 to `docs/vault-format.md`, worded as in
   [contracts/refusal-rows.md](contracts/refusal-rows.md). Stop for the maintainer to read it.
2. **Pin SQLite's behaviour**: R1, R2 and R11 as kept tests in `tests/readonly_probe.rs`; the maintainer runs them in
   Windows CI, with a draft pull request or a manual run, before step 4 relies on them. If Windows differs, stop and
   propose a revision.
3. **Names**: `LibraryPaths`, the prefixes and `Leftover` in `files.rs`; the crate's own code moves to them.
4. **Inspecting and opening**: the first look at the database through SQLite only (R11, FR-023, L28); the shared read
   of R1 in `files.rs` and `open.rs`; `open`'s read-only check uses it
   when a journal is present without a log, with test L27 and every existing refusal test; `runner.rs`'s
   classification over header values and `Standing`; `inspect.rs`; tests L21 and L22.
5. **Creating**: `last_step`; `CreateError`; `create` checks set and step, migrates before publishing, reports stages;
   the key check write reports its rename; unit interruption tests at every point, including the runner's; L25, L26.
6. **Callers**: every test and the testkit example app move to the new `create`; the shared checks pass.
7. **Documentation**: crate docs, design, conventions, testkit README, changelog; `security/affected.json` per P1 at
   release. No release: the maintainer cuts it (R9).

## Planning decisions

The spec's D1 to D4 are settled. These are smaller choices made while planning, each with a recommendation.

### P1: Does the release record a fixed security problem?

- **Options**:
  - **A: No problem.** The release entry lists no fixes. An unmigrated library is a correctness gap that every pilot
    works around today, not a way to read or change data.
  - **B: A new problem**, so the version check flags apps on 0.2.2 and earlier.
- **Recommendation**: **A**. Nothing here protects data from anyone; it stops an app misreading its own state.
- **Status**: Decided by the maintainer on 2026-12-29: **A. No problem; the release entry lists no fixes**

### P2: `open`'s stray-journal case (research R10)

`open`'s read-only check creates `-shm` and `-wal` for a WAL-format library with a stray journal. It is outside this
spec, which doesn't change `open`.

- **Options**:
  - **A: A separate issue**, fixed by moving `open`'s read-only check onto inspecting's read (R1) in its own change.
  - **B: Fix it here**, as an amendment to the accepted spec: `open` uses the same read as `inspect`.
  - **C: Document it** in the format's rows as a known limit, and change nothing.
- **Recommendation**: **A**. It touches the opening path every app uses and spec 005's guarantees, so it deserves its
  own review; nothing in this spec depends on it. The maintainer files or asks for the issue.
- **Status**: Decided by the maintainer on 2026-12-29: **B. Fix it here**, "since this one is a breaking change either
  way". The spec gained FR-022 and row L27 (Revision 1)

## Complexity Tracking

None: no rule in the Constitution Check is broken.

## Architecture decisions

- None. The lasting choices are the spec's D1 to D4, and the format's text records them.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: no saved data changes. `create`'s signature and error type change, so every app
  that calls it changes two lines ([contracts/store.md](contracts/store.md#moving-an-app)); the release raises the
  middle number (R9). Libraries made by 0.2.x open as before; inspecting reports one that was never migrated as "not
  started".
- **Failure and interruption handling**: inspecting never writes, so a stop during it changes nothing. Creating: before
  the link, only names starting with `.creating-` exist, and the next `create` removes them; after the link, the
  library is at the creation step and `CreateError` says whether its key check was written; after the key check's
  rename, everything is there (R6). A failing step rolls itself back on the temporary database, which is then removed.
- **Security boundaries**: the temporary database is encrypted with the library's key from its first page and migrated
  with temporary storage in memory (spec 009). `inspect` takes the key only to give it to SQLCipher through the key
  call, as `open` does. No key leaves the process or appears in a message.
- **Unchanged guarantees**: the results of rows L1 to L20, `open`'s read-only check except with a journal and no log,
  `repair_key_check`, the runner's rules for steps, the `unsafe`
  boundary, and that no result creates, resets, replaces or deletes a library.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test inspect` (L21: every state, snapshot before and after) | Pass | `tests/inspect.rs`: 15 tests, every state compared before and after; passed on macOS, and in CI on Linux and Windows (runs 52632753240 and 52648740735) |
| FR-002 | The same: `present` exact in each state, each kind of leftover | Pass | `leftovers_alone_are_reported_and_are_no_library`, `leftovers_beside_a_library_are_reported_with_it` (each kind, a folder with a leftover's name, a hard-linked second name, a name that only looks like one) |
| FR-003 | The same: key check absent, matching, not matching, unreadable, newer, a dangling link, a folder | Pass | `the_key_check_is_reported_as_opening_reports_it_and_never_as_absent_when_it_is_there` |
| FR-004 | The same: header values, journal format, and `standing` for each row of the [data model](data-model.md#inspection) | Pass | `a_rollback_library_reads_clean_and_beside_a_stray_journal_or_log`, `a_write_ahead_library_reads_with_and_without_its_log_and_index`, `a_library_s_standing_against_a_set_follows_the_runner`; `runner.rs` `the_standing_follows_the_three_header_values` |
| FR-005 | The same (L22): hot journal, the same beside a WAL-format database, log without index, WAL-format with an empty stray `-wal`; reason exact, no header. A zeroed index reads (L21) | Pass | `l22_a_journal_to_roll_back_or_a_log_without_its_index_needs_repair`; an index of zeros reads in `a_write_ahead_library_reads_with_and_without_its_log_and_index` |
| FR-006 | The same: wrong key, a flipped bit with a matching key check, and no key check | Pass | `a_database_that_doesnt_open_gives_the_key_check_table_s_answer` |
| FR-007 | `cargo test --locked -p kafkade-store --test plain_build`: `inspect` and `create` refused as unsafe database code, folder unchanged | Pass | `plain_build.rs` `l1_inspecting_without_sqlcipher_is_refused_and_touches_nothing` and `l1_creating_without_sqlcipher_is_refused_and_creates_nothing` (`NotCreated` of unsafe database code), in `cargo test --locked` |
| FR-008 | Review: every new message is fixed text with no path, key or content | Pass | Reviewed (T017, T026): `inspect` adds no message; `CreateError`'s `Display` is fixed text naming the stage. `CreateError::Migration` carries the runner's `StoreError`, whose `Debug` and source hold SQLite's error, as the runner's errors already do: the rest of P10, out of scope (spec, Privacy) |
| FR-009 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test create`: the library returned is at the step | Pass | `tests/create.rs` `a_new_library_is_encrypted_migrated_and_matches_its_key_check`, `a_library_can_be_created_at_an_earlier_step_of_its_set` |
| FR-010 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create` (L23, L24: real kill at every point) | Pass | `create.rs` `a_killed_create_leaves_only_leftovers_or_a_library_at_its_step`: a real kill at all 14 points |
| FR-011 | The same: after a stop before "linked", the next `create` succeeds and leaves only the library's files; from "linked" on, it is refused as already existing with the snapshot, leftovers included, unchanged. `files.rs` unit tests: only exact leftover names are removed | Pass | The same test's check, and `every_injected_failure_says_what_it_left`; `files.rs` `leftovers_are_only_this_package_s_own_temporary_names` and `only_the_exact_generated_names_are_leftovers` |
| FR-012 | The same: a stop between the link and the key check opens with `NeedsRepair` | Pass | The kill test: from "linked#1" to before "after the rename#1", the library opens with `KeyCheckState::NeedsRepair` |
| FR-013 | The same: simulated failure at each stage returns the stage of R6; L25 reports the step | Pass | `every_injected_failure_says_what_it_left` (eight stop points), `a_library_that_appears_while_creating_is_left_alone`; `tests/create.rs` `l25_a_failing_step_is_reported_and_nothing_appears` |
| FR-014 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` (L1 to L3, L16, L19 on the new `create`) | Pass | `refusals.rs` L1 to L3, L16 and L19 on the new `create`, and `tests/create.rs` `l16_creating_where_a_library_file_is_refused_unchanged`, `l26_an_invalid_set_or_step_is_refused_before_any_file_is_touched` |
| FR-015 | Review of `inspect.rs` and `create.rs`: no write in `inspect`; `create` removes only leftover names | Pass | Reviewed (T017): `inspect.rs` writes, renames and removes nothing; `create` removes only names `LibraryPaths::leftover` matches, as regular files |
| FR-016 | `cargo doc` shows `LibraryPaths`, `CREATING`, `WRITING_KEY_CHECK`; the format lists them | Pass | `LibraryPaths`, `CREATING`, `WRITING_KEY_CHECK` and `Leftover` exported and documented; `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps` passed; listed in `docs/vault-format.md` "Local library" |
| FR-017 | The format and crate docs state the rule of [contracts/refusal-rows.md](contracts/refusal-rows.md) | Pass | `docs/vault-format.md` "Reusing a saved key"; crate docs "Creating"; `Present::any_library_file`; `docs/conventions.md`; tested by `inspect.rs` `key_reuse_follows_the_library_files_present` |
| FR-018 | Rows L21 to L28 in `docs/vault-format.md`, approved by the maintainer; their tests in the SQLCipher build, and the plain build's refusals (FR-007) | Pass | Rows L21 to L28 in `docs/vault-format.md`, accepted by the maintainer on 2026-12-29 (T002). Tests: L21 and L22 `tests/inspect.rs`; L23 and L24 `create.rs` kill test; L25, L26 `tests/create.rs`; L27 `open.rs` unit tests and `refusals.rs` `l27_…`; L28 `refusals.rs` `l28_…`; the plain build refuses both calls |
| FR-019 | The interruption test's `expect_points` lists every point in order, the runner's once per step, and its check classifies every label it is called with | Pass | The kill test's `expect_points` lists all 14 points in order, the runner's once per step; its check maps every label to its position and fails an unknown one |
| FR-020 | `docs/design.md` and `docs/conventions.md` have the text | Pass | `docs/design.md` "Safe opening" and `docs/conventions.md` "Using a release" have the text, linking to this spec |
| FR-021 | `CHANGELOG.md` Unreleased entry; `security/affected.json` at release, per P1 | Pass | Released as `v0.3.0` (#52) on 2026-12-30, with its changelog section and a `security/affected.json` entry listing no fixes (P1); `npm run check:affected` passed |
| FR-022 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib open` (L27: killed at, and failed by injection after, the read-only check; every file's bytes as they were) and `--test refusals` (rows L1 to L20 unchanged) | Pass | `open.rs` `an_empty_stray_journal_…`, `a_zeroed_stray_journal_…` (kill), `a_refusal_after_the_read_only_check_…` (injection): every file's bytes as they were; they failed against the earlier `open`. `refusals.rs` `l27_…`; L1 to L20 unchanged |
| FR-023 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` (L28: after `open` and `inspect` in this process, another process still finds the library busy; L5 and L6 unchanged); review: no `File::open` of the database path in `files.rs`, `open.rs`, `inspect.rs` | Pass | `refusals.rs` `l28_opening_and_inspecting_keep_the_locks_a_connection_in_this_process_holds` (failed before the fix: "opening released the holder's locks"); `an_unencrypted_database_with_a_hot_journal_is_not_encrypted_and_never_repaired`; L5, L6 unchanged; reviewed: no `File::open` of the database |
| SC-001 | FR-001's test, in the SQLCipher build on Linux, macOS and Windows CI | Pass | FR-001's tests in CI on Linux and Windows: run 52632753240 (`1bbda89`, `inspect`) and run 52648740735 (`84922c4`), every job successful |
| SC-002 | FR-010's test | Pass | FR-010's test |
| SC-003 | FR-013's test | Pass | FR-013's tests |
| SC-004 | In kora, once it resumes on the release (kafkade/kora#82) | Blocked: needs kora | `v0.3.0` is released; kafkade/kora#82 hasn't resumed on it yet |
| SC-005 | `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` | Pass | `cargo test --locked` and `cargo test --locked --features sqlcipher-tests` passed for the workspace on 2026-12-29 |
| SC-006 | Read the format and `cargo doc` for `inspect`: every `Database` state and `present` has a next step | Pass | Crate docs "Launching" example and `docs/conventions.md` give a next step for every `Database` state and for `present` |
| Checks | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `sqlcipher-tests`; `cargo +1.91 check --locked`; `npm run lint:markdown`; CI including Windows | Pass, but one check not run locally | 2026-12-29 on macOS: `cargo fmt --check`, clippy plain and with `sqlcipher-tests`, both test runs, `cargo +1.91 check --locked`, `scripts/check-crypt-deps.sh`, `cargo deny check`, `npm run lint:markdown`, `npm run check:affected`, `cargo doc -D warnings` passed. `vectors/crypt/make.py --check` couldn't run locally (no `argon2` module in the system Python); nothing under `crates/kafkade-crypt` or `vectors/` changed, and CI's **Vectors** job passed. CI, including **Store on Windows** and **CI Pass**, passed on `10bea0b`, `1bbda89` and `84922c4` (runs 52627809143, 52632753240, 52648740735); the first run, 52619497484, failed as plan Revision 3 records |

## Revisions

### Revision 1 (2026-12-29): fix opening's stray-journal case here

With the plan's acceptance, the maintainer chose P2 option B, so the spec gained FR-022 and row L27, and `open`'s
read-only check moves onto inspecting's read when a journal is present without a log.

Checking that change found that a `nolock` read, in another process from a writer part way through a rollback-journal
write, reads past it without any error ([research R1](research.md#r1-how-to-read-a-library-without-changing-any-file)).
So the probe now only tells the formats apart; a rollback-format library is then read with locks, which reports busy,
and a write-ahead-log library with no log is read immutable. The research, the contract's `RepairReason`, the refusal
rows and the quickstart changed to match.

### Revision 2 (2026-12-29): after `/speckit-analyze` and an independent review

GPT 6.3 Astra reviewed the spec, plan, research, contracts and tasks; each finding was checked against the code before
it was accepted. The maintainer said "go ahead and apply the remediations". The two open choices were applied with the
recommended options; the maintainer can reverse either.

- **The database file is no longer opened outside SQLite** (B2; [research R11](research.md#r11-opening-the-database-file-outside-sqlite)).
  `read_start`'s `File::open`, used by `open` today, releases on close every POSIX lock this process's connections
  hold. An empty file is now recognised from its size and an unencrypted database by a keyless SQLite read (verified).
  This changes `open` too: spec FR-023 and row L28.
- **A precondition, not a guarantee, for the steps of R1** (B1). Another process changing the journal format between
  the probe and the read can still make the read write; apps serialize launch, and the format, docs and L21 say so.
- **A zeroed index is read, not repaired** (B3): the research table was wrong; `readonly_probe.rs` already shows it.
- **Two creations at one path** (B4; [research R12](research.md#r12-two-creations-at-one-path)): apps serialize
  creating; the spec's edge case was wrong about the result, though a library at the path is still always at its step.
- **Promises narrowed to what tests show** (B5): L21 and SC-001 exclude a connection in the same process (R4); FR-022
  and L27 cover the read-only check, with a test that fails the opening by injection right after it; a failure of the
  writable open itself is unchanged (R10).
- **Windows CI** (B6): CI runs on pull requests to `main` or by hand, not on a pushed branch, so T004 is a draft pull
  request or a manual run, by the maintainer.
- **Also**: exact result codes for the probe and an empty stray `-wal` (I1); header values from one transaction (I2);
  `CreateError` described relative to the call, and key reuse needs a fresh inspection (I3); SQLite's error in a
  migration failure noted as the rest of P10 (I4); interruption tasks rewritten for how kills, injected failures and
  `expect_points` actually work (I5); the runner's and the shared checks' fixtures keep their migrations (I6); rows
  tested in the SQLCipher build, with the plain build refusing (I7); links and non-files never read through, never
  absent (I8, [R13](research.md#r13-links-and-other-non-files-at-a-librarys-paths)); test helpers and platform
  expectations (I9); "journal format" throughout, and stale wording (A1, A2); leftover removal checked (A3).
- **Round 2 of the review**: the precondition now covers any writer, checkpoint, recovery or change to the journal
  files, not only a format change; only the exact generated leftover names are leftovers, so creating never removes
  a name like `library.db.creating-archive` (R12); the keyless read's results are exact, and an unencrypted database
  with a hot journal is never repaired (R11); FR-022 and the format's text carry R4's same-process exception; the
  interruption tasks emit each new point once, include the final open's points, keep the runner's three-step fixture,
  and expect a retry after publishing to be refused with nothing changed; Windows results for an empty stray `-wal`
  are settled at T004.

### Revision 3 (2026-12-29): the Windows results of T004

The **Store on Windows** job (run 52619497484) ran T003's tests. All passed but one: with an empty stray `-wal` and no
`-shm` beside a WAL-format library, a `readonly_shm=1` read on Windows creates `-shm` and reads, where Unix gives
`CANTOPEN` and changes nothing. That is the behaviour `a_log_without_its_index_needs_writing_unless_read_only_creates_one`
already records for a log with frames, and the reason for opening's Windows rule, which refuses a log without its
index before SQLite sees the files; inspecting uses the same rule (T009, T016). The design doesn't change: the test's
Windows expectation is set to what Windows does, as T003 (g) planned, and research R1 and R2 record the result.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Plan | Accepted by the maintainer, with P1 decided as A as recommended and P2 as B ("accept the plan with your recommendation for P1, but I would like to fix it in this spec since this one is a breaking change either way"). Implementation isn't authorized by this |
| 2026-12-29 | Implementation | Authorized by the maintainer by running `/speckit-implement` |
