# Implementation Plan: Fix the pilots' shared cases M1 to M5 in the store and the Keychain

**Branch**: `011-pilot-fixes-store-keychain` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/011-pilot-fixes-store-keychain/spec.md`

**Status**: Accepted on 2026-12-30, with the format wording in [contracts/format.md](contracts/format.md), and the
device checks deferred to #57 (TD01). Implementation isn't authorized by this.

## Summary

Five cases the three pilots each had to work around, fixed in the shared code for one release, `v0.4.0`, as the
spec's decisions chose:

- **M1** (D1 B): opening reads the header in the same read transaction as the key's proof, after any rollback, and
  returns it in `Opened`. The shared path for a hot rollback journal is then inspect, open with repair allowed,
  classify `opened.header`, and refuse by dropping it; the format says the rollback is the only change such a refusal
  leaves ([research R1, R2](research.md#r1-where-a-hot-rollback-journal-is-rolled-back-and-reading-the-header-in-the-same-snapshot-spec-d1)).
  No new call, no copy, no new `unsafe`.
- **M2** (D2 A): the runner reports `StoreError::Busy`, naming the step when one had started (R3).
- **M3** (D3 C): one `SqliteFailure`, an extended code with a category, replaces `rusqlite::Error` in `StoreError` and
  `i32` in `OpenError::Database` (R4).
- **M4** (D4 B): `Lease`, exclusive or shared, on `<database>.lease`, through the standard library's file locks, with
  a wait limit; the existing calls don't change (R5).
- **M5** (D5 B): `KeychainStore` gains `exists` and `list`; removing is listing, then the existing `delete` by name
  (R6 to R9).

## Technical Context

**Language/Version**: Rust, edition 2024, oldest supported Rust 1.91; Swift 6 with Xcode 26.6, as today.

**Primary Dependencies**: unchanged. `kafkade-store`: `rusqlite` 0.44, `kafkade-crypt`, `zeroize`; the lease uses
`std::fs::File`'s locks (stable since Rust 1.89, R5). Swift: `Security` and `LocalAuthentication`.

**Storage**: no saved byte changes. The format gains the lease's file name, the "opening after a rollback" text and
rows L29 to L36 ([contracts/format.md](contracts/format.md)).

**Testing**: `cargo test` plain and with `sqlcipher-tests`, on Linux, macOS (local) and Windows (CI). New
`tests/lease.rs` (child processes for each mode pair and a killed holder); L29 and L30 in `tests/refusals.rs`; L31 and
the categories in `tests/runner.rs`; secrecy of the new errors in `tests/secrecy.rs`. Swift: `swift test` for the
double and conformance, and the hosted Simulator tests for the real Keychain.

**Target Platform**: macOS, iOS, Linux, Windows; Android later. CI runs Linux, Windows, macOS and the iOS Simulator.

**Project Type**: a Rust library and a Swift package, existing members of this repository.

**Performance Goals**: opening reads three header values more, in the transaction it already makes; the lease is one
file open and one lock. Nothing measurable.

**Constraints**: no new `unsafe` code and no new dependency. No path, key, SQL text or content in any error. Rows L1 to
L28 keep their results. Nothing in Swift decides what a Keychain result means for a library.

**Scale/Scope**: about 350 lines of Rust and 600 of tests; about 120 lines of Swift and 250 of tests; the format's local
library section; documentation in the crate, design, conventions and Swift README; every match on `StoreError`,
`OpenError::Database` and `Opened` in this repository's tests.

Every unknown is answered in [research.md](research.md). Three checks need a signed build on a device and are
deferred to #57 (TD01), with #40: `list` and `exists` on a locked iPhone (R7), a shared lease held at suspension in an
app group container (R5), and `exists` in the real Keychain on the Mac (SC-005).

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | The header, busy, categories, the lease and Keychain listing are mechanisms. Which standings an app accepts, when it takes the lease, and what a missing key means stay in the app | Pass |
| Code earns its place: two apps and protects data | Each case was reported by at least two pilots; each protects a library from being changed, removed or mistaken for missing | Pass |
| Rust decides, Swift carries | The store's changes are Rust. Swift gains two calls that ask Apple and return what it said; nothing in Swift decides | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged | Pass |
| Don't invent cryptography | Nothing reads or decrypts pages outside SQLCipher; the rollback is SQLite's own (R1) | Pass |
| Never fall back to plaintext, or create, reset or replace a library | A refusal after a rollback leaves the library as its last commit; nothing creates, resets or replaces a library; `exists` never reports a key that is there as missing | Pass |
| No telemetry; no secrets in logs or errors | No output. Errors lose `rusqlite::Error` and its SQL text; `ListResult` hides names in its description | Pass |
| Saved formats need a spec and approval first | No saved byte changes. The format's new text and rows go in first, worded in [contracts/format.md](contracts/format.md), for the maintainer to approve | Pass |
| Test vectors, including ones that must be refused | Each new row is a test with the exact result | Pass |
| No unfixed weakness written publicly | Only `kafkade-core`'s own behaviour and the pilots' published reports | Pass |
| Test data is made up | Made-up keys, libraries and Keychain items in temporary folders and test groups | Pass |
| Checks | Existing Rust, Windows and Swift jobs. No new job; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/011-pilot-fixes-store-keychain/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── store.md             # kafkade-store: Opened.header, SqliteFailure, StoreError, Lease
│   ├── keychain.md          # KafkadeKeychain: exists, list; the double and conformance
│   └── format.md            # the format additions, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                 # local library: the lease's file, opening after a rollback, rows L29 to L36 (first task)
docs/design.md                       # "Safe opening": the lease, the header from opening
docs/conventions.md                  # "Using a release": launch under the lease; moving from 0.3.x
CHANGELOG.md                         # Unreleased
crates/kafkade-store/
├── src/
│   ├── open.rs                      # writable open reads the header in the proof's read transaction; Opened.header
│   ├── outcome.rs                   # Opened (#[non_exhaustive], header); SqliteFailure, ErrorCategory;
│   │                                #   OpenError::Database(SqliteFailure)
│   ├── error.rs                     # StoreError: Busy, StepId, StepFailed and Database with SqliteFailure;
│   │                                #   no public From<rusqlite::Error>
│   ├── runner.rs                    # busy mapping with the step; failures through SqliteFailure
│   ├── create.rs                    # failures through SqliteFailure
│   ├── inspect.rs                   # failures through SqliteFailure; header read shared with open
│   ├── files.rs                     # LibraryPaths::lease
│   ├── lease.rs                     # new: Lease, LeaseError
│   └── lib.rs                       # exports; crate docs: the shared path, the lease
└── tests/
    ├── refusals.rs                  # L29, L30
    ├── runner.rs                    # L31; categories
    ├── lease.rs                     # new: L32 to L36
    ├── secrecy.rs                   # the new errors
    └── …                            # matches on StoreError and OpenError::Database updated
swift/
├── Sources/KafkadeKeychain/         # KeychainStore.exists, list; ExistsResult, ListResult; SystemKeychain
├── Sources/KafkadeTestSupport/      # KeychainDouble, KeychainConformance
├── Tests/KafkadeKeychainTests/      # double and mapping tests
└── TestHost/Tests/                  # hosted Simulator tests of the real Keychain
```

