# Implementation Plan: Fix the pilots' shared cases M1 to M5 in the store and the Keychain

**Branch**: `011-pilot-fixes-store-keychain` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/011-pilot-fixes-store-keychain/spec.md`

**Status**: Accepted on 2026-12-30, with the format wording in [contracts/format.md](contracts/format.md), and the
device checks deferred to #57 (TD01). Implemented on 2026-12-30 (#58), and released as `v0.4.0` on 2026-12-31 (#62)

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
| FR-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` (L29: a hot journal at each standing, classified from `opened.header`) | Pass | `l29_opening_with_repair_reports_the_header_the_rollback_restored`: six standings classified from `opened.header` |
| FR-002 | The same, L14 with a missing, non-matching and newer key check: nothing rolled back | Pass | `l29_without_a_matching_key_check_nothing_is_rolled_back` (missing, other, newer key check): `NeedsRepair`, snapshot unchanged |
| FR-003 | The same, L29: the refused library's header and schema through SQLite equal its last commit; `repaired` is true | Pass | L29 test: after the drop the journal is gone, and header, schema and notes read through SQLite equal the last commit; `repaired` is true |
| FR-004 | Review: no new `unsafe`, `#![deny(unsafe_code)]` outside the key module unchanged; no page read outside SQLite | Pass | Review: `#![deny(unsafe_code)]` and the key module unchanged; the header is read through SQLite in `open_writable`'s read transaction |
| FR-005 | [contracts/format.md](contracts/format.md) in `docs/vault-format.md`, approved before code | Pass | `docs/vault-format.md`: the lease's file, "Opening after a rollback", rows L29 to L36, as accepted (T001) |
| FR-006 | `cargo test --locked -p kafkade-store --test runner` (L31: a child process holds the write lock; `migrate`, `migrate_to`, `progress`) | Pass | `tests/runner.rs` L31 tests (write lock: `Busy { at: None }`; a reader at the commit: `Busy { at: Some(step 2) }`; `progress`), per Revision 2; `busy_and_locked_are_busy_and_nothing_else_is` |
| FR-007 | `cargo test --locked -p kafkade-store --test create`: a busy migration during creating is `CreateError::Migration(StoreError::Busy { .. })`, nothing published | Pass | `create.rs` `a_busy_migration_stays_busy_and_its_message_names_the_stage_only`; `create.rs` passes the runner's error through |
| FR-008 | `tests/runner.rs`: each `ErrorCategory` from a made-up failure (read-only file, damaged page, full disk where the system allows it) | Pass | `outcome.rs` category tests over research R4's table; `tests/runner.rs` constraint (`Other`), damaged (`Damaged`), read-only file and moved library (`ReadOnly`) |
| FR-009 | `cargo test --locked -p kafkade-store --test secrecy`: `Display` and `Debug` of every new error hold no made-up path, key, SQL or content | Pass | `tests/secrecy.rs` `no_runner_or_creating_error_shows_sql_a_path_or_the_key`; `outcome.rs` `the_text_is_the_category_and_the_code_only` |
| FR-010 | The existing runner tests, unchanged in meaning | Pass | The existing runner tests pass with the new fields |
| FR-011 | `cargo test --locked -p kafkade-store --test lease` (L32, L33) | Pass | `tests/lease.rs` L32 and L33, with a child process and within the process |
| FR-012 | The same: waits end within their limit; zero tries once | Pass | `tests/lease.rs`: each `Busy` after at least the 200 ms wait and within 2 s more; `a_zero_wait_tries_once` under 50 ms |
| FR-013 | The same: L34, a killed child releases the lease | Pass | `l34_a_killed_holder_leaves_the_lease_free` |
| FR-014 | The same: L35, `inspect` and `create` beside the lease's file; nothing removes it | Pass | `l35_the_lease_s_file_changes_nothing_inspecting_reports`, `l35_creating_beside_the_lease_s_file_keeps_it` |
| FR-015 | The same: a fresh folder; L36, a missing folder is refused and nothing is created | Pass | `fr015_a_fresh_folder_gets_only_the_empty_lease_file`, `l36_a_missing_folder_is_refused_and_nothing_is_created` |
| FR-016 | Review and `tests/lease.rs`: no key parameter; works beside a library it can't read | Pass | `Lease::exclusive` and `shared` take only the path and a wait; `lease.rs` opens only the lease's file; `a_wait_too_large_for_the_clock_doesnt_panic` |
| FR-017 | `docs/conventions.md`, `docs/design.md` and the crate docs say when to hold the lease which way | Pass | `docs/conventions.md` "Using a release", `docs/design.md` "Safe opening", crate docs "Lease" and the launch example |
| FR-018 | Hosted Simulator tests: an item of each `FaceID` and `Availability` exists with no prompt; a missing one is missing | Pass | Hosted `itemsExistAndListWithoutAPromptAndListedNamesDelete` (2 availabilities x 3 Face ID settings) on iPhone 17, iOS 26.5; `existsMapsEachStatus` |
| FR-019 | The same: `list` returns exactly the saved names under its group, none of another group's | Pass | The same hosted test: `list` returns exactly the saved names, sorted, and only the other group's under it; `listMapsEachStatusAndNeverComesBackShort`. A locked device: deferred to #57 |
| FR-020 | The same: deleting each listed name empties the list; another service's and group's items remain | Pass | The same hosted test: deleting each listed name with any availability empties the list; other services' and groups' items stay |
| FR-021 | `swift test`: the double's `exists`, `list` and `failNext…`; `KeychainConformance` passes for the double and, hosted, for `SystemKeychain` | Pass | `swift test` (18 passed): the double's `exists`, `list`, `failNext…`; `KeychainConformance` passes for the double and, hosted, for `SystemKeychain` |
| FR-022 | Review: no Swift code maps a Keychain result to a library decision | Pass | Review: `exists` and `list` return what the Keychain said; no Swift code decides about a library |
| FR-023 | `CHANGELOG.md` Unreleased and "Using a release" updated; the release pull request adds `security/affected.json` | Pass | `CHANGELOG.md` and "Using a release" (moving from 0.3.x) updated; released as `v0.4.0` (#62) on 2026-12-31, with its changelog section and a `security/affected.json` entry listing no fixes; `npm run check:affected` passed |
| SC-001 | FR-001 to FR-003, on Linux, macOS and Windows | Pass | FR-001 to FR-003 on macOS; Linux and Windows in CI's Rust and Store on Windows jobs, which passed on `main` after #58 (run 52909035455) |
| SC-002 | FR-006, on Linux, macOS and Windows | Pass | FR-006 on macOS, both builds; CI runs Linux (both builds) and Windows (SQLCipher) |
| SC-003 | FR-009 | Pass | FR-009 |
| SC-004 | FR-011 to FR-015, on Linux, macOS and Windows | Pass | FR-011 to FR-015 on macOS, both builds; Windows (including `the_file_cant_be_removed_while_held`) in CI's Store on Windows job, which passed on `main` after #58 (run 52909035455) |
| SC-005 | FR-018 in the hosted Simulator tests. On the Mac: deferred to #57 (TD01), which needs a signed Mac host | Pass in the Simulator; Mac deferred to #57 | Hosted tests on iPhone 17, iOS 26.5: 12 passed, Face ID items exist with no prompt |
| SC-006 | Each pilot's report after it adopts `v0.4.0` | Pass, with kora's two recorded exceptions | All three moved to `v0.4.0` and posted their reports on #25: rook (kafkade/rook#177, [report](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289088845)) dropped its busy-code matching, its 0.3-second busy retry and its Debug Keychain queries; ldgr (kafkade/ldgr#479, [report](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289089292)) dropped `.create.lock`, `.open.lock` and its Keychain queries and maps failures by category; kora (kafkade/kora#135, [report](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289089578)) takes the lease and its Keychain stores answer `exists` and `list`. Each passed its shared checks C1 to C4 in its pull request. Exceptions, both kora's own choices: it keeps its own lock, which guards launch before a library's path is known (kora spec 008 D1), and it reads `SqliteFailure::code()` rather than `category()` to keep its messages as they were (kora spec 008 R2) |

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

### Revision 2: which busy names a step (2026-12-30, found in T012)

**Status**: Accepted by the maintainer on 2026-12-30.

The runner takes the write lock before it reads which step is next (`apply_up_to`), so a busy result while taking
that lock can't name a step without reading the header unlocked, which could be stale.

- **Change**: busy while taking the write lock, before any step started, is `StoreError::Busy { at: None }`, and the
  library is unchanged. Busy while running or committing a step, such as when a reader holds the library at the
  step's commit, is `Busy { at: Some(step) }`, and the library is as after the step before. Research R3, the data
  model, [contracts/store.md](contracts/store.md) and T012 follow. Spec FR-006 is unchanged: it asks for the step only
  when busy happens during one.
- **Alternative**: name the step read without the lock (it may be stale).

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Plan | Accepted by the maintainer, with the vault format wording in [contracts/format.md](contracts/format.md). The checks that need a signed device build are deferred to #57 (TD01). Implementation isn't authorized by this |
| 2026-12-30 | Revision 1 | Accepted by the maintainer: `SqliteFailure` keeps a fixed reason for the runner's own refusals |
| 2026-12-30 | Implementation | Authorized by the maintainer, who ran `/speckit-implement` |
| 2026-12-30 | Revision 2 | Accepted by the maintainer: busy while taking the write lock names no step |
