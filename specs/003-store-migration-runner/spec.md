# Feature Specification: A migration runner in kafkade-store, adopted by fond and toku

**Feature Branch**: `003-store-migration-runner` (a name only; the maintainer creates branches)

**Created**: 2026-12-26

**Status**: Accepted

**Input**: User description: "We decided to migrate all apps to the commons licensing scheme. We can work on fond and
toku to change their migration to a new one set by a runner in kafkade-store. We can pause all other development in
those repos until this is done."

Nothing here is built. A requirement that rests on a decision names it, such as (D1).

Words used here:

- **Migration**: one numbered step that changes a database's structure, such as adding a table. Each app writes its
  own; they stay in the app.
- **Migration set**: an app's ordered list of migrations for one kind of database file. fond has two sets, one for its
  command-line tool's database and one for the app's vault. toku has two: one for its library and one for its sync
  server.
- **Runner**: the shared piece that applies an app's migrations in order and remembers how far a database has got. It
  knows nothing about any app's tables.
- **`refinery`**: the outside library fond and toku use today. It limits which SQLite library version they can use, so
  every app is moving off it ([design](../../docs/design.md#why-include-migrations)).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A shared runner applies an app's migrations safely (Priority: P1)

An app hands the runner its migration set and an open database. The runner brings the database up to date, one step
at a time, and never leaves it half-changed.

**Why this priority**: It is the first shared storage code, and the reason the apps can finally share one SQLite
library version.

**Independent Test**: Run the runner's own tests with made-up migration sets against empty, partly migrated and up to
date databases, encrypted and not.

**Acceptance Scenarios**:

1. **Given** an empty database, **When** the runner runs, **Then** every migration is applied in order, and the database
   records the last number.
2. **Given** a database at step 3 of 5, **When** the runner runs, **Then** only steps 4 and 5 are applied.
3. **Given** step 4 fails, **When** the runner stops, **Then** the database is exactly as it was after step 3, and the
   app gets a failure naming step 4.
4. **Given** a database at step 7 and an app that knows only 5 steps, **When** the runner runs, **Then** it refuses,
   and changes nothing.
5. **Given** a database that belongs to another migration set, **When** the runner runs, **Then** it refuses, and
   changes nothing.
6. **Given** a request to migrate only up to step 2, **When** the runner runs on an empty database, **Then** it stops
   at step 2.
7. **Given** two openers at once, **When** both run the runner, **Then** each step is applied once, and both end at the
   last step.

---

### User Story 2 - fond and toku migrate with it (Priority: P1)

fond and toku drop `refinery` and use the shared runner, with their existing migration steps unchanged. Then they can
use the same SQLite library version as every other app.

**Why this priority**: It removes the only thing holding two apps back from the newest SQLite library, and from the
SQLite fixes that arrive with it.

**Independent Test**: Each app's own required checks pass with the runner, on the newest SQLite library version, and
`refinery` no longer appears in its dependencies.

**Acceptance Scenarios**:

1. **Given** each app's full test suite, **When** it runs with the shared runner, **Then** it passes, including the
   tests that migrate to an older step.
2. **Given** a test library made with `refinery` before the change, **When** the app opens it, **Then** it is handled
   as decided in D3, and never silently reset or replaced.
3. **Given** toku's check of a library someone picks, **When** it reads how far that library has migrated, **Then** it
   uses the runner's answer, without changing the library.

---

### User Story 3 - The first real release, and the apps' licences (Priority: P1)

kafkade-core makes its first release with real code, and fond and toku install it from that release. Before they do,
both apps move to the common licence.

**Why this priority**: The apps can only install a release, and the roadmap requires the common licence before an app
ships a shared package.

**Independent Test**: The release appears in the list of affected versions, and the version check reads both apps on it.

**Acceptance Scenarios**:

1. **Given** the release, **When** the version check runs, **Then** it shows fond and toku on it, in Rust, from the
   release's own commit.
2. **Given** fond and toku, **When** they adopt the release, **Then** both are already under the common licence.

### Edge Cases

- **A migration set with a gap or a repeated number.** Refused before anything runs. It is a mistake in the app.
- **A migration that was changed after it shipped.** Caught as decided in D2.
- **An empty migration set.** The database is marked as belonging to the set, at step 0.
- **A database that can't be written,** such as one opened read-only. Refused before any change.
- **A step that both changes structure and moves data.** Runs in the same single step, all or nothing.
- **An encrypted database.** The app opens and unlocks it first. The runner never handles keys.
- **A crash during a step.** On the next start, the step runs again from the start, because the database never
  recorded it.
- **The app runs on a device where another copy of it is open,** such as an app extension. Covered by scenario 7.

## Requirements *(mandatory)*

### Functional Requirements

#### The runner

- **FR-001**: The runner MUST apply an app's migrations in increasing order, each at most once.
- **FR-002**: Each step MUST run as a single all-or-nothing change, together with the record of having reached it.
- **FR-003**: The database MUST remember the last step reached, inside the database itself, with no extra table that
  the app can see.
- **FR-004**: The runner MUST refuse, without changing anything, a database that is further along than the app knows.
- **FR-005**: Each migration set MUST have a name. The runner MUST mark a database with it, and refuse a database marked
  with a different one.
- **FR-006**: The runner MUST refuse a migration set with a gap, a repeated number, or a number below 1, before running
  anything.
- **FR-007**: An app MUST be able to ask how far a database has migrated, without changing it.
- **FR-008**: An app MUST be able to migrate only up to a chosen step, for tests and for staged changes.
- **FR-009**: Two openers MUST NOT apply the same step twice. The second waits for the first.
- **FR-010**: Failures MUST say which step and which set, and MUST NOT include the database's contents.
- **FR-011**: The runner MUST work with encrypted and plain databases alike, and never handle keys.
- **FR-012**: The runner MUST NOT create a database file. It works on one the app has already opened
  ([design](../../docs/design.md#safe-opening)).
- **FR-013**: A changed migration MUST be caught as decided in D2.
- **FR-014**: The runner MUST contain nothing specific to any app.

#### fond and toku

- **FR-015**: fond and toku MUST replace `refinery` with the runner for every migration set they ship, with their
  existing steps unchanged.
- **FR-016**: Both MUST then use the newest SQLite library version every other app uses, and no longer depend on
  `refinery`.
- **FR-017**: Libraries made with `refinery` MUST be handled as decided in D3. Neither app may create, reset or replace a
  library because of it.
- **FR-018**: toku's rule that says to use `refinery` MUST change to say to use the runner.
- **FR-019**: Each app's own required checks MUST pass, including its storage and migration tests.

#### Release and licences

- **FR-020**: kafkade-core MUST release the runner, numbered as decided in D1, with an entry in the list of affected
  versions.
- **FR-021**: This repository's CI MUST check the new code before it merges, and **CI Pass** MUST require that check.
- **FR-022**: fond and toku MUST each move to the common licence before they install the release.
- **FR-023**: fond and toku MUST install the release from its tag, as the [conventions](../../docs/conventions.md)
  describe, and allow only this repository as a source from GitHub.

### Key Entities

- **Migration**: a number and the change it makes. Owned by the app.
- **Migration set**: a name and an ordered list of migrations, for one kind of database file.
- **Progress**: what the database remembers, meaning the set's name and the last step reached.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: All seven acceptance scenarios in User Story 1 pass, on encrypted and plain databases.
- **SC-002**: fond and toku pass every one of their own required checks with the runner.
- **SC-003**: All seven active apps use the same SQLite library version.
- **SC-004**: `refinery` appears in no active app's dependencies.
- **SC-005**: The version check reads fond and toku on the release, and reports nothing unknown about it.
- **SC-006**: fond and toku resume their other work once SC-002 to SC-005 hold.

## Assumptions

- No app holds real data ([roadmap](../../docs/roadmap.md)), so no person loses anything whichever way D3 goes.
- Each app's migration sets live in separate database files. Checked for fond and toku on 2026-12-26.
- The runner is the first part of `kafkade-store`. Safe opening and the rest of the store come in Phase 1, under their
  own spec.
- The common licence is AGPL-3.0 with a names policy, as in [licensing](../../docs/licensing.md). Relicensing is each
  app's own change, which the maintainer makes.
- The other five apps move to the common licence later. They adopt the runner when they adopt the store.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This brings forward part of
  [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys) ("Build `kafkade-store`") and serves Phase 0's proof that
  every app can use one `rusqlite` version ([spec 002](../002-binding-sqlite-proofs/spec.md), D3).
- **Issue**: None yet
- **Related ADRs**: None. Background: [why include migrations](../../docs/design.md#why-include-migrations),
  [safe opening](../../docs/design.md#safe-opening), and the [conventions](../../docs/conventions.md).

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-26 against each app's main branch.

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-store | Doesn't exist. This repository has no Rust code | This repository |
| fond | `refinery` runs two migration sets: 10 steps for the command-line database and 3 for the vault, which keeps its own history table. Before migrating, fond writes its own `application_id`: `0x666f6e64` ("fond") for a vault and `0x66636c69` ("fcli") for a command-line home. Every vault has it, and so does every command-line home made since fond's vault format v1 (fond#227); older homes have 0. fond's own spec decides how this meets the runner's mark (its D5) | `crates/fond-store`; fond `specs/005-licence-migration-runner/spec.md` |
| toku | `refinery` runs two migration sets: 27 steps for the library and 10 for the sync server. Tests migrate to older steps. The library check reads `refinery`'s history table | `crates/toku-db`, `crates/toku-sync` |
| `refinery` | Allows SQLite library versions only up to 0.43; the newest is 0.44 | crates.io; [spec 002](../002-binding-sqlite-proofs/research.md) |
| Other apps | brega and rook already record migrations in SQLite's own version number. kento, kora and ldgr don't use `refinery` | Each app's code |
| Licences | fond and toku are MIT. This repository is AGPL-3.0 | Each app's `Cargo.toml` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Changed. fond and toku stop writing `refinery`'s history tables and record progress
  in the database itself instead. Their migration steps, and so their tables, stay the same. Existing test libraries
  are handled as D3 decides. No saved format in the [vault format](../../docs/vault-format.md) changes.
- **Encryption, keys, and secrets**: Unchanged. The app unlocks the database before the runner sees it.
- **Interruption and recovery**: A step that stops partway leaves no trace, and runs again from the start next time.
- **Privacy**: Failures name a step and a set, never contents.

## Out of scope

- The rest of `kafkade-store`: safe opening, key checks and the other Phase 1 work.
- Moving the other five apps to the runner.
- Relicensing the other five apps.
- Changing any app's tables or migration steps.
- pildora, while it is paused.

## Decisions

### D1: The release's number

- **Options**:
  - **A: `v0.1.0`.** The first release with real code. The roadmap's Phase 1 later raises the number again.
  - **B: `v0.0.3`,** continuing from the rehearsal's releases.
- **Recommendation**: **A**. Before 1.0, a new middle number marks a change apps notice, and this is the first one
  they install for real.
- **Status**: Decided by the maintainer on 2026-12-26: **A. `v0.1.0`**

### D2: How a changed migration is caught

The database records only how far it got, so it can't notice that an old step was edited later.

- **Options**:
  - **A: a check in each app's tests.** Each app keeps a list of fingerprints for its released steps, and a test fails if
    one changes. Nothing extra in the database.
  - **B: fingerprints in the database too.** The runner stores one for each step and refuses a mismatch on every open.
    Catches it on devices as well, but adds a table that the design meant to avoid.
- **Recommendation**: **A**. An edited step is a developer's mistake, and the test catches it before release.
- **Status**: Decided by the maintainer on 2026-12-26: **A. A fingerprint test in each app**

### D3: Libraries made with `refinery` before the change

- **Options**:
  - **A: carry them over once, in the app.** If a library has `refinery`'s history and no runner progress yet, the app
    records the same step number, then removes `refinery`'s table. About 10 lines in each app, deleted later.
  - **B: refuse them.** The app says the library was made by an older test build, and the person deletes it by hand.
    No carry-over code, but testers lose their test libraries.
- **Recommendation**: **A**. It's small, keeps testers' libraries, and lives in the app, so the shared runner stays free
  of `refinery`.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Carry them over once, in the app**. **Reversed by the maintainer later on 2026-12-26**: no real-world data exists, so
  fond and toku remove the carry-over ([plan revisions](plan.md#revisions))

### D4: Specs in fond and toku

Both apps' rules require their own spec for a change to migrations.

- **Options**:
  - **A: a short spec in each app** that links here for the runner and covers only the app's own changes.
  - **B: this spec alone.**
- **Recommendation**: **A**. It follows each app's rules, and each app's reviewers find it where they expect.
- **Status**: Decided by the maintainer on 2026-12-26: **A. A short spec in each app**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Spec | Accepted by the maintainer, with D1 to D4 as recorded above. Planning and implementation aren't authorized by this |