**Structure Decision**: the existing crate and Swift package; one new Rust module, `lease.rs`. No new crate, product or
CI job.

## Complexity Tracking

No violations.

## Architecture decisions

- None. The spec's D1 to D5 record the trade-offs; none outlasts the 0.x interface.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: no saved byte changes, and every library made by `v0.3.0` opens unchanged. The
  interface breaks (R10): apps match `StoreError::Busy` and the new `StepFailed`/`Database` fields, read
  `OpenError::Database`'s `SqliteFailure`, and add `exists` and `list` to their own `KeychainStore` conformers. "Using a
  release" lists each change.
- **Failure and interruption handling**: a stop during opening's rollback leaves the journal or the rolled-back
  library, as SQLite guarantees today. A busy step leaves the library as after the step before. A process stopped while
  holding the lease releases it through the system; the lease's file stays, empty. A failed `list` or `exists` changes
  nothing.
- **Security boundaries**: the lease reads no library file and no key. Keychain listing returns names only, which hold
  a library id in hexadecimal as today; `exists` and `list` never read an item's bytes or prompt. Errors carry codes and
  categories, never SQL text, paths or values.
- **Unchanged guarantees**: rows L1 to L28; inspecting changes no file; opening opens the database only through SQLite;
  no new `unsafe`; temporary storage in memory on every connection; `kafkade-crypt` untouched.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` (L29: a hot journal at each standing, classified from `opened.header`) | Pending | |
| FR-002 | The same, L14 with a missing, non-matching and newer key check: nothing rolled back | Pending | |
| FR-003 | The same, L29: the refused library's header and schema through SQLite equal its last commit; `repaired` is true | Pending | |
| FR-004 | Review: no new `unsafe`, `#![deny(unsafe_code)]` outside the key module unchanged; no page read outside SQLite | Pending | |
| FR-005 | [contracts/format.md](contracts/format.md) in `docs/vault-format.md`, approved before code | Pending | |
| FR-006 | `cargo test --locked -p kafkade-store --test runner` (L31: a child process holds the write lock; `migrate`, `migrate_to`, `progress`) | Pending | |
| FR-007 | `cargo test --locked -p kafkade-store --test create`: a busy migration during creating is `CreateError::Migration(StoreError::Busy { .. })`, nothing published | Pending | |
| FR-008 | `tests/runner.rs`: each `ErrorCategory` from a made-up failure (read-only file, damaged page, full disk where the system allows it) | Pending | |
| FR-009 | `cargo test --locked -p kafkade-store --test secrecy`: `Display` and `Debug` of every new error hold no made-up path, key, SQL or content | Pending | |
| FR-010 | The existing runner tests, unchanged in meaning | Pending | |
| FR-011 | `cargo test --locked -p kafkade-store --test lease` (L32, L33) | Pending | |
| FR-012 | The same: waits end within their limit; zero tries once | Pending | |
| FR-013 | The same: L34, a killed child releases the lease | Pending | |
| FR-014 | The same: L35, `inspect` and `create` beside the lease's file; nothing removes it | Pending | |
| FR-015 | The same: a fresh folder; L36, a missing folder is refused and nothing is created | Pending | |
| FR-016 | Review and `tests/lease.rs`: no key parameter; works beside a library it can't read | Pending | |
| FR-017 | `docs/conventions.md`, `docs/design.md` and the crate docs say when to hold the lease which way | Pending | |
| FR-018 | Hosted Simulator tests: an item of each `FaceID` and `Availability` exists with no prompt; a missing one is missing | Pending | |
| FR-019 | The same: `list` returns exactly the saved names under its group, none of another group's | Pending | |
| FR-020 | The same: deleting each listed name empties the list; another service's and group's items remain | Pending | |
| FR-021 | `swift test`: the double's `exists`, `list` and `failNext…`; `KeychainConformance` passes for the double and, hosted, for `SystemKeychain` | Pending | |
| FR-022 | Review: no Swift code maps a Keychain result to a library decision | Pending | |
| FR-023 | `CHANGELOG.md` Unreleased and "Using a release" updated; the release pull request adds `security/affected.json` | Pending | |
| SC-001 | FR-001 to FR-003, on Linux, macOS and Windows | Pending | |
| SC-002 | FR-006, on Linux, macOS and Windows | Pending | |
| SC-003 | FR-009 | Pending | |
| SC-004 | FR-011 to FR-015, on Linux, macOS and Windows | Pending | |
| SC-005 | FR-018 in the hosted Simulator tests. On the Mac: deferred to #57 (TD01), which needs a signed Mac host | Pending | |
| SC-006 | Each pilot's report after it adopts `v0.4.0` | Pending: in the pilots' repositories | |

