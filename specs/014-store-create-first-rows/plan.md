# Implementation Plan: Let an app write its first rows before a new library appears

**Branch**: `014-store-create-first-rows` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/014-store-create-first-rows/spec.md`

**Status**: Accepted on 2027-01-01, with the format wording in [contracts/format.md](contracts/format.md) and the
spec amendment to FR-005. Implementation authorized on 2027-01-01. Implemented (#76), and released as `v0.4.2` on
2027-01-02 (#80)

## Summary

A new call beside `create`, `create_with` (D3 A), takes the app's first-rows step and runs it on the new library, in its
own transaction after the migrations and before the library is closed and published (D2 A,
[research R1](research.md#r1-where-the-app-step-runs-in-creating-d2-a)). If the step fails, the app gets its own failure
back and nothing appears. If it changed what the store protects (its migration marks, temporary storage, or its key,
found by reopening the temporary database with the key), creating is refused and nothing appears
([R3](research.md#r3-what-the-store-checks-after-the-step-fr-005-fr-006)). `create` doesn't change. The vault format's
"Creating" text gains a paragraph, and rows L46 to L50 are added ([contracts/format.md](contracts/format.md)), approved
before any code.

**One spec amendment came with this plan, accepted on 2027-01-01**: FR-005's list of protected values adds the library's key (R3). A
step could otherwise change it with SQLCipher's `PRAGMA rekey` and publish a library its key check's key doesn't open.

## Technical Context

**Language/Version**: Rust, edition 2024, oldest supported Rust 1.91, as today.

**Primary Dependencies**: unchanged: `rusqlite` 0.44, `kafkade-crypt`.

**Storage**: no saved byte changes. The format's "Creating" text, and rows L46 to L50.

**Testing**: `cargo test` plain and with `sqlcipher-tests`, on Linux and macOS locally and in CI, and on Windows in CI.
Rows L46 to L50 in `tests/create.rs`; the new call's kill test and injected failures in `src/create.rs`'s unit tests;
secrecy in `tests/secrecy.rs`.

**Target Platform**: macOS, iOS, Linux, Windows; Android later.

**Project Type**: an existing Rust library in this repository.

**Performance Goals**: one more transaction and one reopen of the temporary database per creation with first rows.
Nothing measurable.

**Constraints**: no new dependency and no `unsafe`. `create` and rows L1 to L45 keep their results. No path, key or SQL
in the store's failures; the app's failure is passed through untouched.

**Scale/Scope**: about 150 lines of Rust and 350 of tests; the format's "Creating" section; the crate documentation and
conventions.

Every unknown is answered in [research.md](research.md). None needs a device.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | Running a step before publishing is a mechanism. Which rows, and what they mean, stay in the app's step | Pass |
| Code earns its place: two apps and protects data | brega and ldgr both write required first rows after `create` today, each guarding the gap its own way; a library without them looks damaged | Pass |
| Rust decides, Swift carries | Rust only | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged | Pass |
| Don't invent cryptography | None; the key check and SQLCipher as today. The reopen uses the existing keying | Pass |
| Never fall back to plaintext, or create, reset or replace a library because a key is missing or a check failed | The step runs only on the encrypted temporary database; a failed or refused step leaves nothing | Pass |
| No telemetry; no secrets in logs or errors | No output; the store's failures carry kinds only, and the app's failure is its own | Pass |
| Saved formats need a spec and approval first | No saved byte changes. The format's new text and rows go in first, worded in [contracts/format.md](contracts/format.md), for the maintainer to approve | Pass |
| Test vectors, including ones that must be refused | Each new row is a test with its exact result; L47 to L49 are refusals | Pass |
| No unfixed weakness written publicly | Only `kafkade-core`'s behaviour and the apps' published plans | Pass |
| Test data is made up | Made-up keys, sets and rows in temporary folders | Pass |
| Checks | Existing Rust and Windows jobs. No new job; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/014-store-create-first-rows/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── store.md             # kafkade-store: create_with, CreateWithError, FirstRowsChange
│   └── format.md            # the format change, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                 # local library: "Creating" paragraph, rows L46 to L50 (first task)
docs/conventions.md                  # "Using a release": creating with first rows (FR-011)
CHANGELOG.md                         # Unreleased: Added
crates/kafkade-store/
├── src/
│   ├── create.rs                    # create_with; create and create_with share one body, with or without a step;
│   │                                #   the step's transaction, the checks, the reopen; two stop points
│   ├── outcome.rs                   # CreateWithError, FirstRowsChange, CreateError::FirstRowsRefused
│   └── lib.rs                       # exports; crate docs "Creating"
└── tests/
    ├── create.rs                    # rows L46 to L50
    └── secrecy.rs                   # the new failures hold no path, key or SQL
```

**Structure Decision**: the step lives inside creating, in `create.rs`; the new types beside `CreateError`.

## Complexity Tracking

None: no rule in the Constitution Check is broken.

## Architecture decisions

- None. The spec's D1 to D3 record the choices.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: no saved byte changes. A library made by `create_with` is a library like any other;
  apps that don't use it see no change.
