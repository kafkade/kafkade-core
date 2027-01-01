# Implementation Plan: Remove a library, its leftovers and its lease's file safely

**Branch**: `013-store-remove-library` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/013-store-remove-library/spec.md`

**Status**: Accepted on 2027-01-01, with the format wording in [contracts/format.md](contracts/format.md).
Implementation authorized on 2027-01-01.

## Summary

One call in `kafkade-store`, `remove(lease, folder)`, removes a library at the path the caller's exclusive lease holds:
the database first, then its journal files and key check, then the leftovers, then the lease's file, then the folder
if asked and empty (D1 A, D2 A, D3 A). The order means a stop never leaves a library that opens, and removing again
finishes ([research R1](research.md#r1-the-order-of-removal-and-what-a-stop-leaves-fr-003)).

The lease's file goes last, and only while no one else can hold it. On Linux and macOS the store removes it while still
holding the lease, relying on the lease's existing check that a lock is on the file at the path; on Windows it lets go
first, and the system refuses to remove a file another process has opened
([R2](research.md#r2-removing-the-leases-file-without-two-holders-fr-004-fr-005)). The vault format's "the store
never removes it" and row L35 change, and rows L39 to L45 are added ([contracts/format.md](contracts/format.md)),
approved before any code.

## Technical Context

**Language/Version**: Rust, edition 2024, oldest supported Rust 1.91, as today.

**Primary Dependencies**: unchanged. The removal uses `std::fs` only.

**Storage**: no saved byte changes. The format's text about the lease's file, row L35, and new rows L39 to L45.

**Testing**: `cargo test` plain and with `sqlcipher-tests`, on Linux and macOS locally and in CI, and on Windows in
CI's **Store on Windows** job. New `tests/remove.rs` for the rows, with `kafkade_testkit::child` for other processes;
unit tests in `src/remove.rs` for the kill test (`Interruption`, a stop after each step) and injected failures, as
creating has (R7).

**Target Platform**: macOS, iOS, Linux, Windows; Android later.

**Project Type**: an existing Rust library in this repository.

**Performance Goals**: at most nine file removals and three folder syncs. Nothing measurable.

**Constraints**: no new dependency and no `unsafe`. No path, name text or content in any error or result. Rows L1 to
L34 and L36 to L38 keep their results. Nothing in Swift changes.

**Scale/Scope**: about 200 lines of Rust and 450 of tests; `Lease` records its path and mode; the format's local library
section; the crate documentation, design and conventions.

Every unknown is answered in [research.md](research.md). None needs a device.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | Removing the store's names in a safe order is a mechanism. When to remove, which library, the app's own files and its keys stay in the app | Pass |
| Code earns its place: two apps and protects data | rook and kora remove the lease's file, and all three pilots remove the library's files, each by hand; a wrong order loses or mixes a library | Pass |
| Rust decides, Swift carries | Rust only; Swift unchanged | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged | Pass |
| Don't invent cryptography | No cryptography; removal reads nothing | Pass |
| Never fall back to plaintext, or create, reset or replace a library because a key is missing or a check failed | Removal never creates or replaces anything, needs no key, and runs only when the app asks, under an exclusive lease | Pass |
| No telemetry; no secrets in logs or errors | No output; results and errors carry kinds of name and `io::ErrorKind` only | Pass |
| Saved formats need a spec and approval first | No saved byte changes. The format's new text and rows go in first, worded in [contracts/format.md](contracts/format.md), for the maintainer to approve | Pass |
| Test vectors, including ones that must be refused | Each new row is a test with its exact result; L42 and L45 are refusals | Pass |
| No unfixed weakness written publicly | Only `kafkade-core`'s behaviour and the pilots' published reports | Pass |
| Test data is made up | Made-up keys and libraries in temporary folders | Pass |
| Checks | Existing Rust and Windows jobs; `scripts/ci-plan.sh` already runs both for `crates/`. No new job; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/013-store-remove-library/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── store.md             # kafkade-store: remove, FolderChoice, Removed, RemoveError, Lease
│   └── format.md            # the format change, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                 # local library: the lease's file, "Removing", L35, rows L39 to L45 (first task)
docs/design.md                       # "Safe opening": removing under the lease
docs/conventions.md                  # "Using a release": how an app removes a library (FR-014)
CHANGELOG.md                         # Unreleased: Added
crates/kafkade-store/
├── src/
│   ├── remove.rs                    # new: remove, FolderChoice, Removed, RemoveError, RemovedName; stop points
│   ├── lease.rs                     # Lease records its database path and mode; docs; the check that the held
│   │                                #   file is still at the path, shared with taking
│   ├── files.rs                     # sync_folder used for the parent; remove_leftovers reused
│   └── lib.rs                       # exports; crate docs "Removing"
└── tests/
    └── remove.rs                    # new: rows L39 to L45, with child processes
```

