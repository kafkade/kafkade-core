# Implementation Plan: Keep SQLite's temporary storage in memory in kafkade-store

**Branch**: `009-store-temp-memory` | **Date**: 2026-12-28 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/009-store-temp-memory/spec.md`

**Status**: Accepted on 2026-12-28, with P1 decided as A. Implemented on 2026-12-28, and released as `v0.2.2` on
2026-12-29 (GitHub release, immutable)

## Summary

`kafkade-store` asks every connection it opens to a library to keep temporary storage in memory, reads that back, and
refuses database code whose built-in setting is "always files" or unknown (spec D1, option C). SQLite has one function
that decides between memory and a file, and every kind of temporary storage asks it
([research R1](research.md#r1-where-sqlite-decides-between-memory-and-a-file)). A connection's own report can't prove
the answer, because the built-in setting can override it (R2), so the built-in setting is read from SQLite's compile
options (R3). Both new refusals are one new kind of unsafe database code, `UnsafeEngine::TemporaryFiles`, rows L19 and
L20 in the vault format. The migration runner stays as it is (D2). The first task puts the two rows into the format,
for the maintainer to read.

## Technical Context

**Language/Version**: Rust, edition 2024; oldest supported Rust 1.91, as for the rest of the workspace.

**Primary Dependencies**: unchanged: `rusqlite` 0.44 with no SQLite build feature of its own, `kafkade-crypt`,
`zeroize`. Tests: `rusqlite` with `bundled` or `bundled-sqlcipher-vendored-openssl`, as today.

**Storage**: unchanged. No file or format changes; the format gains two refusal rows.

**Testing**: `cargo test` on the plain build and with `sqlcipher-tests`. L19 and L20 are unit tests of two decision
functions with every value research names (R6); the SQLCipher build adds a test that every library `create` and `open`
return keeps temporary storage in memory.

**Target Platform**: where the apps build: macOS, iOS, Linux, Windows, and later Android. CI runs Linux and Windows.

**Project Type**: a Rust library, an existing member of this workspace.

**Performance Goals**: two pragma reads and one pragma write per connection; nothing measurable.

**Constraints**: no new `unsafe` code; the key module stays the only one. No new dependency. No path, key or content in
any error. No change to rows L1 to L18's results, or to the runner.

**Scale/Scope**: about 60 lines of Rust and 120 of tests; two rows and a sentence in the format; documentation.

Every unknown is answered in [research.md](research.md). Nothing is left to verify first: R1 to R4 were checked on both
builds before this plan.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | A safety rule for every library, like the existing engine checks. No app names | Pass |
| Code earns its place: two apps and protects data | Every encrypting app opens a library through it, and it keeps content off the disk | Pass |
| Rust decides, Swift carries | Rust only, through `rusqlite`'s pragmas. No bindings, no Swift | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged | Pass |
| Don't invent cryptography | None: it keeps data inside SQLCipher's encryption, as Zetetic advises | Pass |
| Never fall back to plaintext, or create, reset or replace a library | A refusal never returns a connection; `open` changes nothing and `create` leaves nothing (L20) | Pass |
| No telemetry; no secrets in logs or errors | No output. The new result names the result only | Pass |
| Saved formats need a spec and approval first | No saved byte changes. The two rows go into the format first, worded in [contracts/refusal-rows.md](contracts/refusal-rows.md), for the maintainer to read | Pass |
| Test vectors, including ones that must be refused | Each new row is a test with the exact result | Pass |
| No unfixed weakness written publicly | It concerns `kafkade-core` itself, already public in #38; no app's weakness is described | Pass |
| Test data is made up | Made-up keys and libraries in temporary folders | Pass |
| Checks | Runs in the existing Rust jobs, plain and with `sqlcipher-tests`, on Linux and Windows. No new job; **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/009-store-temp-memory/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── store.md             # the new UnsafeEngine kind and what the connection guarantees
│   └── refusal-rows.md      # the format additions, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                 # rows L19 and L20, and one sentence in "Local library" (first task)
docs/design.md                       # one line in "Safe opening" (FR-010)
crates/kafkade-store/
├── src/
│   ├── engine.rs                    # built-in setting and set-and-read-back, their decision functions, L19 and L20 unit tests
│   ├── open.rs                      # prove(): set memory before the key
│   ├── create.rs                    # make(): set memory before the key
│   ├── outcome.rs                   # UnsafeEngine::TemporaryFiles, its message; docs on Library and into_connection
│   └── lib.rs                       # crate docs: what the connection guarantees
└── tests/
    └── refusals.rs                  # every library from create and open keeps temporary storage in memory (SC-001)
crates/kafkade-testkit/README.md     # "What the checks can't show" says kafkade-store now keeps it in memory
CHANGELOG.md                         # Unreleased
```