- **Failure and interruption handling**: the step's transaction commits before the temporary database is closed,
  synced and linked, so every state after a stop is one of [data-model.md](data-model.md#creating-with-first-rows-states-after-a-stop)'s:
  only leftovers, or the library with every first row.
- **Security boundaries**: the step gets only the transaction on the encrypted temporary database. The store reopens
  the database with the key before publishing, so it never publishes a library the key doesn't open.
- **Unchanged guarantees**: `create`, opening, inspecting, the lease and removing keep their rows; nothing creates,
  resets or replaces a library on a failed check; no telemetry.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test create`: L46's finished case, the library opens with the step's rows | Pass | `the_first_rows_are_in_the_new_library`: reopened, key check matches, at step 2, the row is there; `a_step_sees_the_creation_step_schema` |
| FR-002 | The same, and review: the step's transaction commits before `finish` and the link | Pass | `write_first_rows` commits, then `build` calls `finish` and links; `a_killed_create_with_leaves_leftovers_or_every_first_row` sees "first rows committed" before "migrated under a temporary name" |
| FR-003 | `--lib create`: the new call's kill test at each point; L46 | Pass | `a_killed_create_with_leaves_leftovers_or_every_first_row`: a kill at each of 16 points leaves only leftovers or the library with its row |
| FR-004 | `--test create`: L47, the app's failure returned unchanged, nothing at the path | Pass | `l47_a_failing_step_returns_its_failure_and_nothing_appears`: `FirstRows(Declined(7))`, the folder empty; `a_second_create_with_after_a_failed_step_has_only_its_rows` |
| FR-005 | `--test create`: L48 for marks and temporary storage; L49 for the key | Pass | `l48_a_step_that_changes_what_the_store_protects_is_refused` (user_version, application_id: `Marks`; temp_store FILE: `TemporaryStorage`); `l49_a_step_that_changes_the_key_is_refused` (`Key`); each leaves the folder empty |
| FR-006 | `--test create`: L48 for a step that runs `COMMIT` | Pass | `l48_…`: `COMMIT` gives `Transaction`, the folder empty |
| FR-007 | `create`'s kill test keeps its 14 points; rows L16, L21 to L28 unchanged | Pass | `a_killed_create_leaves_only_leftovers_or_a_library_at_its_step` unchanged with its 14 points; L16 and L21 to L28 tests pass; `create` passes `None` to `build` |
| FR-008 | `--test secrecy`: the store's new failures hold no path, key or SQL | Pass | `no_first_rows_refusal_shows_sql_a_path_or_the_key`: every `FirstRowsChange`, bare and wrapped, and a real rekey refusal |
| FR-009 | FR-003's kill test | Pass | FR-003's kill test; `an_injected_failure_at_each_first_rows_point_leaves_nothing` |
| FR-010 | `docs/vault-format.md` has [contracts/format.md](contracts/format.md)'s text and rows, approved before any code | Pass | `docs/vault-format.md`: the first-rows paragraph in "Creating" and rows L46 to L50, committed in 06ad5cb before the code |
| FR-011 | `docs/conventions.md` says how to create with first rows | Pass | `docs/conventions.md`, "Using a release in an app": creating with `create_with`, no marker of the app's own; `npm run lint:markdown` passes |
| FR-012 | `--test create`: L50, a step that tries to change the journal format; the library appears in rollback format with the rows | Pass | `l50_a_step_cant_change_the_journal_format`: `PRAGMA journal_mode = WAL` in the step; the library's mode is `delete` and it has the row |
| SC-001 | FR-003's kill test | Pass | FR-003's kill test |
| SC-002 | FR-004's test | Pass | FR-004's tests |
| SC-003 | FR-005 and FR-006's tests | Pass | FR-005 and FR-006's tests |
| SC-004 | Both builds; CI on Linux and Windows | Pass | Both builds pass on macOS (206 plain, 320 SQLCipher); Linux and Store on Windows in CI: passed on #76 (run 53268297150) and on `main` (run 53269154446) |
| SC-005 | brega's and ldgr's reports after they adopt the release | Pending: in the apps' repositories | |
| Checks | `cargo fmt --check`; clippy plain and with `sqlcipher-tests`; both test runs; `cargo +1.91 check --locked`; `npm run lint:markdown`; CI including Windows | Pass | 2027-01-01: fmt, clippy in both builds, both test runs, `cargo +1.91 check`, `cargo deny check`, `scripts/check-store-features.sh`, `scripts/check-crypt-deps.sh`, `cargo doc` with `-D warnings` and the doc tests, `npm run lint:markdown`, `npm run check:affected` pass. The vectors check didn't run locally (Python lacks `argon2`); no vector or `kafkade-crypt` file changed, and on `main` CI ran it and it passed. CI: passed on #76 (run 53268297150) and on `main` (run 53269154446) |

## Revisions

### Revision 1: the journal format, from the analysis (2027-01-01)

**Status**: Accepted by the maintainer on 2027-01-01, with the spec amendment from the same analysis.

A probe (research R3) showed SQLite ignores a change of journal mode inside the step's transaction, so the store
doesn't check it and `FirstRowsChange` has no `JournalFormat`. Row L48 no longer lists it, and a new row L50 records
that an attempt leaves the format as it was (spec FR-012). `PRAGMA rekey` does succeed inside the transaction, which
confirms the reopen with the key.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Plan | Accepted by the maintainer, with the format wording in [contracts/format.md](contracts/format.md) and the spec amendment to FR-005 (the key). Implementation isn't authorized by this |
| 2027-01-01 | Revision 1 | Accepted by the maintainer: the journal format, from the analysis |
| 2027-01-01 | Implementation | Authorized by the maintainer, who ran `/speckit-implement` |
