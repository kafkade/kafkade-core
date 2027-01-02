# Feature Specification: Let an app write its first rows before a new library appears

**Feature Branch**: `014-store-create-first-rows`

**Created**: 2027-01-01

**Status**: Accepted on 2027-01-01, with D1 to D3 as recommended. Implemented on 2027-01-02 (#76), and released as
`v0.4.2` on 2027-01-02 (#80, GitHub release, immutable)

**Input**: User description: "#71"

A requirement that rests on a decision names it, such as (D1). The [vault format](../../docs/vault-format.md#local-library)
is the contract: this spec links to it and doesn't restate it. Where they disagree, it wins and this spec is wrong. The
change to its "Creating" text and rows goes there first, with the maintainer's approval (FR-010).

Words used here:

- **`kafkade-store`**: the shared Rust package for storage. Its `create` builds and migrates a new library under a
  temporary name, and only then puts it at its path, in one step ([spec 010](../010-store-inspect-create/spec.md)).
- **Publishing**: that one step, after which the library is at its path. A library at its path has always reached the
  creation step the app named (vault format, "Creating").
- **First rows**: rows an app needs in a new library before it can use it at all, such as brega's device identity and
  its interim vault key and header, or ldgr's vault name and remembered revision. They aren't schema, so they aren't
  migrations.
- **App step**: what the app runs, once, to write its first rows into the new library.
- **The gap** ([#71](https://github.com/kafkade/kafkade-core/issues/71)): today an app writes its first rows after
  `create` returns, in its own transaction. A stop between the library appearing and that transaction committing
  leaves a library the store calls complete that lacks the app's rows.

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call `kafkade-store`, and through them the person whose new library must either
be there whole or not be there, never half made in a way that looks damaged.

### User Story 1 - A new library appears only with the app's first rows in it (Priority: P1)

The person sets up an app for the first time. The app asks the store to create the library and gives it an app step
that writes its first rows. The library appears at its path only once those rows are committed in it; if anything
stops or fails before then, nothing is at the path, and the next launch simply creates again.

**Why this priority**: It closes the gap both apps that write first rows have today. brega records it as a known gap
(its spec 003, plan Revision 3) and refuses such a library as damaged; ldgr keeps its own marker file to tell an
unfinished creation from a damaged library. A library that looks damaged on first launch is the worst first
impression, and telling the two apart is what each app otherwise repeats.

**Independent Test**: With made-up keys and a made-up migration set, create with an app step that writes known rows,
stopping the process at every point of creating, including inside the app step; after each stop, the path holds no
library, or a library with every first row.

**Acceptance Scenarios**:

1. **Given** an empty path, **When** the app creates with an app step that writes its first rows, **Then** the library
   at the path holds those rows the first time it is opened.
2. **Given** a creation stopped at any point before the library appears, including inside the app step, **When** the
   app inspects the path, **Then** none of the library's files is there, only leftovers, which the next creation
   removes.
3. **Given** a creation stopped after the library appears, **When** the app opens it, **Then** it holds every first
   row.

---

### User Story 2 - An app step that fails leaves nothing (Priority: P1)

The app step fails: the app can't mint its device identity, or one of its rows breaks a constraint. The store reports
the app's own failure back to it, and nothing appears at the path.

**Why this priority**: A failed app step must never leave a library without the rows, or the gap is back by another
route.

**Independent Test**: Create with an app step that returns a failure after writing some rows; the app gets its failure
unchanged, and the path holds no library files.

**Acceptance Scenarios**:

1. **Given** an app step that fails after writing some rows, **When** the app creates, **Then** it gets back the
   failure its step returned, and none of the library's files is at the path.
2. **Given** that failed creation, **When** the app creates again with a step that succeeds, **Then** the library
   appears with only the second step's rows.

---

### User Story 3 - The app step can't undo what the store promises (Priority: P2)

An app step is app code running on the store's connection. It must not be able to change what makes the library the
store's: which migration set it belongs to and how far it has migrated, where SQLite keeps temporary storage, or the
key it opens with. If it does, creating is refused and nothing appears. Its journal format SQLite itself keeps.

**Why this priority**: The store's guarantees about a library at its path (its set, its step, temporary storage in
memory) rest on those values; a step that changes them silently would publish a library the store would refuse to
open. It matters only if an app makes that mistake.

**Independent Test**: Create with app steps that each change one protected value; each creation is refused, with the
reason, and nothing appears at the path.

**Acceptance Scenarios**:

1. **Given** an app step that changes the library's migration marks or its key, or turns temporary storage to files, **When** the app creates, **Then** creating is refused and none of the library's files is at the path.
2. **Given** an app step that commits or rolls back the store's transaction itself, **When** the app creates, **Then**
   creating is refused and nothing appears.
3. **Given** an app step that tries to change the journal format, **When** the app creates, **Then** the library
   appears in the journal format the store gave it, with the step's rows.

---

### Edge Cases

- **No app step**: creating works exactly as today, and every existing row keeps its result (D3).
- **A step that writes nothing**: allowed; the library appears as it would without a step.
- **A step that runs long**: it holds only the temporary database, which nothing else can reach, so no other
  connection waits on it; a stop during it is a stop before publishing.
- **A step that needs secrets**, such as brega's vault key: it runs in the app's own process and code, on the store's
  connection; the store passes nothing in but the connection, and logs nothing.
- **A step that reads the migrated schema**: it sees the library at the creation step, as the app will after opening.
- **A Protected app's files beside the library**, such as ldgr's key header: an app step writes rows only. A file the
  app writes beside the library after it appears is still the app's to order, as ldgr does with its header last; this
  spec doesn't cover files.
- **The app's failure type**: the store returns the step's failure as the app made it, and keeps its own failures
  apart, so the app can tell "my step failed" from "the store couldn't create".

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `kafkade-store` MUST let an app give an app step when it creates a library, which the store runs once on
  the new library before publishing it (D1).
- **FR-002**: The app step MUST run after the library has been migrated to the creation step, and its writes MUST be
  committed before the library is published, so that whenever the library is at its path, every row the step wrote is
  in it (D2).
- **FR-003**: A stop at any point before publishing, including during the app step, MUST leave none of the library's
  files at the path, only leftovers the next creation removes.
- **FR-004**: If the app step fails, creating MUST return the step's failure to the app as the app made it, distinct
  from the store's own failures, and MUST leave none of the library's files at the path.
- **FR-005**: After the app step, and before publishing, the store MUST check that the library's migration marks, its
  temporary storage and its key are as the store left them, and MUST refuse to create, leaving nothing at
  the path, if any changed.
- **FR-006**: The app step MUST NOT be able to end the store's transaction itself; if it commits or rolls back, creating
  MUST be refused and nothing appears.
- **FR-007**: Creating without an app step MUST behave exactly as today, and rows L16 and L21 to L28 MUST keep their
  results (D3).
- **FR-008**: The store MUST pass the app step nothing but the connection to the new library, and MUST log nothing of
  what it writes; no failure the store reports MUST hold a path, SQL text or anything read from the library.
- **FR-009**: The interruption tests MUST stop creating at every point, including before and after the app step, and
  check the path holds either no library files or a library with every first row.
- **FR-010**: The vault format's "Creating" text MUST say that an app's first rows, when it gives them, are in the
  library whenever it is at its path, and MUST gain rows for creating with an app step, including ones that must be
  refused. The maintainer approves that text before any code.
- **FR-011**: The conventions MUST say how an app creates a library with its first rows, and that an app that used a
  marker of its own for this gap, such as ldgr, no longer needs one for its rows.
- **FR-012**: An app step's attempt to change the library's journal format MUST leave it as it was, with the library
  created with the step's rows; SQLite keeps the journal format inside a transaction, and a test MUST show it.

### Key Entities

- **App step**: the app's own code, run once on the new library's connection before it appears; it succeeds, or fails
  with the app's own failure.
- **Creation with first rows**: a path, a key, the app's id, the migration set and creation step, and the app step; the
  result is the library, or the store's failure, or the app step's failure.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Across a creation stopped at every one of its points, with an app step, no stop leaves a library at the
  path without every first row.
- **SC-002**: Every failing app step leaves none of the library's files at the path, and the app gets its own failure
  back unchanged.
- **SC-003**: Every app step that changes a value the store protects, or ends the store's transaction, is refused, and
  nothing appears at the path.
- **SC-004**: Every existing creating row (L16, L21 to L28) keeps its result, with and without an app step, in both
  builds and on Linux, macOS and Windows.
- **SC-005**: brega and ldgr each move their first rows into an app step when they adopt the release, and drop what
  they kept for the gap in their rows, recorded in their reports. A file an app writes beside the library, such as
  ldgr's key header, stays the app's to guard.

## Assumptions

- No app has real data, so nothing needs carrying over, and a library made before this release stays as it is.
- The app step runs on the store's connection to the temporary database, the one the migrations used, so it sees
  exactly the schema the creation step gives.
- Files beside a library, such as a Protected app's key header, stay out of scope; an app orders those itself.
- The release number is the maintainer's. With D3's recommendation the change adds to the interface and breaks
  nothing, so before 1.0 it raises the last number (conventions, "Releases").

## Traceability *(mandatory)*

- **Release requirements**: None in a release contract yet. Serves [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys)'s
  exit, that every active app encrypts by default through the shared code and passes the shared checks: brega's
  adoption (kafkade/brega#308, its spec 003) is where the gap showed.
- **Issue**: [#71](https://github.com/kafkade/kafkade-core/issues/71).
- **Related ADRs**: None. Specs [010](../010-store-inspect-create/spec.md) (creating, D3) and
  [013](../013-store-remove-library/spec.md) (removing, which option B of D1 would lean on).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Creating | Makes the database under a temporary name, migrates it to the creation step, closes and syncs it, then links it into place, then writes its key check | [`create.rs`](../../crates/kafkade-store/src/create.rs) `create` |
| The store's promise | A library at its path has always reached its creation step; nothing about the app's rows | [vault format, "Creating"](../../docs/vault-format.md#local-library), rows L23 to L25 |
| brega | After `create` returns, writes its device identity and interim vault key and header in one transaction; a stop before it commits leaves a library brega refuses as damaged | kafkade/brega `crates/brega-storage/src/library.rs` (`new_device`), its spec 003 plan Revision 3 |
| ldgr | After `create` returns, inserts its `vault_metadata` row and its remembered revision, then writes its key header file last; a `.create.pending` marker and `undo_creation` tell an unfinished creation from a damaged vault | kafkade/ldgr `crates/ldgr-ffi/src/vault.rs`, its pilot report S6 |
| rook, kora | After `create`, set only connection options; no first rows | kafkade/rook `crates/rook-db/src/lib.rs` (`prepare`), kafkade/kora `crates/kora-store/src/store.rs` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: No byte of any saved format changes. The vault format's "Creating" text and its
  rows change (FR-010), which needs the maintainer's approval first, with tests for the rows that must be refused. The
  app's first rows are the app's own, in its own tables.
- **Encryption, keys, and secrets**: The app step writes through the store's encrypted connection; the store passes it
  no key and reads nothing it writes. Nothing creates, resets or replaces a library because a key is missing.
- **Interruption and recovery**: A stop or failure before publishing, including in the app step, leaves only
  leftovers; after publishing, the library has every first row. Nothing new to recover.
- **Privacy**: No logs. The store's failures hold no path, SQL text or content; the app's own failure is the app's.

## Out of scope

- Files the app writes beside the library, such as a key header.
- Writing first rows into an existing library, or migrating rows; migrations stay schema.
- Sync, backups and the Phases 2 and 3 code brega's interim rows stand in for.
- #72's note on attaching databases, which is a separate conventions change.

## Decisions

### D1: How an app's first rows get into a new library

- **Options**:
  - **A: An app step in creating.** The store runs the app's step on the new library before publishing it, so the rows
    are there whenever the library is. One shared, tested path.
  - **B: A documented "ready" mark.** The app writes a mark in its last first row, and treats a library without it as an
    unfinished creation, which it removes with `remove` (spec 013) and creates again. No store change, but every app
    repeats it, and a person's first launch can end in a removal.
  - **C: Leave it.** Apps accept the gap.
- **Recommendation**: **A**. brega and ldgr both write first rows and each guards the gap its own way today; A closes
  it once, in the same step that already makes a library appear whole.
- **Status**: Decided by the maintainer on 2027-01-01: **A**, an app step in creating

### D2: Where the app step runs

- **Options**:
  - **A: In its own transaction, after the migrations**, on the temporary database, before it is closed and published.
    The migration set stays schema, with its fingerprints; the app's rows are separate.
  - **B: Inside the last migration's transaction.** The rows commit with the last step, but the app's data then rides on
    the migration set's last step, and a set whose creation step isn't its last has nowhere clear to put them.
- **Recommendation**: **A**. Both give the same promise at the path; A keeps migrations and app data apart and works for
  any creation step.
- **Status**: Decided by the maintainer on 2027-01-01: **A**, in its own transaction, after the migrations

### D3: How apps call it

- **Options**:
  - **A: A new call beside `create`**, taking the same values and the app step. `create` is unchanged, so no app
    breaks, and the release raises the last number.
  - **B: An app step argument on `create` itself**, optional. One call, but every caller changes, so the release
    breaks callers, as `v0.3.0`'s did.
- **Recommendation**: **A**. Two apps need the step and the rest don't; nothing they call should change.
- **Status**: Decided by the maintainer on 2027-01-01: **A**, a new call beside `create`

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Spec | Accepted by the maintainer, with D1 to D3 as recommended (A, A, A). Planning isn't implementation |
| 2027-01-01 | Spec amendment | Accepted by the maintainer, with the plan: FR-005's protected values add the library's key (plan, research R3) |
| 2027-01-01 | Spec amendment | Accepted by the maintainer: from the analysis (I1, I2, U1). FR-005 drops the journal format, which SQLite keeps inside the step's transaction (research R3, probed), and a new FR-012 says so; User Story 3 names the key; SC-005 is about the rows |