**Structure Decision**: all in the existing `kafkade-store` crate, beside the engine checks it extends. No new crate,
module or dependency.

## Order of work

1. The format: add rows L19 and L20 and the sentence to `docs/vault-format.md`, worded as in
   [contracts/refusal-rows.md](contracts/refusal-rows.md). Stop for the maintainer to read it.
2. `outcome.rs`: the new kind and its message.
3. `engine.rs`: the two decision functions and their L19 and L20 tests; then the checks in `engine::check`, after L1 to
   L3.
4. `open.rs` and `create.rs`: set memory on every library connection before the key.
5. The SQLCipher test that every library keeps temporary storage in memory; both builds and Windows CI.
6. Documentation: crate docs, `Library`, design, testkit README; the changelog and `security/affected.json` per P1.
   No release: the maintainer cuts it (research R8).

## Planning decisions

The spec's D1 and D2 are settled. This is a smaller choice made while planning, with a recommendation.

### P1: Does the release record a fixed security problem?

`security/affected.json` lists, for each release, the problems it fixes, which feed the private version check.

- **Options**:
  - **A: No problem.** The release entry lists no fixes. With `rusqlite`'s bundled SQLCipher, every released version
    already keeps temporary storage in memory unless the app asks for files; this makes it certain.
  - **B: A new problem.** Record one, fixed in this release, so the version check flags apps on 0.2.1 and earlier.
