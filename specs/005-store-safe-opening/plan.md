# Implementation Plan: Safe opening of an encrypted library in kafkade-store

**Branch**: `005-store-safe-opening` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

**Status**: Implemented on 2026-12-27, with Revision 1, and released as `v0.2.0` on 2026-12-27 (GitHub release, immutable).
Revision 2, for Windows, was released as `v0.2.1` on 2026-12-28 (#36; the **Store on Windows** job passed). Whether
the format's row L15 notes it is #41.

## Summary

Add safe opening to `kafkade-store`, beside its migration runner. `create` and `open` are separate. Before touching a
file, they refuse unless SQLCipher is linked, at least 4.21.0, and using the provider the app names (D2). `open`
checks read-only first. It applies the raw key through SQLCipher's key call rather than SQL text, reads page 1, and
compares the key check through `kafkade-crypt`. It then answers with the format's table, or opens for writing. Files
are compared before and after every failed open. A journal is repaired only when the app allows it and the key check
matches (D4). Creating builds the database under a temporary name and links it into place, then writes the key check
in one step. The first task writes the key check's name (D1) and the refusal rows L1 to L18 (D3) into the vault
format. The package is released with `kafkade-crypt` as `v0.2.0` (spec 004 D3).

## Technical Context

**Language/Version**: Rust, edition 2024; oldest supported Rust 1.91, as for the rest of the workspace.

**Primary Dependencies**: `rusqlite` 0.44 (unchanged, no SQLite build feature of its own); `kafkade-crypt` (this
workspace) for `DatabaseKey`, `AppId` and `KeyCheck`; `zeroize` 1.9. Tests: `rusqlite` with `bundled` or
`bundled-sqlcipher-vendored-openssl`, `sha2`, and temporary folders the tests make with the standard library
([research R10](research.md#r10-dependencies)).

**Storage**: SQLCipher 4 files on the device, and the 53-byte key check beside them
([data model](data-model.md#the-librarys-files)).

**Testing**: `cargo test` on the plain build and with `sqlcipher-tests`; one test per refusal row; interruption tests
inside the crate (R8); an end-to-end test with `kafkade-crypt` and the runner.

**Target Platform**: where the apps build: macOS, iOS, Linux, and later Android and Windows. CI runs Linux. Not the
web: `kafkade-store` has never built for it.

**Project Type**: a Rust library, an existing member of this workspace.

**Performance Goals**: an open reads one page and the key check, plus a hash of each library file in tests only. No
whole-file check at open (P3).

**Constraints**: the only `unsafe` code is the key call, in one module (P1). No app names. No key, path or content in
any error. No file created by `open`. No library created, reset, replaced or deleted because of a result. AGPL-3.0-only,
not on crates.io yet.

**Scale/Scope**: about 700 lines of Rust plus about 900 lines of tests; two paragraphs and one table in the format.

Every unknown is answered in [research.md](research.md). Two behaviours are marked **verify first** there (R3, R6),
and the first code tasks test them before anything relies on them.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | The package opens and reports. When to create, what to tell the person, the journal mode and whether to allow a repair stay in the app | Pass |
| Code earns its place: two apps and protects data | Every encrypting app opens a library; six of seven do it today, each differently | Pass |
| Rust decides, Swift carries | Rust only. It calls SQLCipher's existing C function through `rusqlite`'s own bindings and adds no binding of its own. No Swift, UniFFI or C in this repository | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged: the files are handled in `kafkade-store` | Pass |
| Don't invent cryptography | SQLCipher's encryption and the format's key check; nothing new | Pass |
| Never fall back to plaintext, or create, reset or replace a library | Unencrypted and empty files are refused; no result creates, resets, replaces or deletes; files are compared before and after every failed open (SC-002, SC-003) | Pass |
| No telemetry; no secrets in logs or errors | No output. Errors carry a result, an I/O kind or a SQLite code only (SC-006) | Pass |
| Saved formats need a spec and approval first | The key check's name and the refusal rows are approved (D1, D3); their wording goes into the format first, for the maintainer to read | Pass |
| Test vectors, including ones that must be refused | Rows L1 to L18, each a test with the exact result (D3); the key check's bytes already have vectors from two programs | Pass |
| No unfixed weakness written publicly | The evidence table describes what each app does, not a weakness to exploit | Pass |
| Test data is made up | Made-up keys, app ids and libraries in temporary folders | Pass |
| Checks | Runs in the existing Rust job, plain and with `sqlcipher-tests`. No new job; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |
| The workspace forbids `unsafe` | Not met as written: the key call needs it. See [Complexity Tracking](#complexity-tracking) and P1 | Justified |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/005-store-safe-opening/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── store.md             # the Rust interface and its errors
│   └── refusal-rows.md      # the format additions, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                # key check's name; "Local library" refusal rows L1 to L18 (first task)
crates/kafkade-store/
├── Cargo.toml                      # kafkade-crypt, zeroize; features `sqlcipher`, `sqlcipher-tests`; own lints (P1)
├── src/
│   ├── lib.rs                      # deny(unsafe_code); re-exports; crate docs gain opening
│   ├── engine.rs                   # SQLCipher present, version, provider (R2)
│   ├── key.rs                      # the only unsafe code: sqlite3_key_v2 (R1, P1, P2)
│   ├── files.rs                    # the library's files, snapshots, plain-header sniff, atomic writes (R5 to R7)
│   ├── open.rs                     # open: read-only check, key check table, repair, writable connection
│   ├── create.rs                   # create, with a test-only stop after each step (R6, R8)
│   ├── outcome.rs                  # Opened, KeyCheckState, OpenError
│   ├── error.rs, runner.rs, set.rs # the runner, unchanged
└── tests/
    ├── refusals.rs                 # one test per row L1 to L18 (SC-001, SC-002)
    ├── plain_build.rs              # without SQLCipher: everything refused, folder empty (SC-004)
    ├── lifecycle.rs                # SC-007
    ├── secrecy.rs                  # SC-006
    └── (the runner's existing tests)
CHANGELOG.md                        # Unreleased: safe opening
docs/design.md, AGENTS.md, README   # say that safe opening exists
```

**Structure Decision**: Safe opening goes into the existing `kafkade-store` crate, as the
[design](../../docs/design.md#rust-packages) places it, beside the runner it hands the connection to. No new crate.

## Order of work

1. The format: add the key check's name and rows L1 to L18 to `docs/vault-format.md`, worded as in
   [contracts/refusal-rows.md](contracts/refusal-rows.md). Stop for the maintainer to read it.
2. Verify first (R3, R6): tests that pin down SQLite's read-only behaviour with each journal mode, and the statement
   that writes page 1. If R3's side files can't be handled safely, stop and ask.
3. Cargo features, lints, `engine.rs` and `key.rs`; L1 to L3 and the plain build.
4. `files.rs`, then `open.rs`: L4 to L11 and L15.
5. Repair: L12 to L14.
6. `create.rs` and its interruption tests: L16 and SC-005.
7. `repair_key_check`: L17, L18 and User Story 4.
8. Lifecycle and secrecy tests; documentation and the changelog. No release: the maintainer cuts `v0.2.0` with
   `kafkade-crypt` (spec 004 D3).

## Planning decisions

The spec's D1 to D4 are settled. These are smaller choices made while planning, each with a recommendation.

### P1: Where the one `unsafe` call lives

Giving SQLCipher the key without SQL text (FR-003) needs two `unsafe` calls: `Connection::handle` and
`sqlite3_key_v2`. The workspace forbids `unsafe` everywhere, and `forbid` can't be lifted for one module.

- **A (recommended)**: `kafkade-store` sets its own lint to `deny`, and only `key.rs` allows `unsafe`: one function,
  two calls, each with a comment saying why it is sound, and reviewed. `kafkade-crypt` keeps `forbid`.
- **B**: a separate small crate holding only that function, with `unsafe` allowed there and `forbid` kept in
  `kafkade-store`. The same code, plus one more crate to release and keep in step.
- **C**: `PRAGMA key` as SQL text, no `unsafe`. Breaks FR-003 and the design, so the spec would change first.
- **Status**: Decided by the maintainer on 2026-12-27: **A. `kafkade-store` denies `unsafe`, and only `key.rs` allows it**

### P2: How an app turns on key support

The key call exists only when SQLite is built as SQLCipher. Referring to it in every build would stop plain builds,
such as kento's or this crate's plain tests, from linking.

- **A (recommended)**: a `sqlcipher` feature on `kafkade-store`. An app turns it on alongside its own SQLCipher build.
  Without it, `create` and `open` refuse at run time and touch nothing (L1). Turned on without a SQLCipher build, the
  app fails to compile, which is loud and early.
- **B**: no feature; `kafkade-store` turns on `rusqlite`'s SQLCipher build itself. Then it decides how every app
  builds SQLite, which spec 003 left to each app, and kento would get SQLCipher whether it wants it or not.
- **Status**: Decided by the maintainer on 2026-12-27: **A. A `sqlcipher` feature on `kafkade-store`, turned on by the app**

### P3: How much of the file opening checks

- **A (recommended)**: page 1 only, as the design says ("read a page to prove it works"). A changed later page shows
  up as a database error when the app reads it. Opening stays fast whatever the library's size.
- **B**: SQLCipher's check of every page on each open. It catches damage anywhere before use, but takes time in
  proportion to the library, on every launch.
- **C**: A, plus a separate call an app may run when it chooses, such as before a backup. Can follow later without
  changing A.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Page 1 only**

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| `unsafe` code in `kafkade-store`, which the workspace forbids | SQLCipher's key call is a C function; `rusqlite` offers no safe wrapper, and FR-003 rules out SQL text | `PRAGMA key` puts the key through the SQL parser, against the design and FR-003 (P1 option C) |

## Architecture decisions

- None in this repository. The format additions are the spec's D1 and D3, approved; their wording goes into the vault
  format in the first task.

## Data, security, and recovery design

- **Migrations and compatibility**: no new byte layout. The key check's name and the refusal rows are added to the
  format at version 0. No app has real data, so nothing migrates, and no unencrypted database is converted. The
  migration runner is unchanged and runs on the connection `open` returns.
- **Failure and interruption handling**:
  - **Engine checks** happen on an in-memory connection, before the path is touched.
  - **The read-only check** creates nothing. It compares every library file's size and hash before and after, and
    removes only side files it made itself (R3).
  - **Creating** appears in one step through a hard link. A key check missing after an interruption is the table's
    "needs repair" case (R6).
  - **The key check** is replaced by an atomic rename (R7).
  - **A repair** is SQLite's own recovery, and runs only when the app allows it and the key check matches (D4).
- **Security boundaries**:
  - **The key** enters as `kafkade-crypt`'s wiping `DatabaseKey`. Its raw-key text lives in wiping memory only for
    the key call.
  - **`unsafe`** is limited to that call (P1).
  - **The provider and minimum version** are checked before the first read.
  - **Errors** carry no path, key or content.
  - **The key check** reveals nothing about the key.
- **Unchanged guarantees**: the runner's behaviour, errors and tests; `kafkade-crypt`'s code, dependencies, web build
  and vectors; every app (adoption is the pilots' work).

## Verification

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `--test refusals`: L4 leaves the folder as it was; review: no `SQLITE_OPEN_CREATE` outside `create.rs` | Passed | `l4_no_database_is_not_found_and_nothing_is_created`; review: `SQLITE_OPEN_CREATE` only in `create.rs`, 2026-12-27 |
| FR-002 | `--test refusals` L1 to L3; `--test plain_build` | Passed | `l3_another_provider_is_refused_before_any_file_is_touched`, `plain_build.rs` (L1), `engine::tests::l2_…`; the checks run on an in-memory connection, 2026-12-27 |
| FR-003 | Review of `key.rs`: the key reaches `sqlite3_key_v2` only, in wiping memory; search for `PRAGMA key` in `crates/kafkade-store/src` finds nothing | Passed | Review: `key.rs` passes the raw-key text, built in `Zeroizing` memory, to `sqlite3_key_v2`; no `PRAGMA key` in `crates/kafkade-store/src`, 2026-12-27 |
| FR-004 | Review: no setting changes SQLCipher's defaults; `--test refusals` L5, L6 | Passed | Review: no setting changes SQLCipher's defaults; `l5_…`, `l6_…` refuse empty and unencrypted files, 2026-12-27 |
| FR-005 | `--test secrecy` | Passed | `--test secrecy`: 3 tests, including two that prove the check catches a leak, 2026-12-27 |
| FR-006 | `--test refusals` (hashes before and after for every row except L13); review: no `remove_file` on the database, a journal or `.kchk` | Passed | Every refusal test compares snapshots; review: `remove_file` only on `.creating-*` and `.kchk.tmp-*` names, 2026-12-27 |
| FR-007 | Search of `crates/kafkade-store` for the eight app names; review of the interface against [contracts/store.md](contracts/store.md) | Passed | No app names in `crates/kafkade-store` (case-insensitive search); interface as in contracts/store.md, with `Library` defined in `outcome.rs`, 2026-12-27 |
| FR-008 | `--test refusals` L16, once for each of the five files | Passed | `l16_creating_where_anything_of_a_library_exists_is_refused`, for each of the five files, 2026-12-27 |
| FR-009 | `--test lifecycle`: a new library's key check matches | Passed | `a_new_library_is_encrypted_empty_and_matches_its_key_check`; `lifecycle`, 2026-12-27 |
| FR-010 | `--lib create::interrupted` | Passed | `--lib create::interrupted`, stopped after each of five steps, 2026-12-27 |
| FR-011 | `--test refusals` L7 to L9, L12, L15 compare hashes and leftover files | Passed | `refusals`: every non-opening row compares hashes and leftover files; `readonly_probe` pins the read-only modes (plan Revision 1), 2026-12-27 |
| FR-012 | `--test refusals` L4, L7 to L11 | Passed | `l4`, `l7` to `l11`, 2026-12-27 |
| FR-013 | Review of `open.rs`: the writable connection is made only after the read-only check returns "opens" | Passed | Review of `open.rs`: `open_writable` runs only after `read_only_check` returns, 2026-12-27 |
| FR-014 | `--test refusals` L5, L6 | Passed | `l5`, `l6`, 2026-12-27 |
| FR-015 | `--test refusals` L15 | Passed | `l15`, in both journal modes, 2026-12-27 |
| FR-016 | `--test refusals` L12, with a rollback journal and, if it can be made, a write-ahead log | Passed | `l12`, with a hot rollback journal and a log without its index, 2026-12-27 |
| FR-017 | `--test refusals` L13, L14 | Passed | `l13`, `l14`, 2026-12-27 |
| FR-018 | `--test refusals` L17, L18; `--test lifecycle` | Passed | `l17`, `l18`, `a_key_check_is_repaired_only_with_the_key_that_opens_the_library`, `lifecycle`, 2026-12-27 |
| FR-019 | `--lib files::key_check_write` interrupted before and after the rename | Passed | `--lib files::tests::key_check_write`, stopped before and after the rename, 2026-12-27 |
| FR-020 | Review: every row in the format's "Local library" table has a test named after it | Passed | Every row L1 to L18 in the format has a test named `l<N>_…` (T027), 2026-12-27 |
| FR-021 | The Rust job runs `cargo test --locked` and `--features sqlcipher-tests`; **CI Pass** needs it | Passed | Pull request #31: **CI Pass** succeeded, with clippy and tests on both builds, 2026-12-27 |
| FR-022 | At the joint release: `npm run check:affected` and the changelog | Passed | `security/affected.json` entry for 0.2.0, `npm run check:affected` passed, changelog section `[0.2.0]`; released as `v0.2.0` on 2026-12-27 (GitHub release, immutable) |
| SC-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` | Passed | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals`: 19 passed, 2026-12-27 |
| SC-002 | The same: every row hashes every file before and after | Passed | The same run: snapshots before and after in every non-opening case, 2026-12-27 |
| SC-003 | Review: `create` and `repair_key_check` are the only writers of a database or `.kchk`; no deletion of either | Passed | Review: only `create` and `repair_key_check` write a database or `.kchk`; nothing deletes either, 2026-12-27 |
| SC-004 | `cargo test --locked -p kafkade-store --test plain_build` | Passed | `cargo test --locked -p kafkade-store --test plain_build`: 2 passed, folder left empty, 2026-12-27 |
| SC-005 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create::interrupted` | Passed | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create::interrupted`: passed, 2026-12-27 |
| SC-006 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test secrecy` | Passed | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test secrecy`: 3 passed, 2026-12-27 |
| SC-007 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test lifecycle` | Passed | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test lifecycle`: `a_library_lives_its_whole_life` passed, 2026-12-27 |
| SC-008 | The pull request's CI run, with **CI Pass**; the `v0.2.0` release | Passed | Pull request #31's **CI Pass** succeeded; released as `v0.2.0` on 2026-12-27 (GitHub release, immutable) |

## Revisions

### Revision 1: how the read-only check reads (2026-12-27, from T006)

**Status**: Accepted by the maintainer on 2026-12-27 ("accept revision and continue"). Research R3, the data model
and the contract are updated to match.

T006 found that research R3's read-only check can't check a write-ahead-log library that was closed cleanly, the
most common case, without leaving files behind ([research R3](research.md#r3-checking-read-only-without-changing-any-file),
"Verified"). The proposal chooses the read-only mode from the files that are there, before opening:

| Files beside the database | How the check reads | Why |
| --- | --- | --- |
| No `-journal` and no `-wal` | `immutable=1`: no locks, no journal, no side files | Nothing can be pending, so the database file alone is the whole library. Verified: opens with nothing changed, and a wrong key gives `SQLITE_NOTADB` |
| A `-journal` | Plain read-only | A hot journal gives `SQLITE_READONLY_ROLLBACK` (needs repair) with nothing changed; a journal that isn't hot reads normally |
| A `-wal` | Read-only with `readonly_shm=1` | A usable index reads the log's frames with nothing changed; without one, `SQLITE_CANTOPEN` (needs repair) with nothing changed |

- **What it costs**: `immutable=1` ignores locks. If another app process starts writing between the check of the
  files and the read of page 1, that one open could report "doesn't open" for a library that is fine, or read page 1
  as it was. It never changes a file, and the writable open that follows takes locks normally, so a busy library is
  still reported as busy there. Another process writing at that moment means the app runs twice, as with an
  extension.
- **What changes in the documents**: research R3's decision, the data model's "What opening decides" (`SQLITE_CANTOPEN`
  in the `-wal` case means "needs repair"), and the contract's note on `NeedsRepair`. No change to the spec, the
  format, the refusal rows or the tasks.
- **Alternatives**: removing the side files a plain read-only open leaves behind (they include a 32 KiB `-shm` that
  another connection may be using, so it can't be done safely); skipping the read-only check for write-ahead-log
  libraries (against the design's "check read-only first"); asking apps to use rollback journals (takes the journal
  mode away from the app).

### Revision 2: a log without its index, on Windows (2026-12-28, from the Store on Windows CI job)

**Status**: Accepted by the maintainer on 2026-12-28 (option A, narrowed to Windows as A1 after row L15's test
failed on macOS). Research R3 and the data model are updated to match.

The first run of the store's tests on Windows found that Revision 1's `-wal` row doesn't hold there. With
`readonly_shm=1` and no `-shm`, SQLite's Windows code creates an empty `-shm` and reads the library, where Unix
refuses with `SQLITE_CANTOPEN` ([research R3](research.md#r3-checking-read-only-without-changing-any-file), "Verified
on Windows"). The check would leave a new file behind, which every refusal row forbids.

- **Change**: on Windows, when a `-wal` is there and no `-shm`, the read-only check answers "needs repair" before
  SQLite opens anything. That is the answer SQLite gives on Unix, where nothing changes: there SQLite takes the
  file lock first, so row L15 stays exact. Rows L12 to L14 cover the change on Windows. `readonly_probe` pins each
  system's own behaviour.
- **What it costs, on Windows only**: a connection in exclusive locking mode keeps the log's index in memory, so a
  library it holds has a `-wal` and no `-shm` and is reported as "needs repair" instead of busy (row L15, pinned in
  its test). Nothing changes; with repair allowed, the writable open still reports busy. SQLite deletes the `-shm`
  and then the `-wal` when the last writer closes cleanly; if another process does that while the check runs, the
  check may answer "needs repair" for a library that is fine, and opening again succeeds. If the `-shm` goes between
  the check of the files and SQLite's open, an empty `-shm` could still be left, which SQLite ignores or reuses later.
- **What changes in the documents**: research R3 and the data model's "What opening decides". No change to the
  spec, the format or the contract. The refusal rows' wording stays; on Windows, L15's test pins "needs repair" for
  a holder in exclusive locking mode, as above.
- **Alternatives**: the same check on every system (row L15 fails: an exclusive-mode holder looks like a log without
  its index); asking SQLite's lock check first through `xCheckReservedLock` (exact everywhere, but a second `unsafe`
  block, against P1); accepting the new `-shm` on Windows as an exception to "changes nothing" (weakens what apps
  rely on); testing the read-only modes only on Unix (ships the difference).

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | P1 to P3 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-27 | Plan | Accepted by the maintainer, with P1 to P3 as recorded above. Implementation isn't authorized by this |
| 2026-12-27 | Revision 1 | Accepted by the maintainer: the read-only check chooses its mode from the files present |
| 2026-12-28 | Revision 2 | Accepted by the maintainer (option A, then A1): on Windows, a `-wal` without a `-shm` needs repair, decided before SQLite opens anything |
| 2026-12-30 | Contract note | Decided by the maintainer (#41, option A): the format contract's local library rows say how L15 behaves on Windows; wording only |
