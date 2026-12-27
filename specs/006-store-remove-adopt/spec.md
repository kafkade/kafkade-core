# Feature Specification: Remove `adopt` from kafkade-store's migration runner

**Feature Branch**: `006-store-remove-adopt`

**Created**: 2026-12-27

**Status**: Implemented on 2026-12-27, and released as `v0.2.0` on 2026-12-27 (GitHub release, immutable)

**Input**: User description: "#21: remove `adopt` from kafkade-store's migration runner, before the `v0.2.0` release
(#22), so one breaking release carries it together with `kafkade-crypt` and safe opening."

Built on 2026-12-27; see the [plan](plan.md#verification). A requirement that rests on a decision names it, such as (D1).

Words used here:

- **Migration runner**: the part of `kafkade-store` that applies an app's numbered migrations, released in 0.1.0
  ([spec 003](../003-store-migration-runner/spec.md)).
- **`adopt`**: the runner's call that marks an unmarked database with tables as already at a step, without running any
  step. It existed so fond and toku could carry over test libraries made with `refinery`
  ([spec 003](../003-store-migration-runner/spec.md#d3-libraries-made-with-refinery-before-the-change), D3).
- **Mark**: the runner's record, in the database's own header, of which migration set a file belongs to.

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that use the runner, and the maintainer who keeps the shared interface small.

### User Story 1 - The runner no longer offers a way to mark a database it didn't migrate (Priority: P1)

The maintainer reversed spec 003's D3 on 2026-12-26: no app holds real-world data, so nothing needs carrying over, and
fond and toku removed their carry-over code. `adopt` is now unused, and it is the one call that writes a mark without
running the steps behind it. It goes, together with its error, before the next release.

**Why this priority**: An unused call that skips migrations is risk with no benefit, and removing it later would take a
second breaking release.

**Independent Test**: Build the crate and its tests without `adopt`, and run every runner test.

**Acceptance Scenarios**:

1. **Given** the next release, **When** an app looks for `adopt` or its error, **Then** neither exists.
2. **Given** an unmarked database that already has tables, **When** an app migrates it, **Then** it is refused as
   before, with the same error, and nothing in the file changes.
3. **Given** any other database, **When** an app migrates it, **Then** the runner behaves exactly as in 0.1.0.

---

### User Story 2 - The documents say so (Priority: P2)

Readers of the crate's documentation, the changelog and spec 003 find that `adopt` is gone, why, and what an unmarked
database with tables now means.

**Why this priority**: Apps adopt the next release from its notes; a removed call has to be named there.

**Independent Test**: Search the repository's documents for `adopt` and read each remaining mention.

**Acceptance Scenarios**:

1. **Given** the changelog, **When** the next release is cut, **Then** a "Removed" entry names `adopt` and its error,
   and says no app used them.
2. **Given** spec 003's documents, **When** they mention `adopt`, **Then** they point to this spec as where it was
   removed, without rewriting what was decided then.

### Edge Cases

- **An app built against 0.1.0 that calls `adopt`**. None does: toku and fond, the only apps on the runner, were
  checked on their main branches on 2026-12-27. Any later caller fails to compile, which is loud and early.
- **An unmarked database with tables**, such as one from before an app used the runner. It is refused with the error it
  has always had. Without `adopt`, the app's way forward is its own: no app has real data, so it starts a new library.
- **An app matching on the runner's errors**. Its matches already need a catch-all arm, because the error type is
  marked as one that may grow, so removing one variant breaks only code that names it.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The runner MUST NOT offer `adopt`, or any other way to mark a database without applying its steps (D1).
- **FR-002**: The error that only `adopt` returned MUST be removed (D1).
- **FR-003**: An unmarked database with tables MUST still be refused with the same error as in 0.1.0, changing nothing.
  Its description MUST no longer suggest `adopt`.
- **FR-004**: Every other behaviour of the runner MUST stay as in 0.1.0: its results, errors, refusals, locking and
  transactions. Every existing runner test that doesn't use `adopt` MUST pass unchanged.
- **FR-005**: Tests that exercised `adopt` MUST be removed. In tests that also check other calls, only the `adopt` lines
  go, so every check of `migrate`, `migrate_to` and `progress` stays.
- **FR-006**: The crate's documentation and the changelog's Unreleased section MUST say that `adopt` was removed. Spec
  003's documents MUST point to this spec where they describe `adopt`.
- **FR-007**: It MUST ship in the `v0.2.0` release with `kafkade-crypt` and safe opening (#22).

### Key Entities

- **Migration set**: an app's named list of numbered steps; unchanged.
- **Mark and progress**: the set's mark and the last step applied, in the database header; written only by migrating.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A search of the crate's source and public interface finds no `adopt` and no error that only it returned.
- **SC-002**: 100% of the runner tests that don't use `adopt` pass unchanged, on plain SQLite and on SQLCipher.
- **SC-003**: Migrating an unmarked database with tables gives the same error as in 0.1.0, and the file is byte-for-byte
  unchanged.
- **SC-004**: toku and fond still build against this repository's `main` with no change, checked once before the
  release.
- **SC-005**: The changelog's Unreleased section names the removal, and the repository's checks pass under **CI Pass**.

## Assumptions

- No app holds real-world data, so no library needs carrying over ([roadmap](../../docs/roadmap.md)).
- toku and fond are the only apps using the runner, and neither calls `adopt` (checked on their main branches on
  2026-12-27).
- Before 1.0, removing a public call raises the middle number ([conventions](../../docs/conventions.md#releases)), which
  `v0.2.0` already does.
- The runner's mark and header layout don't change, so files made with 0.1.0 keep working.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys) by keeping the first encrypting release's interface to what
  apps use.
- **Issue**: #21, before #22, in the order of work in #26.
- **Related ADRs**: None in this repository. Spec 003's [D3](../003-store-migration-runner/spec.md) and its
  [revisions](../003-store-migration-runner/plan.md#revisions).

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-27.

| Surface | Current behavior | Source |
| --- | --- | --- |
| `kafkade-store` runner | `MigrationSet::adopt` marks an unmarked database with tables as at a step, in the caller's transaction or its own | `crates/kafkade-store/src/runner.rs` |
| Its error | `StoreError::NotAdoptable { reason }`, returned only by `adopt` | `crates/kafkade-store/src/error.rs` |
| An unmarked database with tables | `migrate` refuses with `StoreError::UnmarkedNotEmpty`, whose description suggests `adopt` | `runner.rs`, `error.rs` |
| Tests | Three tests exercise `adopt`. Three others also call it, beside `migrate`, to check that it refuses a connection without a journal, a read-only connection and a badly numbered set | `crates/kafkade-store/tests/runner.rs` |
| toku | Uses `Migration`, `MigrationSet` and `StoreError`; never `adopt`, `NotAdoptable` or `UnmarkedNotEmpty` | toku `crates/toku-db/src/database.rs`, `src/error.rs` |
| fond | The same | fond `crates/fond-store/src/db.rs`, `src/error.rs` |
| Other apps | Don't use `kafkade-store` yet | Their `Cargo.toml` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. The mark and the header layout stay as in 0.1.0; nothing is migrated.
- **Encryption, keys, and secrets**: Unchanged. The runner never sees a key.
- **Interruption and recovery**: Unchanged. Each step is still one transaction. One fewer way to write a mark.
- **Privacy**: Unchanged. Errors still carry only set names, steps and numbers.

## Out of scope

- Any other change to the runner, its errors or its tests.
- A replacement for carrying over: no app has data to carry over.
- The `v0.2.0` release itself (#22).
- Changes in toku or fond: neither needs one.

## Decisions

### D1: Remove now, or deprecate first

- **Options**:
  - **A: remove `adopt` and its error in `v0.2.0`.** One breaking release, which `v0.2.0` already is. No app calls
    either.
  - **B: mark them deprecated in `v0.2.0` and remove them in a later release.** Gives an app a warning first, but no app
    needs one, and the removal would then need a second breaking release.
- **Recommendation**: **A**. Before 1.0 the middle number already allows it, no app is affected, and it is what #21 and
  #22 planned.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Remove `adopt` and its error in `v0.2.0`**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | D1 decided by the maintainer: A |
| 2026-12-27 | Spec | Accepted by the maintainer, with D1 as recorded above. Planning and implementation aren't authorized by this |