**Structure Decision**: one new module beside `create.rs`, as creating and inspecting each have theirs; the lease keeps
its file.

## Complexity Tracking

None: no rule in the Constitution Check is broken.

## Architecture decisions

- None. The spec's D1 to D3 record the choices; nothing here outlasts them.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: no saved byte changes and no version change. An app built on `v0.4.0` never calls
  `remove`, and its libraries are removed the same way by a later build. Existing calls are unchanged.
- **Failure and interruption handling**: R1's order, with the table in
  [data-model.md](data-model.md#states-of-a-librarys-folder-during-removal): a stop or a failed name leaves the names
  before it gone and none after it touched, never a library that opens, and removing again finishes. The lease is
  released on every return, and by the system if the process dies.
- **Security boundaries**: no key, no database opened, nothing read. The removal acts only on the store's exact names
  in the folder of the path its exclusive lease holds, never through a link.
- **Unchanged guarantees**: creating, opening, inspecting and the lease keep their rows; nothing creates, resets or
  replaces a library; no telemetry.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test remove`: L39, every store name gone and every other name left | Pending | |
| FR-002 | The same: L42, a shared lease refused before anything changes; the path comes from the lease (R6) | Pending | |
| FR-003 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib remove`: the kill test, a stop after each step; L41 | Pending | |
| FR-004 | Review of `remove.rs` and L39: the lease's file is the last store name removed; Linux and macOS while held, Windows after letting go (R2) | Pending | |
| FR-005 | `--test remove`: L43 with child processes; the unit tests that open the old lease's file before removal and lock it after, and that take the lease at each stop point | Pending | |
| FR-006 | `--test remove` and `--lib remove`: each result and each injected failure's `RemovedName` | Pending | |
| FR-007 | `--test remove`: L44, and the folder removed when empty | Pending | |
| FR-008 | Review: the folder synced after the leftovers and the lease's file, the parent after the folder, before `Ok` (R3). Windows: review only; it relies on the file system's journal, as creating does (spec FR-008) | Pending | |
| FR-009 | `--test remove`: L45, a link removed as a link, its target unchanged; a folder stops the removal | Pending | |
| FR-010 | Review: `remove` opens no database and takes no key | Pending | |
| FR-011 | CI's Rust job (Linux) and **Store on Windows** job, and macOS locally | Pending | |
| FR-012 | `docs/vault-format.md` has [contracts/format.md](contracts/format.md)'s text and rows, approved by the maintainer before any code | Pending | |
| FR-013 | Each of L39 to L45 names its test in `tests/remove.rs` | Pending | |
| FR-014 | `docs/conventions.md` "Using a release" says how to remove a library, and no longer says never to remove the lease's file | Pending | |
| FR-015 | `--test remove`: `Debug` and `Display` of every result and error hold no path or name text | Pending | |
| SC-001 | FR-001's test on Linux, macOS and Windows | Pending | |
| SC-002 | FR-003's kill test | Pending | |
| SC-003 | FR-005's tests: L43 repeated 100 times, and a take at each stop point | Pending | |
| SC-004 | FR-013, in the SQLCipher build on the three systems | Pending | |
| SC-005 | Each pilot's report after it adopts the release | Pending: in the pilots' repositories | |
| Checks | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `sqlcipher-tests`; both test runs; `cargo +1.91 check --locked`; `npm run lint:markdown`; CI including Windows | Pending | |

## Revisions

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Plan | Accepted by the maintainer, with the format wording in [contracts/format.md](contracts/format.md). Implementation isn't authorized by this |
| 2027-01-01 | Implementation | Authorized by the maintainer, who ran `/speckit-implement` |
