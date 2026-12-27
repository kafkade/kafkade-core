# Implementation Plan: A migration runner in kafkade-store

**Branch**: `003-store-migration-runner` (no Git branch; agents don't branch) | **Date**: 2026-12-26 | **Spec**:
[spec.md](spec.md)

**Status**: Accepted. Nothing here works yet.

## Summary

Build the first part of `kafkade-store`: a small runner that applies an app's numbered SQL migrations in order, one
all-or-nothing step at a time. It records progress in SQLite's own header (`user_version` for the step reached,
`application_id` for the set), so it needs no extra table. Release it as `v0.1.0` (D1). Then toku, and after it fond,
each under its own short spec (D4): move to the common licence, install the release, replace `refinery`, carry over
existing test libraries once (D3), add a fingerprint test (D2), and move to `rusqlite` 0.44.

## Technical Context

**Language/Version**: Rust, edition 2024. Oldest supported Rust 1.91 (rook's; toku needs 1.92, `rusqlite` 0.44 needs
1.89).

**Primary Dependencies**: `rusqlite` 0.44 only, with no SQLite build feature chosen by the runner. Nothing else at run
time.

**Storage**: an SQLite or SQLCipher database the app has already opened and unlocked.

**Testing**: `cargo test` on bundled SQLite, and again on bundled SQLCipher with an encrypted database (P4).

**Target Platform**: wherever the apps build: macOS, iOS, Linux and Windows. No platform code.

**Project Type**: a Rust library in a new Cargo workspace in this repository.

**Performance Goals**: none beyond the apps' own; a step costs one transaction and two header reads.

**Constraints**: no file creation, no keys, no logs, no app names (FR-011, FR-012, FR-014). AGPL-3.0-only. Not
published to crates.io; apps install from the tag.

**Scale/Scope**: about 300 lines plus tests in kafkade-core; four migration sets (fond 10 and 3 steps, toku 27 and 10).
Every set is numbered 1 to N with no gaps or repeats, checked on 2026-12-26.

No item needs clarification. The details are in [research.md](research.md).

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | The runner knows steps and numbers. Set names, SQL, carrying over and when to migrate stay in each app | Pass |
| Code earns its place: two apps and protects data | fond and toku now, and every app later, as the maintainer decided. It guards against running the wrong migrations or running one twice | Pass |
| Rust decides, Swift carries | Rust only. No Swift, UniFFI or C | Pass |
| `kafkade-crypt` has no file, network or platform access | Not touched | Pass |
| Don't invent cryptography | No cryptography. The fingerprints are plain checksums for catching mistakes, and are described that way | Pass |
| Never fall back to plaintext, or create, reset or replace a library | The runner never creates files or handles keys, and refuses rather than repairs. Carrying over only adds a mark | Pass |
| No telemetry; no contents in errors | No logging. Errors name the set, step and step name only | Pass |
| Saved formats need a spec and approval first | The header use is recorded in this spec. It isn't part of the [vault format](../../docs/vault-format.md), which doesn't change. Test vectors include refusals | Pass |
| No unfixed weakness written publicly | None involved | Pass |
| Test data is made up | Tests build their own tiny schemas | Pass |
| Checks | Adds the Rust job and makes **CI Pass** require it. The job name `CI Pass` stays | Pass |
| Git | The maintainer commits, releases and opens every pull request, including in fond and toku | Pass |

Re-checked after the design below: still passes.

## Project Structure

### Documentation (this feature)

```text
specs/003-store-migration-runner/
├── spec.md
├── plan.md              # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── runner.md        # the Rust interface and its refusals
│   └── app-adoption.md  # what fond and toku change
├── checklists/requirements.md
└── tasks.md             # made by /speckit-tasks after approval
```

### Source code

```text
Cargo.toml                    # workspace; [workspace.package] version, edition, licence, rust-version
Cargo.lock
rust-toolchain.toml           # stable, with rustfmt and clippy
crates/kafkade-store/
├── Cargo.toml                # depends on rusqlite 0.44; feature sqlcipher-tests for the encrypted run
├── src/
│   ├── lib.rs                # public interface from contracts/runner.md
│   ├── set.rs                # Migration, MigrationSet, check, fingerprints
│   ├── runner.rs             # progress, migrate, migrate_to, adopt
│   └── error.rs              # StoreError
└── tests/
    └── runner.rs             # every state and refusal, on plain and encrypted databases
.github/workflows/ci.yml      # new rust job; CI Pass needs it
security/affected.json        # the v0.1.0 entry, fixes nothing
docs/conventions.md           # layout: the workspace exists
CHANGELOG.md                  # Unreleased: the runner
```

**Structure Decision**: one workspace at the top, so the release tool finds the version, with `kafkade-store` as its
only member. The other crates join in their own phases.

## Order of work

