# Implementation Plan: Remove `adopt` from kafkade-store's migration runner

**Branch**: `006-store-remove-adopt` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

**Status**: Implemented on 2026-12-27, and released as `v0.2.0` on 2026-12-27 (GitHub release, immutable).

## Summary

Remove `MigrationSet::adopt` and `StoreError::NotAdoptable` from `kafkade-store` (spec D1: A), with the private code
only they used, and the tests that exist for them. Every other behaviour of the runner stays as in 0.1.0: an unmarked
database with tables is still refused with `UnmarkedNotEmpty`, and its description stops suggesting `adopt`. The
changelog gets a "Removed" entry, spec 003's documents point here, and a throwaway build of toku and fond against the
changed crate shows neither needs a change. It ships in `v0.2.0` (#22).

## Technical Context

**Language/Version**: Rust, edition 2024; oldest supported Rust 1.91.

**Primary Dependencies**: unchanged (`rusqlite` 0.44).

**Storage**: unchanged: the database header's `application_id` and `user_version`.

**Testing**: the runner's existing tests, plain and with `sqlcipher-tests`; a search for leftovers; a throwaway build of
toku and fond ([research R3](research.md#r3-proving-toku-and-fond-still-build-sc-004)).

**Target Platform**: unchanged.

**Project Type**: a Rust library, an existing member of this workspace.

**Performance Goals**: none; the change only removes code.

**Constraints**: no change to any other behaviour (FR-004); no change in toku or fond.

**Scale/Scope**: about 60 lines of the runner and its error, about 150 lines of tests, and a few lines of documents.

Nothing is unknown; [research.md](research.md) records what the removal touches.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | Removes a call that carried an app-specific migration path; what an app does with an unmarked database stays its own | Pass |
| Code earns its place: two apps and protects data | `adopt` no longer had any user, so it goes | Pass |
| Rust decides, Swift carries | Rust only | Pass |
| Never fall back to plaintext, or create, reset or replace a library | The runner still refuses an unmarked database with tables and changes nothing | Pass |
| No telemetry; no secrets in logs or errors | Unchanged | Pass |
| Saved formats need a spec and approval first | No saved format changes | Pass |
| Checks | The existing Rust job covers it; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/006-store-remove-adopt/
├── spec.md
├── plan.md                 # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/runner.md     # what changes in the runner's interface
├── checklists/requirements.md
└── tasks.md                # made by /speckit-tasks after approval
```

### Source code

```text
crates/kafkade-store/src/runner.rs     # adopt, mark_adopted and Header.has_tables removed (research R1)
crates/kafkade-store/src/error.rs      # NotAdoptable removed; UnmarkedNotEmpty's description reworded
crates/kafkade-store/tests/runner.rs   # adopt tests and lines removed (research R2)
specs/003-store-migration-runner/      # contracts/runner.md, contracts/app-adoption.md, plan.md: a note pointing here
CHANGELOG.md                           # Unreleased: Removed
```

**Structure Decision**: Changes stay in the existing crate and its existing test file. No file is added outside this
spec's folder.

## Order of work

1. Remove the tests and lines that use `adopt` (R2); the remaining tests must still pass against the current code.
2. Remove `adopt`, `mark_adopted`, `has_tables` and `NotAdoptable`, and reword `UnmarkedNotEmpty` (R1).
3. Run every check, and the throwaway build of toku and fond (R3).
4. Documents: the changelog and the notes in spec 003.

## Complexity Tracking

No rule is broken, so nothing needs justifying.

## Architecture decisions

- None. The decision is the spec's D1.

## Data, security, and recovery design

- **Migrations and compatibility**: the header layout is unchanged, so files made with 0.1.0 keep working; see the
  [data model](data-model.md).
- **Failure and interruption handling**: unchanged; each step is still one transaction, and migrating is now the only
  way a mark is written.
- **Security boundaries**: unchanged; the runner never sees a key.
- **Unchanged guarantees**: `migrate`, `migrate_to`, `progress`, every other error and refusal, locking, and safe
  opening (spec 005).

## Verification

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `grep -rn "adopt" crates/kafkade-store/src` finds nothing; review of `runner.rs`: only migrating writes the header | Passed | No `adopt` in `crates/kafkade-store/src`; review: the header is written only in `apply_up_to`, 2026-12-27 |
| FR-002 | `grep -rn "NotAdoptable" crates/` finds nothing | Passed | No `NotAdoptable` in `crates/`, 2026-12-27 |
| FR-003 | `cargo test --locked -p kafkade-store --test runner unmarked`; review of `UnmarkedNotEmpty`'s description | Passed | `--test runner unmarked`: 4 passed; `UnmarkedNotEmpty`'s description no longer mentions `adopt`, 2026-12-27 |
| FR-004 | `cargo test --locked -p kafkade-store`, plain and with `--features sqlcipher-tests`: every test not about `adopt` passes unchanged | Passed | Plain 37 and SQLCipher 38 runner tests passed; the only names missing from the baseline are the three `adopt_*` tests; the rest of `kafkade-store`'s tests pass, 2026-12-27 |
| FR-005 | `git diff` of `tests/runner.rs`: only `adopt` tests and lines removed | Passed | The diff of `tests/runner.rs` removes the three `adopt_*` tests, `AdoptCase`, and only the `adopt` lines of three others; confirmed by the independent review, 2026-12-27 |
| FR-006 | Review: the crate's docs, `CHANGELOG.md` and spec 003's notes | Passed | `CHANGELOG.md` Unreleased "Removed"; spec 003's `plan.md`, `contracts/runner.md` and `contracts/app-adoption.md` point here, 2026-12-27 |
| FR-007 | At the `v0.2.0` release (#22) | Passed | Changelog section `[0.2.0]`, "Removed"; released as `v0.2.0` on 2026-12-27 (GitHub release, immutable) |
| SC-001 | The two searches above | Passed | Both searches found nothing in the source, 2026-12-27 |
| SC-002 | The two test runs above | Passed | Both test runs passed, 2026-12-27 |
| SC-003 | `an_unmarked_database_with_tables_is_refused` (its helper compares the file before and after) | Passed | `an_unmarked_database_with_tables_is_refused` passed; its helper compares the file before and after, 2026-12-27 |
| SC-004 | The throwaway build of toku and fond in [quickstart.md](quickstart.md) | Passed | toku `eddce71` and fond `d88d448` in throwaway clones: `cargo check --workspace` passed with `kafkade-store` built from this checkout, 2026-12-27 |
| SC-005 | The changelog; the pull request's CI run, with **CI Pass** | Passed | Pull request #32: **CI Pass** succeeded, 2026-12-27 |

## Revisions

### Review by a model from another family (2026-12-27)

Grok 4.7 reviewed the implementation, at the maintainer's request, in two rounds. It found no blocking or important
issues: the removal touches only `adopt`, `read_header`'s query for `has_objects` is unchanged, and the removed tests
covered only `adopt`. One nit was accepted and fixed: spec 003's runner contract named `adopt` in two later rules in the
present tense, so its note now covers every rule and test there that names `adopt`. The second round reported no
remaining blocking issues or regressions.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Plan | Accepted by the maintainer ("accept the plan"). Implementation isn't authorized by this |
