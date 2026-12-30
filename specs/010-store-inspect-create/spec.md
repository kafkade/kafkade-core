# Feature Specification: Inspect a library read-only, and create one that appears only when migrated

**Feature Branch**: `010-store-inspect-create`

**Created**: 2026-12-29

**Status**: Accepted on 2026-12-29, and amended the same day with FR-022 and row L27 (plan P2), then with FR-023,
row L28 and the narrowed promises of plan Revision 2. Implemented on 2026-12-29 (#51), and released as `v0.3.0` on
2026-12-30 (#52, GitHub release, immutable)

**Input**: User description: "#50: feat(store): inspect a library read-only, and create one that appears only when
migrated"

A requirement that rests on a decision names it, such as (D1). The [vault format](../../docs/vault-format.md#local-library)
is the contract, and the [design](../../docs/design.md#safe-opening) has the rules for opening: this spec links to
them and doesn't restate them. Where they disagree, they win and this spec is wrong. The file names, the new
behaviour and the new refusal rows this spec needs aren't in the format yet; they go there first, with the
maintainer's approval.

Words used here:

- **`kafkade-store`**: the shared Rust package for storage: the migration runner (0.1.0), safe creating and opening
  of a library (spec 005, 0.2.0), and temporary storage in memory (spec 009, 0.2.2).
- **Library**: an app's encrypted database on the device, with its key check beside it.
- **Library files**: the database, its rollback journal, its write-ahead log and that log's shared-memory index, and
  the key check: every file whose presence means "a library is here" today when creating
  ([`files.rs`](../../crates/kafkade-store/src/files.rs)).
- **Leftovers**: files this package names with a temporary prefix and never treats as a library: a database being
  created (`.creating-` plus a random suffix, and that file's own journal), and a key check being written
  (`.kchk.tmp-` plus a random suffix).
- **Publishing**: the one step that makes the database appear at the library's path, complete.
- **Creation step**: the migration step a new library must have reached before it is published. The app names it.
- **Hot journal**: a journal that SQLite must roll back or recover before the database can be read; opening reports
  it as needing repair (row L12).
- **Inspecting**: finding out what is at a library's path without changing any file.
- **Pilot report items**: the cases kora's pilot found that the shared code didn't cover, numbered P1 to P15 in
  kora's spec 006 research (R12 and its addenda). This spec covers P4, P9, P14 and P15, part of P10, and most of P1
  and P11.

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call the package, and through them the person whose library must never be
mistaken for a blank one, and never be replaced because of that mistake.

### User Story 1 - An app learns what is at a library's path without changing anything (Priority: P1)

At launch, before deciding whether to open, repair, finish creating, or refuse, an app asks what is at its library's
path. It learns which library files and leftovers are there, what the key check says about its key, whether a journal
must be repaired, and where the library stands against the app's own migrations. Nothing on disk changes: no journal
is rolled back, no index or journal is created, and no file is left behind.

**Why this priority**: Without it, the only way to look is to open, and opening may repair a journal before the app
knows whether it even accepts the library (P4, P9). kora's pilot built a 24-row launch table, its own pointer states
and hard-coded file names to make up for it (P14). Every other app would have to do the same.

**Independent Test**: Build each state from made-up data (no library, leftovers only, a library at each migration
stage, a hot journal, a write-ahead log with and without its index, each kind of leftover beside a library), inspect
it, and confirm the report is exact and every file is byte-for-byte unchanged with no new file.

**Acceptance Scenarios**:

1. **Given** a folder with nothing of a library at the path, **When** the app inspects it, **Then** the report says no
   library file and no leftover is there, and nothing is created.
2. **Given** only leftovers from an interrupted creation or key check write, **When** the app inspects it, **Then** the
   report lists each kind of leftover, says no library file is there, and changes nothing.
3. **Given** a library that reads cleanly, **When** the app inspects it with its key and its migration set, **Then** the
   report gives the key check's state as opening would (matches, needs repair, or unsupported), the database's
   `application_id`, `user_version` and journal format, and where the library stands: not started, part way, complete,
   newer than the set, or belonging to something else.
4. **Given** a library with a hot journal, **When** the app inspects it, **Then** the report says a journal must be
   repaired and why, with no header values (D3). No file changes.
5. **Given** a library in write-ahead-log format with and without its log and index beside it, and no connection to
   it open in the app's own process, **When** the app inspects it, **Then** the report is exact and no file changes,
   including the index's.
6. **Given** a database that doesn't open with the key, **When** the app inspects it, **Then** the report gives the
   same answer the format's key check table gives (probably the wrong key, probably damaged, or unknown), and nothing
   in it says to create, reset or replace a library.

---

### User Story 2 - A new library appears only once it is migrated (Priority: P1)

An app creates its library and names its migration set and creation step. The package builds the database under a
temporary name, runs the app's migrations on it up to that step, and only then publishes it at the path, followed by
its key check. If the process stops at any point before publishing, nothing of a library is at the path, only
leftovers that the next creation removes. A library at the path has always reached at least the creation step.

**Why this priority**: Today a library is published empty and migrated afterwards. A stop between the two leaves a
blank library that looks exactly like one whose data was lost, so the app can't tell "finish creating" from "this
library lost its data" (P15). kora needed a creation marker excluded from backups and a second "resume creation" open
mode to tell them apart.

**Independent Test**: Kill the creation at every step, including between migration steps, and confirm that the path
then holds no library file, or a complete library at or past the creation step whose key check matches or, if
stopped before it was written, opens as needing repair (D4).

**Acceptance Scenarios**:

1. **Given** an empty folder, **When** the app creates a library with its set and creation step, **Then** it gets an
   open, writable library already at that step, with a key check that matches.
2. **Given** a creation stopped before publishing, at any step including part way through the migrations, **When**
   the app inspects the path, **Then** it finds no library file, only leftovers, and the next creation removes them and
   succeeds.
3. **Given** a creation stopped after publishing, **When** the app opens the path, **Then** the library opens at or past
   the creation step; if the key check wasn't written yet, opening says it needs repair, as row L10 does today (D4).
4. **Given** a migration step that fails during creation, **When** creation returns, **Then** it reports which step
   failed, nothing is published, and the temporary database is removed or left as a leftover the next creation removes.
5. **Given** the database, a journal file or the key check already at the path, **When** the app creates, **Then** it
   is refused as today (row L16), and nothing changes.

---

### User Story 3 - A failure after publishing says what is on disk (Priority: P1)

Creation can fail after the database has appeared: syncing the folder, writing the key check, or the final open. The
result says that the library was published, and whether the key check was written, so the app knows to open (and
repair the key check if needed) rather than retry or start again.

**Why this priority**: Today the same error comes back whether or not the library appeared, so an app that retries
gets "already exists" and can't tell why. This is the second half of P15, and part of P10.

**Independent Test**: Make each post-publishing step fail, and confirm the result names the stage reached, that the
library on disk matches it, and that opening afterwards follows the format's table.

**Acceptance Scenarios**:

1. **Given** creation fails after publishing and before the key check is written, **When** the app reads the result,
   **Then** it says the library was published without its key check.
2. **Given** creation fails after the key check is written, **When** the app reads the result, **Then** it says the
   library was published with its key check.
3. **Given** creation fails before publishing, **When** the app reads the result, **Then** it says nothing was
   published.
4. **Given** any of these results, **When** the app reads its message, **Then** it names the stage only, never a path,
   key or content.

---

### User Story 4 - An app knows when it may reuse a saved key (Priority: P2)

An app saves its new key before creating, so a stop can't leave a library whose key was never saved. If creation is
interrupted, the app finds the key saved and no library. The package's documentation and the format say exactly when
reusing that key for the next creation is safe, in terms of what inspecting reports, so the app needs no marker or
pointer states of its own (D2).

**Why this priority**: kora built a creation marker, pointer states and a special rule for this (P1, P11, R22). The
rule is the same for every app, so it belongs in the shared guidance. It depends on User Stories 1 and 2.

**Independent Test**: For each state inspecting can report, check the guidance gives one answer: reuse the key, open
the library, or refuse; and that no answer creates a library where a library file exists.

**Acceptance Scenarios**:

1. **Given** a saved key and an inspection that finds no library file (D2), **When** the app follows the guidance,
   **Then** it reuses the key and creates again.
2. **Given** a saved key and any library file at the path, **When** the app follows the guidance, **Then** it opens or
   refuses, and never creates.

---

### User Story 5 - The names are public, and the rows and documents prove the rules (Priority: P2)

The library's file names and the leftovers' temporary prefixes are part of the package's public interface and the
format, so apps stop hard-coding them. The format's local library rows gain the new cases, each with a test in every
build this repository tests, and the format, the design and the conventions describe both calls and the key reuse
guidance.

**Why this priority**: Apps already depend on these names (kora's R23 matches `.kchk.tmp-` by hand). Making them public
means a future change to them is a visible change to the format, not a silent break.

**Independent Test**: Find each name in the public interface and in the format; run the store's tests plainly and
with the SQLCipher tests feature, and find a test named for each new row.

**Acceptance Scenarios**:

1. **Given** the package's public interface, **When** an app needs a library file's name or a leftover's prefix for a
   database path, **Then** it gets it from the package.
2. **Given** the new rows in the format, **When** the store's tests run in each build, **Then** each row has at least one
   test checking its exact result and that no file changed unless the row says so.

### Edge Cases

- **Inspecting while another connection writes.** The report is a snapshot that may be out of date as soon as it
  returns, or the result is "busy". The app serializes launch on its own; inspecting doesn't lock. Inspecting and
  opening read in more than one step, so they rely on that: nothing else, in any process or connection, writes to the library, checkpoints or recovers it, changes its journal format, or creates or removes its journal files during the call
  ([research R1](research.md#r1-how-to-read-a-library-without-changing-any-file)).
- **The app's own process holds the library open.** Inspecting may then record a read mark in the log's index, which
  SQLite shares between the connections of one process; the database, the log and the key check don't change
  ([research R4](research.md#r4-a-connection-held-open-by-the-same-process)). Neither inspecting nor opening releases
  the locks that connection holds (FR-023).
- **A write-ahead log without its index.** It can't be read without writing an index, so the report says the library
  needs repair and why, as opening does today. An index that exists, even one of zeros, is read without change.
- **A name that only looks like a leftover**, such as `library.db.creating-archive`. Not a leftover: only the exact
  generated names are ([research R12](research.md#r12-two-creations-at-one-path)); it is never reported or removed.
- **A database at the path with only leftovers beside it.** The leftovers are reported; the library is classified as
  usual. A key check leftover beside a library is a normal remainder of an interrupted key check write.
- **A creation leftover that is a second name for the published database.** Publishing links the temporary name to
  the path and then removes the temporary name, so a stop between the two leaves both. The report lists the leftover
  beside the library; removing that name later never removes the library.
- **Leftovers that aren't files**, such as a folder with a leftover's prefix. Reported as present, never removed or
  followed, as creation treats them today.
- **A link, or something other than a file, at a library file's path.** Reported as present and never read through:
  a database that isn't a file is reported as such, and a key check that isn't a readable file as needing repair,
  never as absent. Creation refuses, as today
  ([research R13](research.md#r13-links-and-other-non-files-at-a-librarys-paths)).
- **A migration set that is invalid** (gaps, no name). Creating refuses it before touching any file; asking a report
  for its standing against it gives the runner's refusal.
- **A creation step of 0, or past the set's last step.** Refused before touching any file: a library must be created
  at a real step of its set.
- **Migrations that need more than one connection or a temporary table.** They run on the temporary database with
  temporary storage in memory, as on any connection this package opens (spec 009).
- **An app still calls `create` the old way.** It no longer builds: `create` itself takes the set and step (D1).
- **Two processes create at the same path at once.** Apps must not: they serialize creating at one path, as they
  serialize launch. If they do, a creation can remove the other's temporary database as a leftover, and the other then
  fails with nothing published by it. Either way, a library at the path is always at its creation step
  ([research R12](research.md#r12-two-creations-at-one-path)).
- **The plain build without SQLCipher.** Inspecting and creating refuse as unsafe database code before touching any
  file, as opening does.

## Requirements *(mandatory)*

### Functional Requirements

#### Inspecting

- **FR-001**: The package MUST offer a call that inspects a library's path, given the key, the app id, the crypto
  provider, and never creates, writes, repairs, renames or removes any file, and leaves no file behind, in every state
  the tests build with no connection to the library open in the same process. The report MUST offer the standing
  against any migration set the app gives it.
- **FR-002**: The report MUST list which library files are present (database, rollback journal, write-ahead log, its
  index, key check) and which kinds of leftover are present (database being created, its journal, key check being
  written).
- **FR-003**: When a key check is present, the report MUST give its state as opening reports it: matches, needs
  repair, or unsupported. A key check that is present but can't be read is reported as needing repair, never as
  absent.
- **FR-004**: When the database reads cleanly, the report MUST give its `application_id`, `user_version` and journal
  format (rollback or write-ahead log, the only journal fact the file records), read from one snapshot, and, given a
  migration set, where it stands: not started, part way (with the step), complete, newer than the
  set, another set's, or unmarked but not empty.
- **FR-005**: When a journal must be repaired before the database can be read, the report MUST say so and why, and
  report no header values (D3).
- **FR-006**: When the database doesn't open with the key, the report MUST give the format's key check table's answer,
  as opening does.
- **FR-007**: Inspecting MUST refuse unsafe database code before touching any file, as creating and opening do.
- **FR-008**: The report's description MUST name the state only, never a path, key, key check bytes or content.

#### Creating

- **FR-009**: The package MUST offer a creation that takes a migration set and a creation step, runs the set's steps up
  to that step on the temporary database, and publishes the database only after the last of them has committed (D1).
- **FR-010**: A library at the path after any creation, complete or interrupted, MUST have reached at least the
  creation step. An interrupted creation MUST leave no library file at the path before publishing; only leftovers.
- **FR-011**: The next creation MUST remove the leftovers of an earlier one, including a temporary database's own
  journal, and never remove a library file or any name that isn't exactly a generated leftover name.
- **FR-012**: The key check MUST be written after publishing (D4). A creation stopped between the two MUST leave a
  library that opens and reports its key check as needing repair.
- **FR-013**: A failure MUST say whether the library was published and, if so, whether its key check was written. A
  migration step that fails MUST be reported by its set, step and name, as the runner does, with nothing published.
- **FR-014**: Creation MUST keep every existing refusal: unsafe database code before any file is touched, and any
  library file already at the path (row L16), with nothing changed.
- **FR-015**: No result of creating or inspecting MAY create, reset, replace or delete a library, or treat a library
  as blank because a key check is missing or a check failed.

#### Names, guidance and documents

- **FR-016**: The library file names and the leftovers' prefixes MUST be public in the package, as functions or values
  of the database's path, and documented in the format's [local library](../../docs/vault-format.md#local-library)
  section.
- **FR-017**: The format and the package's documentation MUST state when an app may reuse a key it saved before an
  interrupted creation, in terms of the inspection report (D2), and that in every other state it opens or refuses.
- **FR-018**: The format's local library rows MUST gain one row per new case, with its exact result, approved by the
  maintainer before the code changes; each row MUST have a test with the SQLCipher tests feature, and the plain build
  MUST refuse inspecting and creating as unsafe database code with no file touched.
- **FR-019**: The interruption tests MUST stop creation at every step, including after each migration step, with a real
  kill, and confirm FR-010 and FR-012.
- **FR-020**: The design's [safe opening](../../docs/design.md#safe-opening) rules and the
  [conventions](../../docs/conventions.md) MUST describe inspecting, creating a migrated library, and the key reuse
  guidance, linking to this spec.

#### Opening (amendment, plan P2)

- **FR-022**: Opening's read-only check MUST NOT create, change or remove any file, in every state inspecting is tested
  with and under the same conditions (no connection to the library open in the same process; see FR-001), including a library in write-ahead-log format with a stray rollback journal and no log, so every refusal it
  makes leaves the files as they were. What SQLite does when the writable open itself fails is unchanged
  ([research R10](research.md#r10-opening-has-the-same-stray-journal-state)). Opening's results for rows L1 to L20 don't
  change.
- **FR-023**: Opening and inspecting MUST NOT open the database file except through SQLite, so they never release the
  locks this process's own connections hold on it. An empty file is recognised from its size, and an unencrypted
  SQLite database by a read-only SQLite read without a key; rows L5 and L6 keep their results
  ([research R11](research.md#r11-opening-the-database-file-outside-sqlite)).

#### Release

- **FR-021**: The change MUST add an entry under `Unreleased` in `CHANGELOG.md`, and its release an entry in
  `security/affected.json`.

### Key Entities

- **Inspection report**: what is at a library's path: the library files and leftovers present; the key check's state;
  whether a journal needs repair and why; the database's header values and journal format; and its standing against
  a migration set. Read-only, a snapshot.
- **Library file names**: the database and the four names beside it (`-journal`, `-wal`, `-shm`, `.kchk`), and the
  leftover prefixes (`.creating-`, `.kchk.tmp-`), as values of the database's path.
- **Creation result**: an open library at the creation step, or a failure that names the stage reached: nothing
  published, published without key check, or published with key check.
- **New local library rows**: proposed, numbers set when the format changes:

  | Id | What is wrong | Result |
  | --- | --- | --- |
  | L21 | Inspecting any state, with no connection to the library open in the same process: no library, leftovers only, a library, a write-ahead log with or without its index | Reported; no file changed and none left behind |
  | L22 | Inspecting a library whose journal must be rolled back, or whose log has no index | Needs repair, with the reason; no file changed |
  | L23 | Creating, stopped before publishing at any step, including part way through the migrations | No library file at the path; only leftovers, which the next creation removes |
  | L24 | Creating, stopped after publishing and before the key check | A library at the creation step that opens, and says its key check needs repair |
  | L25 | Creating with a migration step that fails | The step is reported; nothing published |
  | L26 | Creating with a creation step of 0, past the set's last step, or an invalid set | Refused before any file is touched |
  | L27 | Opening a library in write-ahead-log format with a stray rollback journal and no log | Its read-only check creates and changes nothing; a refusal it makes leaves every file as it was |
  | L28 | Opening or inspecting a library that a connection in the same process holds | That connection keeps its locks: another process still finds the library busy |

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Inspecting leaves every file byte-for-byte unchanged, and no new file, in 100% of the states the tests
  build with no connection to the library open in the same process, on every platform CI runs.
- **SC-002**: Killed at every step of creation, 100% of runs leave either no library file at the path or a library at
  or past the creation step.
- **SC-003**: Every failure after publishing names the stage reached, and in every test the stage matches what is on
  disk.
- **SC-004**: kora's pilot can drop its creation marker, its own pointer states for creation, its second "resume
  creation" open mode and its hard-coded file names, and still pass the shared checks C1 to C4 (to be confirmed by
  kora when it resumes on the release).
- **SC-005**: Every new row has at least one test in the SQLCipher build, the plain build refuses both calls, and all
  pass.
- **SC-006**: An app developer can decide, from the package's documentation and the format alone, what to do at launch
  for every state inspecting reports.

## Assumptions

- Inspecting reads the database in the same read-only modes opening's read-only check uses today, which spec 005
  verified change nothing ([`tests/readonly_probe.rs`](../../crates/kafkade-store/tests/readonly_probe.rs)). A
  write-ahead-log database with no log or index beside it is read the same way as one in rollback mode with no
  journal; the plan confirms that this leaves its bytes unchanged (P14).
- Running migrations on the temporary database writes only encrypted pages and a journal beside it under the
  leftover's prefix, and keeps temporary storage in memory, as every connection this package opens does.
- The creation step is named by the app; a whole set is its last step. This mirrors the runner's `migrate` and
  `migrate_to`.
- The runner's existing refusals of steps (no `PRAGMA`, `VACUUM`, transaction control) apply unchanged on the
  temporary database.
- No app holds real data, so nothing needs to move. kora, rook and ldgr move to the release in their own repositories;
  kafkade/kora#82 resumes on it.
- This release breaks apps that call `create` (D1), so under the conventions it raises the middle number. The
  release number follows
  [the conventions](../../docs/conventions.md#releases); the maintainer chooses it.
- The kora pilot's research is the evidence for the pilot report items; this spec doesn't copy it.

## Traceability *(mandatory)*

- **Release requirements**: None; `kafkade-core` has no release contract. Phase 1's pilots and its stop and check in
  the [roadmap](../../docs/roadmap.md#phase-1-storage-and-keys) are the requirement: this unblocks kora's pilot.
- **Issue**: #50; roadmap #26; stop and check #25
- **Related ADRs**: None. Spec 005 (safe opening); spec 003 (migration runner); spec 009 (temporary storage);
  kafkade/kora#82, kora spec 006 research R12, R22, R23 and R28

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Looking at a library's path | Only by opening. With repair refused, a hot journal gives "needs repair" and nothing else: no header values, no standing against a set | [`open.rs`](../../crates/kafkade-store/src/open.rs) |
| Read-only check | Opens read-only in a mode chosen from the files present (immutable, read-only, read-only index), applies the key and reads page 1; verified to change nothing | [`open.rs`](../../crates/kafkade-store/src/open.rs) `read_only_check`, [`files.rs`](../../crates/kafkade-store/src/files.rs) `read_mode` |
| Library file names | Private: `-journal`, `-wal`, `-shm`, `.kchk` beside the database | [`files.rs`](../../crates/kafkade-store/src/files.rs) `LibraryFiles` |
| Leftover prefixes | Private: `.creating-` for a database being created, `.kchk.tmp-` for a key check being written, each with 16 random hex digits; removed on the next creation or key check write | [`create.rs`](../../crates/kafkade-store/src/create.rs), [`files.rs`](../../crates/kafkade-store/src/files.rs) `write_in_one_step` |
| Creating | Builds an empty database under a temporary name (page 1 only, `user_version` and `application_id` 0), publishes it, writes the key check, opens it. Migrations run afterwards, in the app | [`create.rs`](../../crates/kafkade-store/src/create.rs) |
| Stopped creation | Leaves no library, or an empty library with or without its key check; tested at every step with a real kill | [`create.rs`](../../crates/kafkade-store/src/create.rs) `interrupted` |
| A failure after publishing | Returns the same kind of error as one before; a retry then gets "already exists" | [`create.rs`](../../crates/kafkade-store/src/create.rs), row L16 |
| Migration progress | `MigrationSet::progress` reads it from any connection, changing nothing; needs an open connection | [`runner.rs`](../../crates/kafkade-store/src/runner.rs) |
| Opening's first look at the database | Opens the database file with the standard library to read 16 bytes, then closes it. On POSIX that close releases every lock this process's SQLite connections hold on the file | [`files.rs`](../../crates/kafkade-store/src/files.rs) `read_start`, [research R11](research.md#r11-opening-the-database-file-outside-sqlite) |
| Opening's read-only check with a journal and no log | Plain read-only mode. For a library in write-ahead-log format with a stray journal, SQLite then creates `-shm` and `-wal` before opening decides (verified while planning, [research R10](research.md#r10-opening-has-the-same-stray-journal-state)) | [`files.rs`](../../crates/kafkade-store/src/files.rs) `read_mode` |
| kora's pilot | Hard-codes `.creating-` and `.kchk.tmp-`; adds a creation marker excluded from backups, pointer states and a resume-creation open mode | kora spec 006 research R22, R23, P14, P15 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: No byte of the database or key check changes. The library file names and
  leftover prefixes become part of the format's text, unchanged, and a new library is published already migrated.
  Both are format changes in the sense of the format document, so they go there first with the maintainer's approval.
- **Encryption, keys, and secrets**: The temporary database is encrypted with the library's key from its first page,
  as today, and migrated with temporary storage in memory. Inspecting needs the key to read the header; it never
  writes it anywhere. The key reuse guidance (D2) never allows a key to open, replace or overwrite a library.
- **Interruption and recovery**: A stop before publishing leaves only leftovers, which the next creation removes. A
  stop after publishing leaves a library at the creation step, whose key check opening repairs as today. Inspecting
  changes nothing, so a stop during it changes nothing. Apps serialize launch and creating at one path; the
  guarantees rely on it.
- **Privacy**: Reports and errors name states and stages only. No paths, keys, key check bytes or content in messages.
  A failed migration step's error still carries SQLite's own error, as the runner's errors do today; a category-only
  error is the rest of P10, out of scope.

## Out of scope

- The other pilot report items kept in #25: P2 (key copies across Swift and Rust aren't zeroed), P3 (`KafkadeKeychain`
  can't list items), P5, P6, P7, P8, P12 and P13.
- A category-only error type for the runner's errors (the rest of P10).
- A shared lock or helper to serialize launch across processes (the rest of P11); the documentation says apps serialize
  launch themselves.
- Finding a library's id at launch, or telling a restored device (the rest of P1).
- Whether a saved key might belong to a library elsewhere, such as one restored from a backup or synced; that is the
  app's policy.
- Swift: `KafkadeKit` doesn't open databases.

## Decisions

### D1: A new creation call, or change `create`

`create` is released in 0.2.0, and rook and ldgr use 0.2.2.

- **Options**:
  - **A: Change `create`** to take the migration set and creation step. One way to create; the unmigrated library
    disappears from the interface. Breaks every app that calls `create`, so the release raises the middle number.
  - **B: Add a second call** beside `create`, and keep `create` as it is. Nothing breaks, but the call that publishes an
    unmigrated library stays, and an app can still pick it.
  - **C: Add a second call, and mark `create` deprecated**, removing it in a later release. Nothing breaks now, and apps
    get a warning; two calls exist for a while.
- **Recommendation**: **A**. The point of the feature is that an unmigrated library can't appear; keeping a call that
  makes one keeps the ambiguity for every app. No app holds real data, and the pilots move to the release anyway.
- **Status**: Decided by the maintainer on 2026-12-29: **A. Change `create`**

### D2: When an app may reuse a saved key

The issue proposes "exactly when `inspect` finds no library files, only leftovers".

- **Options**:
  - **A: No library file is present**, leftovers or not. The store can then promise no library at the path is lost or
    replaced. A stop before any leftover was made (between saving the key and starting) is covered. Whether the key
    might belong to a library elsewhere stays the app's policy.
  - **B: No library file is present, and a creation leftover is present that opens with that key.** Proof that this
    key began a creation here. But a stop before the leftover was made, or after the next creation cleaned it, leaves
    no proof, and the app must then discard a saved key; and a leftover restored from a backup is no proof of this
    device.
- **Recommendation**: **A**. It is the rule the store can actually guarantee, and B's extra proof fails in the common
  case and doesn't survive backups either.
- **Status**: Decided by the maintainer on 2026-12-29: **A. No library file is present**, leftovers or not

### D3: What inspecting reports for a hot journal

- **Options**:
  - **A: Read the journal's original page 1** and report the header values the rollback would restore, without
    rollback. Exact, but it needs reading SQLCipher's encrypted journal pages outside SQLite: decrypting pages this
    package doesn't otherwise touch, close to inventing cryptography.
  - **B: Roll back a copy held only in memory**, and read it there. Exact, with SQLite doing the work; it needs the
    database and journal read into memory, and the plan must prove nothing is written to disk.
  - **C: Report "needs repair, can't be classified"** with the reason (rollback journal, or log without index), and
    no header values. Simple and certainly read-only; the app learns the rest only by opening with repair allowed.
- **Recommendation**: **C** for this release, with **B** investigated in planning and adopted only if its research
  shows no byte reaches the disk. A is refused by the boundary on cryptography.
- **Status**: Decided by the maintainer on 2026-12-29: **C** for this release, with **B** investigated in planning and adopted only if its research shows no byte reaches the disk

### D4: The key check after publishing, or before

- **Options**:
  - **A: After**, as today. A stop between leaves a migrated library whose key check opening reports as needing
    repair (row L10), which the app repairs. No format change beyond this spec's.
  - **B: Before**: write the key check, then publish. A stop between leaves a key check alone, which row L16 makes
    the next creation refuse, so a lone matching key check would have to become a leftover: a change to L16.
- **Recommendation**: **A**. The repair path exists and is tested; B changes a refusal row to save one repair.
  The issue's acceptance criterion "a complete, migrated library with its key check" then reads "with its key check,
  or one that opening reports as needing repair".
- **Status**: Decided by the maintainer on 2026-12-29: **A. After**, as today

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Decisions | D1 to D4 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-29 | Spec | Accepted by the maintainer, with D1 to D4 as recorded above. Implementation isn't authorized by this |
| 2026-12-29 | Amendment | FR-022 and row L27 added: the maintainer chose to fix opening's stray-journal case in this spec (plan P2, option B), "since this one is a breaking change either way" |
| 2026-12-29 | Amendment | After `/speckit-analyze` and an independent review (plan Revision 2), the maintainer said "go ahead and apply the remediations". Applied with the recommended options for the two open choices: opening's file handle is fixed here (FR-023, row L28), and apps serialize creating at one path. FR-001, FR-004, FR-005, FR-007, FR-018, FR-022, SC-001, SC-005, L21 and L22 narrowed or corrected to match the research. The maintainer can reverse either choice |