- **Recommendation**: **A**. No known app's build or code writes temporary files today, and the pilots keep
  temporary storage in memory until they adopt the release (#38). B would flag every app for a risk none has.
- **Status**: Decided by the maintainer on 2026-12-28: **A. No problem; the release entry lists no fixes**

## Complexity Tracking

None: no rule in the Constitution Check is broken.

## Architecture decisions

- None. The choice is the spec's D1, and the format's rows record it.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: no saved data changes. Apps keep their code: `UnsafeEngine` is `#[non_exhaustive]`,
  and the only build refused anew is one whose temporary storage is always a file, which no known app uses (R8).
- **Failure and interruption handling**: the new checks run on the in-memory connection before any file is touched, or
  on a fresh library connection before its key. `open` then returns the refusal with every file unchanged, as spec
  005 requires; `create` removes its temporary database, as it already does when `make` fails, so nothing is left at
  the path. An interruption here is no different from one before spec 005's checks.
- **Security boundaries**: no key or content crosses anything new. Temporary storage, which SQLCipher doesn't encrypt,
  stays in the process's memory.
- **Unchanged guarantees**: rows L1 to L18 and their results, the order of spec 005's checks after this one, the
  runner (D2), the `unsafe` boundary, and that no result creates, resets, replaces or deletes a library.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test --locked -p kafkade-store --lib engine` (L19 test: `TEMP_STORE=0`) | Pass | `cargo test --locked -p kafkade-store --lib engine`: `l19_code_that_cant_keep_temporary_storage_in_memory_is_refused` passed in both builds |
| FR-002 | The same (L19 test: no options, no `TEMP_STORE`, two, unknown values) | Pass | The same test: no options, no `TEMP_STORE=`, two, `4`, empty, `x` and `22` refused; `1`, `2`, `3` pass |
| FR-003 | Not applicable: D1 is option C | — | spec D1 |
| FR-004 | Review of `open::prove` and `create::make`; `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals temporary_storage` | Pass | `open::prove` and `create::make` call `engine::keep_temporary_storage_in_memory` first; `temporary_storage_stays_in_memory_on_every_library` passed |
| FR-005 | `cargo test --locked -p kafkade-store --lib engine` (L20 test: no row, 0, 1) | Pass | `l20_a_setting_that_didnt_hold_is_refused` passed in both builds |
| FR-006 | The L19 and L20 tests compare `UnsafeEngine::TemporaryFiles` exactly; review: its message is fixed text, with no path, key or content | Pass | Both tests return `UnsafeEngine::TemporaryFiles`; its message is the fixed text "the database code could keep temporary storage in unencrypted files" |
| FR-007 | Review: every new error returns before a connection is handed over; `create`'s existing cleanup on `make` failing | Pass | Reviewed (T012): every `prove` error is `Probe::Failed`, returned before a connection is handed over; `create` removes its temporary database when `make` fails |
| FR-008 | Rows L19 and L20 in `docs/vault-format.md`, approved by the maintainer; their tests in both builds | Pass | L19 and L20 in `docs/vault-format.md`, accepted by the maintainer on 2026-12-28 (T002); tested in both builds |
| FR-009 | Crate docs, `Library` and `into_connection` say what [contracts/store.md](contracts/store.md) lists | Pass | Crate docs, `create`, `open`, `Library` and `into_connection`; `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps` passed |
| FR-010 | `docs/design.md` "Safe opening" has the line | Pass | `docs/design.md` "Safe opening" has the line |
| FR-011 | Not applicable: D2 is option A | — | spec D2 |
| FR-012 | `CHANGELOG.md` Unreleased entry; `security/affected.json` at release, per P1 | Pass | Released as `v0.2.2` (#47) with its changelog section and a `security/affected.json` entry listing no fixes, 2026-12-29 |
| SC-001 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals temporary_storage` | Pass | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals temporary_storage` passed: create, open, a repairing open for both journals, and `into_connection` |
| SC-002 | `cargo test --locked -p kafkade-store` and `cargo test --locked -p kafkade-store --features sqlcipher-tests` | Pass | `cargo test --locked` (workspace) and `cargo test --locked -p kafkade-store --features sqlcipher-tests` passed |
| SC-003 | L19 and L20 run in `engine::check` before any file. L20 on a library connection can't fail with the bundled build (research R6), so it is shown by review of `open`'s and `create`'s refusal paths (task T012), not by a test | Pass | L19 and L20 in `engine::check` run before any file; library-connection L20 by review (T012) |
| SC-004 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test shared_checks`; then in each pilot | Blocked: needs each pilot's own repository | `shared_checks` passed here (#46). `v0.2.2` is released; the pilots (kafkade/kora#82, kafkade/rook#151, kafkade/ldgr#455) haven't moved to it yet |
| SC-005 | Read `cargo doc --locked -p kafkade-store --no-deps` for `create`, `open` and `Library` | Pass | Read in `cargo doc` output for `create`, `open`, `Library` and `into_connection` |
| Checks | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`, plain and with `sqlcipher-tests`; `cargo +1.91 check --locked`; `npm run lint:markdown`; CI including Windows | Pass | Local checks passed on 2026-12-28. Pull request #46's CI succeeded in every job, including **Rust**, **Store on Windows**, **Vectors** and **CI Pass**, 2026-12-29; #47's did too |

## Revisions

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-28 | Plan | Accepted by the maintainer, with P1 decided as A as recommended ("yes go ahead with the edits", answering the analysis that asked to accept the plan and decide P1). Implementation isn't authorized by this |