1. **kafkade-core**: the workspace, the runner and its tests, the Rust CI job. The maintainer merges.
2. **Release**: `release prepare minor` from the workspace version 0.0.2 gives 0.1.0. Add its affected-versions entry,
   merge, then `release tag --push`. The version check starts by itself.
3. **toku**, under its own spec (D4): licence, then dependencies, then migration sets, carrying over, library check,
   tests and the `AGENTS.md` rule ([contracts/app-adoption.md](contracts/app-adoption.md)).
4. **fond**, the same way, including the vault's own history table.
5. **Afterwards**: update [spec 002](../002-binding-sqlite-proofs/spec.md)'s D3 and research, since nothing then blocks
   0.44. Lift the roadmap's pause on fond and toku when SC-002 to SC-005 hold.

## Planning decisions

The spec's decisions D1 to D4 are settled. These are smaller choices made while planning, each with a recommendation.
The maintainer accepted A for each on 2026-12-26.

### P1: How a set's name becomes its mark

- **A (recommended)**: a 32-bit FNV-1a checksum of the name, with 0 replaced by 1. Twelve lines, no dependency, the
  same everywhere.
- **B**: the app chooses the number itself. Simpler, but two apps could pick the same one, and the number means
  nothing when read.
- **Status**: Decided by the maintainer on 2026-12-26: **A. A 32-bit FNV-1a checksum of the name**

### P2: How an app lists its migrations

- **A (recommended)**: an explicit list in code, each entry with `include_str!` for the existing SQL file. Easy to read
  in review, no build step.
- **B**: a macro that reads a folder at build time, like `refinery`. Less typing, more machinery to trust.
- **Status**: Decided by the maintainer on 2026-12-26: **A. An explicit list in code**

### P3: The fingerprint for D2

- **A (recommended)**: a 64-bit FNV-1a checksum of each step's SQL exactly as written. Catches any edit, including
  spacing.
- **B**: SHA-256 through a hashing library. Stronger than needed for catching mistakes, and adds a dependency.
- **Status**: Decided by the maintainer on 2026-12-26: **A. A 64-bit FNV-1a checksum**

### P4: Testing on encrypted databases

- **A (recommended)**: the CI job runs the tests twice, once on bundled SQLite and once on bundled SQLCipher, using a
  test-only feature. Proves FR-011 on what fond and toku ship.
- **B**: plain SQLite only. Faster, but FR-011 goes unproven.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Tests on plain SQLite and on SQLCipher**

## Complexity Tracking

No rule is broken, so nothing needs justifying.

## Architecture decisions

