# Implementation Plan: Inspect a library read-only, and create one that appears only when migrated

**Branch**: `010-store-inspect-create` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/010-store-inspect-create/spec.md`

**Status**: Accepted on 2026-12-29, with P1 decided as A and P2 as B (Revision 1)

## Summary

`kafkade-store` gains `inspect`, which reports what is at a library's path without changing any file, and `create`
changes to take the app's migration set and creation step, running the migrations on the temporary database before it
appears at the path (spec D1). Inspecting reads in a way that never writes: a `readonly_shm` read when a log is
present, as opening does; otherwise a `nolock` read-only probe that only tells rollback from write-ahead-log format,
followed by a locked read for a rollback-format library or an immutable one for a write-ahead-log library
([research R1, R2](research.md)). Opening's read-only check uses the same steps when a journal is present without a
log, so it no longer creates files there (FR-022, row L27; P2). A hot journal is reported as needing repair, with its reason, and no header values
(spec D3; R3 found no safe in-memory rollback). `create`'s new `CreateError` says whether the library was published and
whether its key check was written (R6); the key check stays after publishing (D4). The library's file names and
leftover prefixes become public (R8), and the format gains them, the two calls, the key reuse rule (D2) and rows L21 to
L27. The first task puts that text into the format, for the maintainer to read.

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
docs/vault-format.md                 # local library: names, creating, inspecting, key reuse; rows L21 to L27 (first task)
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
    └── refusals.rs (L27), lifecycle.rs, secrecy.rs, shared_checks.rs, plain_build.rs   # move to the new create
crates/kafkade-testkit/
├── tests/example_app.rs             # moves to the new create
└── README.md                        # C3: creating's steps include the migrations
CHANGELOG.md                         # Unreleased: Added, Changed (breaking)
```

**Structure Decision**: all in the existing `kafkade-store` crate. One new module, `inspect.rs`, beside `open.rs`,
whose checks it shares. No new crate or dependency.

## Order of work

1. **The format**: add the text and rows L21 to L27 to `docs/vault-format.md`, worded as in
   [contracts/refusal-rows.md](contracts/refusal-rows.md). Stop for the maintainer to read it.
2. **Pin SQLite's behaviour**: R1 and R2 as kept tests in `tests/readonly_probe.rs`; run them in Windows CI before
   step 4 relies on them. If Windows differs, stop and propose a revision.
3. **Names**: `LibraryPaths`, the prefixes and `Leftover` in `files.rs`; the crate's own code moves to them.
4. **Inspecting and opening**: the shared read of R1 in `files.rs` and `open.rs`; `open`'s read-only check uses it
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
| FR-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test inspect` (L21: every state, snapshot before and after) | Pending | |
| FR-002 | The same: `present` exact in each state, each kind of leftover | Pending | |
| FR-003 | The same: key check absent, matching, not matching, unreadable, newer | Pending | |
| FR-004 | The same: header values, journal format, and `standing` for each row of the [data model](data-model.md#inspection) | Pending | |
| FR-005 | The same (L22): hot journal, log without index, zeroed index; reason exact, no header | Pending | |
| FR-006 | The same: wrong key, a flipped bit with a matching key check, and no key check | Pending | |
| FR-007 | `cargo test --locked -p kafkade-store --test plain_build`: `inspect` refused as unsafe database code | Pending | |
| FR-008 | Review: every new message is fixed text with no path, key or content | Pending | |
| FR-009 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test create`: the library returned is at the step | Pending | |
| FR-010 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create` (L23, L24: real kill at every point) | Pending | |
| FR-011 | The same: the next `create` after each stop succeeds and leaves only the library's files | Pending | |
| FR-012 | The same: a stop between the link and the key check opens with `NeedsRepair` | Pending | |
| FR-013 | The same: simulated failure at each stage returns the stage of R6; L25 reports the step | Pending | |
| FR-014 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals` (L1 to L3, L16, L19 on the new `create`) | Pending | |
| FR-015 | Review of `inspect.rs` and `create.rs`: no write in `inspect`; `create` removes only leftover names | Pending | |
| FR-016 | `cargo doc` shows `LibraryPaths`, `CREATING`, `WRITING_KEY_CHECK`; the format lists them | Pending | |
| FR-017 | The format and crate docs state the rule of [contracts/refusal-rows.md](contracts/refusal-rows.md) | Pending | |
| FR-018 | Rows L21 to L26 in `docs/vault-format.md`, approved by the maintainer; their tests in both builds | Pending | |
| FR-019 | `expect_points` in the interruption test lists every point, including the runner's for each step | Pending | |
| FR-020 | `docs/design.md` and `docs/conventions.md` have the text | Pending | |
| FR-021 | `CHANGELOG.md` Unreleased entry; `security/affected.json` at release, per P1 | Pending | |
| FR-022 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib open` and `--test refusals` (L27: stopped before the writable open, and refused with a wrong key; every file as it was); rows L1 to L20 unchanged | Pending | |
| SC-001 | FR-001's test, in each build and in Windows CI | Pending | |
| SC-002 | FR-010's test | Pending | |
| SC-003 | FR-013's test | Pending | |
| SC-004 | In kora, once it resumes on the release (kafkade/kora#82) | Pending | |
| SC-005 | `cargo test --locked -p kafkade-store` and `cargo test --locked -p kafkade-store --features sqlcipher-tests` | Pending | |
| SC-006 | Read the format and `cargo doc` for `inspect`: every `Database` state and `present` has a next step | Pending | |
| Checks | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `sqlcipher-tests`; `cargo +1.91 check --locked`; `npm run lint:markdown`; CI including Windows | Pending | |

## Revisions

### Revision 1 (2026-12-29): fix opening's stray-journal case here

With the plan's acceptance, the maintainer chose P2 option B, so the spec gained FR-022 and row L27, and `open`'s
read-only check moves onto inspecting's read when a journal is present without a log.

Checking that change found that a `nolock` read, in another process from a writer part way through a rollback-journal
write, reads past it without any error ([research R1](research.md#r1-how-to-read-a-library-without-changing-any-file)).
So the probe now only tells the formats apart; a rollback-format library is then read with locks, which reports busy,
and a write-ahead-log library with no log is read immutable. The research, the contract's `RepairReason`, the refusal
rows and the quickstart changed to match.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Plan | Accepted by the maintainer, with P1 decided as A as recommended and P2 as B ("accept the plan with your recommendation for P1, but I would like to fix it in this spec since this one is a breaking change either way"). Implementation isn't authorized by this |