## Revisions

### Revision 1: the runner's own reasons (2026-12-30, found while making the tasks)

**Status**: Accepted by the maintainer on 2026-12-30, as proposed.

The runner refuses some steps itself, with a fixed reason and SQLite's `SQLITE_MISUSE` code: a step that changes
`application_id`, mentions `PRAGMA` or another forbidden statement, ends its own transaction, or whose text can't be
read, and a connection with `journal_mode` OFF ([`runner.rs`](../../crates/kafkade-store/src/runner.rs), `refusal`).
Today the reason travels inside `rusqlite::Error`, which this feature removes (D3).

- **Change**: `SqliteFailure` also carries an optional `&'static str` reason, set only by the runner's own refusals
  and shown in its `Display` and `Debug` after the category, such as "other (21): a step ended its own transaction".
  A reason is always fixed text in this crate, never SQL or anything read from a library. `SqliteFailure::reason()`
  returns it. [contracts/store.md](contracts/store.md) gains the method.
- **Alternative**: drop the reasons (the app sees only "other (21)", and a developer loses why their step was
  refused); or a `StoreError::StepRefused { at, reason }` variant (clearer, but one more variant for apps to match).

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Plan | Accepted by the maintainer, with the vault format wording in [contracts/format.md](contracts/format.md). The checks that need a signed device build are deferred to #57 (TD01). Implementation isn't authorized by this |
| 2026-12-30 | Revision 1 | Accepted by the maintainer: `SqliteFailure` keeps a fixed reason for the runner's own refusals |
| 2026-12-30 | Implementation | Authorized by the maintainer, who ran `/speckit-implement` |