- None. The choice of the runner over `refinery` is already recorded in
  [design](../../docs/design.md#why-include-migrations) and the roadmap's Settled table.

## Data, security, and recovery design

- **Migrations and compatibility**: fond and toku stop writing `refinery`'s history tables. Their steps, numbers and
  tables don't change. Carrying over (D3) marks an existing test library with the step `refinery` recorded and drops
  `refinery`'s table in one transaction. No vault format changes.
- **Failure and interruption handling**: each step and its progress commit together. A crash, a failed step or a full
  disk leaves the previous step's state, and the next open runs the step again. A refused database is left untouched.
- **Security boundaries**: the runner gets an open connection and nothing else. It never sees a key, path or contents,
  and its errors carry only names and numbers.
- **Unchanged guarantees**: no app creates, resets or replaces a library because of the runner. Apps that don't use it
  yet are unaffected. The version check and the release flow stay the same.

## Verification

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test -p kafkade-store` (empty and behind databases reach the last step, in order) | Pending | |
| FR-002 | `cargo test -p kafkade-store` (failing step leaves the previous state) | Pending | |
| FR-003 | `cargo test -p kafkade-store` (progress readable from the header; no table added) | Pending | |
| FR-004 | `cargo test -p kafkade-store` (ahead database refused and unchanged) | Pending | |
| FR-005 | `cargo test -p kafkade-store` (another set's file refused) | Pending | |
| FR-006 | `cargo test -p kafkade-store` (gap, repeat, step 0, first step 2, empty name refused) | Pending | |
| FR-007 | `cargo test -p kafkade-store` (`progress` changes nothing, even read-only) | Pending | |
| FR-008 | `cargo test -p kafkade-store` (`migrate_to` stops at the step; refuses going back) | Pending | |
| FR-009 | `cargo test -p kafkade-store` (two connections, each step once) | Pending | |
| FR-010 | `cargo test -p kafkade-store` (error text names set and step, no row values) | Pending | |
| FR-011 | `cargo test -p kafkade-store --features sqlcipher-tests` | Passed locally | 41 tests pass on SQLCipher with an encrypted file, 2026-12-26; `cipher_version` proves the engine; a different key can't read the file. CI not yet run |
| FR-012 | Review: no file-opening calls in `crates/kafkade-store/src` | Passed | Searched `src` for `std::fs`, `File`, `Path`, `Connection::open`, `OpenOptions`, `PRAGMA key`, `println`, `eprintln`, `log::` and `tracing`: none, 2026-12-26 |
| FR-013 | Each app's fingerprint test fails after a one-character edit to a released step | Pending | |
| FR-014 | Review: no app names in `crates/kafkade-store` | Passed | Searched the crate for the eight app names, case-insensitive: none, 2026-12-26 |
| FR-015 | Each app's tests with every set on the runner | Pending | |
| FR-016 | `cargo tree -i rusqlite` and `cargo tree -i refinery` in fond and toku | Pending | |
| FR-017 | Each app's test: a library built by `refinery` carries over and keeps its tables | Pending | |
| FR-018 | toku's `AGENTS.md` names the runner | Pending | |
| FR-019 | fond's and toku's required checks on their pull requests | Pending | |
| FR-020 | `release tag --push` for `v0.1.0`; `npm run check:affected` | Pending | |
| FR-021 | The pull request shows the Rust job, and **CI Pass** waits for it | Pending | |
| FR-022 | Each app's `LICENSE` and `Cargo.toml` before its adoption change merges | Pending | |
| FR-023 | Each app's `Cargo.toml` points to the `v0.1.0` tag; its source allow-list names only kafkade-core | Pending | |
| SC-001 | Both `cargo test` runs above | Pending | |
| SC-002 | Same as FR-019 | Pending | |
| SC-003 | `cargo tree -i rusqlite` in all seven active apps shows 0.44 | Pending | |
| SC-004 | `cargo tree -i refinery` in all seven active apps finds nothing | Pending | |
| SC-005 | `version-check run` shows fond and toku on `v0.1.0`, nothing unknown | Pending | |
| SC-006 | The roadmap's pause on fond and toku is lifted | Partly: toku lifted | The maintainer lifted toku's pause on 2026-12-26, after toku#350 and toku#351 merged. fond's pause stays |

## Revisions

- **Recorded at the maintainer's request on 2026-12-26: fond's own file mark.** fond already writes its own
  `application_id`, which the runner would read as another set's mark. fond's spec decides it inside fond (its D5,
  option A): fond clears its own mark before `adopt`, and the runner's set mark replaces it. The runner and
  [contracts/runner.md](contracts/runner.md) don't change. Section 4 of
  [contracts/app-adoption.md](contracts/app-adoption.md) and tasks T009, T014 and T039 say so. fond rejected letting
  `adopt` accept a known older mark (B) and letting each set choose its mark (C), because both change the runner
  before `v0.1.0` and hold up toku, and P1 already chose a mark derived from the set's name.
- **Proposed while building, and approved by the maintainer on 2026-12-26.** An independent review of the build plan
  and code (GPT-6.3 Astra) found gaps that changed the design without changing any decision:
  - `adopt` joins the app's transaction when there is one, so fond and toku can drop `refinery`'s table in the same
    transaction, as [app-adoption.md](contracts/app-adoption.md) section 4 requires. **Decided by the maintainer on
    2026-12-26** through toku's spec 003, P1 (option A: "kafkade-core's `adopt` works inside the caller's transaction").
  - A new error, `NotAdoptable { reason }`, for `adopt` on an empty or already marked file or a step outside the set.
    The contract had no error with that meaning.
  - `StoreError` is `#[non_exhaustive]`, so a later release can add an error without breaking apps.
  - A step's statements are checked before they run, because SQLite accepts a `COMMIT` inside a step (R3's correction).
    A step may not use transaction control, `ATTACH`, `DETACH`, `VACUUM` or `PRAGMA`, and `check` refuses SQL
    containing NUL. None of fond's or toku's migrations uses any of these.
  - `migrate`, `migrate_to` and `adopt` refuse a connection whose journal is off, because a failed step couldn't be
    undone.
  - The runner always gives back the app's lock wait, and apps with their own busy handler use a timeout instead.
  - Apps migrate right after opening, before creating temporary tables, which would take a step's changes.
  - Header values are written as signed numbers; SQLite stores an unsigned one above `i32::MAX` as 0, and most set
    names give such a mark.
  [contracts/runner.md](contracts/runner.md) and [data-model.md](data-model.md) describe the result.
- **Fresh-eyes review on 2026-12-26** (Gemini 4 Neon, after the merge): no blocking issues. It found that the `PRAGMA`
  check refused names with non-ASCII characters such as `cafépragma`, which SQLite allows, and asked for a test that a
  failing `adopt` leaves the caller's transaction open. Both fixed, with tests.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Plan | Accepted by the maintainer, with P1 to P4 as recorded above. Tasks and implementation aren't authorized by this |
| 2026-12-26 | Change to the plan | The revisions made while building, listed under Revisions, approved by the maintainer |
