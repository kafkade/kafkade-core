# Feature Specification: Keep SQLite's temporary storage in memory in kafkade-store

**Feature Branch**: `009-store-temp-memory`

**Created**: 2026-12-28

**Status**: Accepted on 2026-12-28. Implemented on 2026-12-28, and released as `v0.2.2` on 2026-12-29 (GitHub release,
immutable)

**Input**: User description: "Start #38 with /speckit-specify: kafkade-store must keep SQLite's temporary storage in
memory, because SQLCipher doesn't encrypt temporary files and no scan can see them (spec 008 research R6). Its options
are in the issue: refuse, set, or both."

A requirement that rests on a decision names it, such as (D1). The [vault format](../../docs/vault-format.md#local-library)
is the contract, and the [design](../../docs/design.md#safe-opening) has the rules for opening: this spec links to
them and doesn't restate them. Where they disagree, they win and this spec is wrong. The new refusal rows this spec
needs aren't in the format yet; they go there first, with the maintainer's approval.

Words used here:

- **`kafkade-store`**: the shared Rust package for storage: the migration runner (0.1.0) and safe creating and opening
  of a library (spec 005, 0.2.0).
- **Library**: an app's encrypted database on the device, with its key check beside it.
- **Database code**: the SQLite, built with SQLCipher, that the app links. Each app builds its own; `kafkade-store`
  only checks it.
- **Temporary storage**: what SQLite writes outside the database and its journals while it works: sorts and indexes
  too big for memory, temporary tables and indexes, and the undo record for a single statement. SQLCipher encrypts the
  database and its journals, but **not** these
  ([Zetetic's design notes](https://www.zetetic.net/sqlcipher/design/)).
- **Built-in temporary storage setting**: the choice made when the database code was compiled. It is one of: always
  files; files unless a connection asks for memory; memory unless a connection asks for files; always memory.
- **Connection setting**: what one connection asks for. It can only choose where the built-in setting allows a
  choice.
- **Refusal row**: a case that must be refused, with the exact result expected, as in the format's
  [records that must be refused](../../docs/vault-format.md#records-that-must-be-refused).

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call the package, and through them the person whose library content must never
reach the disk unencrypted.

### User Story 1 - A library's connection keeps temporary storage in memory (Priority: P1)

An app creates or opens its library. The connection it gets back keeps all temporary storage in memory, so a large
sort, a new index or a temporary table never writes the library's content to an unencrypted file, even for a moment.
The app doesn't have to know or remember to ask for this (D1).

**Why this priority**: It closes the one place where content can leave SQLCipher's protection without any shared check
being able to see it (spec 008, research R6). Every pilot that encrypts through the shared code needs it.

**Independent Test**: Create and open a library with made-up data in each build this repository tests, and confirm on
the connection returned that temporary storage is in memory, both as the connection reports it and as the database
code's built-in setting allows.

**Acceptance Scenarios**:

1. **Given** database code whose built-in setting allows memory, **When** an app creates a library, **Then** the
   library it gets keeps temporary storage in memory (D1).
2. **Given** the same, **When** an app opens a library, including after a repair, **Then** the library it gets keeps
   temporary storage in memory (D1).
3. **Given** database code whose built-in setting is "files unless a connection asks for memory", **When** an app
   creates or opens a library, **Then** the library still keeps temporary storage in memory, because the package asked
   for it (D1, option B or C). Option A, not chosen, would have refused it before any file is touched.

---

### User Story 2 - Database code that can't keep temporary storage in memory is refused (Priority: P1)

An app links database code that always writes temporary storage to files, or code that doesn't say what it does.
Creating and opening refuse it as unsafe database code, before any file is touched, the same way they already refuse
database code that isn't SQLCipher, is too old, or uses another crypto provider (rows L1 to L3).

**Why this priority**: With such code, no setting keeps content off the disk, and nothing would tell the app. A refusal
during the app's own development is the only signal.

**Independent Test**: Give the check each possible built-in setting, and a missing or unreadable one, and confirm which
are refused and that no file was created or changed.

**Acceptance Scenarios**:

1. **Given** database code whose built-in setting is "always files", **When** an app creates or opens a library,
   **Then** it is refused as unsafe database code, and no file is created or changed.
2. **Given** database code that doesn't report its built-in setting, or reports one this package doesn't know, **When**
   an app creates or opens a library, **Then** it is refused the same way.
3. **Given** database code whose built-in setting is "memory unless a connection asks for files" or "always memory",
   **When** an app creates or opens a library, **Then** this check doesn't refuse it.
4. **Given** any refusal from this check, **When** the app reads the result, **Then** it can tell it apart from the
   other unsafe-database-code cases, and nothing in it says to create, reset or replace a library.

---

### User Story 3 - A setting that didn't hold is refused (Priority: P2)

The package asks a connection for memory, and reads the result back. If the connection doesn't report memory, creating
or opening refuses instead of returning a library that could write temporary files (D1, option B or C).

**Why this priority**: It guards against database code that accepts the request but ignores it. The built-in check in
User Story 2 should already catch every known case, so this is a second line.

**Independent Test**: Make the read-back report something other than memory, and confirm the result is a refusal and
that every file of the library is as it was before.

**Acceptance Scenarios**:

1. **Given** a connection that doesn't report memory after the package asks for it, **When** an app creates or opens a
   library, **Then** it is refused, the connection is closed, and the library's files are left as spec 005 requires
   for any refusal: unchanged when opening, and never a half-made library when creating.
2. **Given** database code where asking for memory doesn't hold on a connection that touches no file, **When** an app
   creates or opens a library, **Then** it is refused before any file is touched.

---

### User Story 4 - The refusal rows and the documentation prove the rules (Priority: P2)

The format's local library rows gain the new refusals. Each row has a test in every build this repository tests, and
the package's documentation tells apps what the library's connection guarantees and what an app must not undo.

**Why this priority**: The rows are how every implementation is held to the same behaviour; the documentation is how an
app avoids turning temporary files back on.

**Independent Test**: Run the store's tests plainly and with the SQLCipher tests feature, and find a test named for
each new row.

**Acceptance Scenarios**:

1. **Given** the new rows in the format, **When** the store's tests run in each build, **Then** each row has at least
   one test that checks its exact result and that no file changed unless the row says so.
2. **Given** the package's documentation, **When** an app developer reads how to create or open a library, **Then** it
   says the connection keeps temporary storage in memory, that the app must not change that, and that any other
   connection the app opens itself must do the same.

### Edge Cases

- **The app changes the setting afterwards.** The package can't stop an app from asking its own connection for files
  later. It documents that the app must not; it doesn't promise to catch it (D1).
- **The app opens its own second connection** to the library outside `kafkade-store`. That connection gets only the
  built-in setting. The documentation says so; the refusal in User Story 2 still guarantees that a connection can ask
  for memory.
- **The migration runner is given a connection that wasn't opened by `kafkade-store`.** It doesn't check temporary
  storage today; whether it should is D2.
- **Memory use.** Large sorts and new indexes then use memory instead of disk. The libraries in these apps are small;
  no limit is added.
- **The connection used only to check the key, read-only,** also asks for memory, so that no path through creating or
  opening writes temporary storage to a file.
- **The plain build without SQLCipher** already refuses every create and open; the new check doesn't change that.
- **Android-style database code that is always memory** passes.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Creating and opening MUST refuse database code whose built-in temporary storage setting is "always
  files", before any file is touched, as unsafe database code. (D1, every option)
- **FR-002**: Creating and opening MUST refuse database code that doesn't report its built-in temporary storage
  setting, or reports a value this package doesn't know, the same way.
- **FR-003**: *Not applicable: D1 is option C.* Under D1 option A only, creating and opening MUST also refuse database code whose built-in setting is
  "files unless a connection asks for memory", and any connection whose own setting asks for files.
- **FR-004**: Under D1 option B or C, every connection `kafkade-store` opens to a library, including the read-only
  check and the connection it returns, MUST ask for temporary storage in memory before it reads the library.
- **FR-005**: Under D1 option B or C, the package MUST read the setting back on the connection it returns, and refuse
  if it doesn't report memory. The refusal leaves the library's files as spec 005 requires for any refusal.
- **FR-006**: A refusal from this feature MUST be a distinct unsafe-database-code result, so an app and its tests can
  tell it from the existing ones. Its message names the result only, never a path, key or content.
- **FR-007**: No result of this feature MAY create, reset, replace or delete a library, or fall back to a connection
  that could write temporary files.
- **FR-008**: The vault format's local library rows MUST gain one row per new refusal, with its exact result, approved
  by the maintainer before the code changes; each row MUST have a test in the plain build and with the SQLCipher tests
  feature.
- **FR-009**: The package's documentation MUST say what the returned connection guarantees about temporary storage,
  that an app must not change it, and that a connection an app opens itself must ask for memory.
- **FR-010**: The design's [safe opening](../../docs/design.md#safe-opening) rules MUST gain one line saying the
  package keeps temporary storage in memory, linking to this spec.
- **FR-011**: *Not applicable: D2 is option A.* Under D2 option B only, the migration runner MUST refuse a connection whose temporary storage could be a
  file, before it changes anything.
- **FR-012**: The change MUST add an entry under `Unreleased` in `CHANGELOG.md`, and its release an entry in
  `security/affected.json`.

### Key Entities

- **Temporary storage result**: a new kind of unsafe database code, saying the database code can't, or doesn't say it
  can, keep temporary storage in memory. The same kind is returned when the setting didn't hold, so both rows give
  one result.
- **New local library rows**: proposed as L19 and L20 (numbers set when the format changes):

  | Id | What is wrong | Result |
  | --- | --- | --- |
  | L19 | Database code that always writes temporary storage to files, or doesn't report or isn't known to keep it in memory | Unsafe database code, before any file is touched |
  | L20 | A connection that doesn't report temporary storage in memory after it was asked for it | Unsafe database code. Opening changes nothing, and creating leaves nothing |

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the SQLCipher build this repository tests, 100% of libraries returned by creating and opening report temporary
  storage in memory.
- **SC-002**: Every new refusal row has at least one test in each build, and all pass.
- **SC-003**: For every new refusal, the library's files are byte-for-byte unchanged and no new file is left behind.
- **SC-004**: The pilots (kora, rook, ldgr) can drop any setting of their own for temporary storage after moving to
  the release, without any other change, and still pass the shared checks C1 to C4.
- **SC-005**: An app developer can learn from the package's documentation alone what the connection guarantees and
  what they must not change.

## Assumptions

- The bundled SQLCipher that `rusqlite` builds uses "memory unless a connection asks for files" (`SQLITE_TEMP_STORE=2`
  in `libsqlite3-sys` 0.41's `build.rs`), and "always memory" on Android. Apps' own builds may differ, which is why the
  built-in setting is checked, not assumed.
- SQLite reports its built-in setting among its compile options, and a connection reports its own setting; a
  connection's report alone doesn't prove where temporary storage goes, because the built-in setting can override it.
  The plan confirms both against SQLite's documentation and source.
- Rows that need database code built another way may be tested on what the code reports, as row L2 is tested today,
  rather than by building SQLCipher again.
- No app holds real data, so nothing needs to move; a refused build is fixed in the app's own build settings.
- The release number follows [the conventions](../../docs/conventions.md#releases); the maintainer chooses it.

## Traceability *(mandatory)*

- **Release requirements**: None; `kafkade-core` has no release contract. Phase 1's exit in the
  [roadmap](../../docs/roadmap.md) (encrypt by default through the shared code) is the requirement.
- **Issue**: #38; roadmap #26
- **Related ADRs**: None. Spec 005 (safe opening); spec 008, [research R6](../008-testkit-shared-checks/research.md#r6-sqlites-temporary-files)

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Engine check before creating or opening | Refuses database code that isn't SQLCipher, is older than 4.21.0, or uses another crypto provider. Reads nothing about temporary storage | [`engine.rs`](../../crates/kafkade-store/src/engine.rs) |
| Returned connection | Opened and keyed for writing; temporary storage is whatever the database code's built-in setting gives | [`open.rs`](../../crates/kafkade-store/src/open.rs) |
| Unsafe database code results | `NotSqlcipher`, `TooOld`, `WrongProvider`, `KeySupportNotBuilt`; the list is open to new kinds | [`outcome.rs`](../../crates/kafkade-store/src/outcome.rs) |
| Migration runner | Refuses steps that use `PRAGMA`, so a step can't change the setting; doesn't check the connection's temporary storage | [`runner.rs`](../../crates/kafkade-store/src/runner.rs) |
| Shared checks C1 and C4 | Can't see SQLite's temporary files: on Unix SQLite deletes them as soon as it makes them; the README says so | [`kafkade-testkit` README](../../crates/kafkade-testkit/README.md), spec 008 R6 |
| Bundled SQLCipher | Built with `SQLITE_TEMP_STORE=2`; `=3` on Android | `libsqlite3-sys` 0.41 `build.rs` |
| kora | Sets temporary storage to memory itself | spec 008 R6 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. Nothing new is saved and no file format changes; the format document
  gains refusal rows only.
- **Encryption, keys, and secrets**: Keeps the library's content from reaching an unencrypted temporary file. A refusal
  never falls back to a connection that could write one.
- **Interruption and recovery**: Unchanged. The new checks run before any file is touched or on a connection that is
  then closed; spec 005's rules for refusals apply.
- **Privacy**: The new results name the result only. No paths, keys or content in messages.

## Out of scope

- Catching an app that changes the setting after it gets the connection.
- Changing apps' own SQLCipher builds; each pilot does that in its own repository.
- Scanning for SQLite's temporary files; spec 008 R6 shows a scan can't see them.
- Limiting how much memory temporary storage may use.
- Swift: `KafkadeKit` doesn't open databases.

## Decisions

### D1: Refuse, set, or both

- **Options**:
  - **A: Refuse.** Creating and opening read the built-in and connection settings and refuse anything that could
    write files, including the "files unless asked" default. Changes no setting, but refuses some builds an app could
    fix with one line, and leaves the request to every app.
  - **B: Set.** Ask every connection the package opens for memory, read it back, and refuse if it didn't hold. Works
    with the common builds without the app doing anything, but a connection's report alone can't prove it held when the
    built-in setting is "always files".
  - **C: Both.** Set it as in B, and refuse database code whose built-in setting is "always files" or unknown.
- **Recommendation**: **C**. B alone can be fooled by "always files" code, which reports what was asked but ignores it;
  A alone pushes the same one-line request into every app. C keeps the request in one place and refuses the one kind of
  code that can't comply. This is what Zetetic's notes advise.
- **Status**: Decided by the maintainer on 2026-12-28: **C. Both: set it, and refuse code that can't keep it in memory**

### D2: Does the migration runner check too?

The runner takes any connection, including ones an app opened itself, and fond and toku have used it since 0.1.0.

- **Options**:
  - **A: No.** The runner stays as it is; connections from `kafkade-store` already keep temporary storage in memory,
    and the documentation covers others.
  - **B: Yes.** The runner refuses a connection whose temporary storage could be a file, as it refuses one that can't
    write or undo a step. Index-building steps are where large sorts happen, but this changes the runner's behaviour
    for apps that use it on connections they open themselves.
- **Recommendation**: **A**, until an app runs migrations on a connection `kafkade-store` didn't open. Once every app
  opens through `kafkade-store` at the end of Phase 1, B adds nothing.
- **Status**: Decided by the maintainer on 2026-12-28: **A. No; the runner stays as it is**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-28 | Decisions | D1 and D2 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-28 | Spec | Accepted by the maintainer, with D1 and D2 as recorded above. Planning and implementation aren't authorized by this |
