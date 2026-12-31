# Feature Specification: Fix the pilots' shared cases M1 to M5 in the store and the Keychain

**Feature Branch**: `011-pilot-fixes-store-keychain`

**Created**: 2026-12-30

**Status**: Accepted on 2026-12-30, with D1 to D5 as recommended. Implemented on 2026-12-30 (#58), and released as
`v0.4.0` on 2026-12-31 (#62, GitHub release, immutable)

**Input**: User description: "fixes for M1-M5"

A requirement that rests on a decision names it, such as (D1). The [vault format](../../docs/vault-format.md#local-library)
is the contract, and the [design](../../docs/design.md#safe-opening) has the rules for opening: this spec links to
them and doesn't restate them. Where they disagree, they win and this spec is wrong. Any change this spec needs in
the format goes there first, with the maintainer's approval.

Words used here:

- **`kafkade-store`**: the shared Rust package for storage: the migration runner, safe creating, opening and
  inspecting of a library ([spec 010](../010-store-inspect-create/spec.md), `v0.3.0`).
- **`KafkadeKeychain`**: the shared Swift module that keeps an app's keys in Apple's Keychain
  ([spec 007](../007-swift-keychain-protection/spec.md), `v0.2.1`).
- **Library**: an app's encrypted database on the device, with its key check beside it.
- **Hot rollback journal**: a rollback journal SQLite must roll back before the database can be read. Inspecting
  reports it as needing repair (row L22) without the header behind it; opening with repair allowed rolls it back
  (row L13).
- **Classifying**: finding where a library stands against the app's migration set: not started, part way, complete,
  newer than the set, or belonging to something else.
- **Busy**: another connection, in any process, holds a lock that stops this call.
- **Lease**: a hold on a library's path, across processes, that tells other holders of the same path to wait or stop.
- **The stop-and-check list**: the cases the three pilots reported, gathered on
  [#25](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8239176356). Items M1 to M5 there were each
  reported by more than one pilot. This spec covers them:

| Item | Case | Pilot reports |
| --- | --- | --- |
| M1 | A library behind a hot rollback journal can't be classified before the rollback | rook 5, kora P4 and P9, ldgr S9 |
| M2 | "Busy" from the migration runner arrives as a raw SQLite error | rook 6, kora P5 |
| M3 | The runner's errors carry SQLite's own error, so each app reduces it to a category | kora P10 |
| M4 | Nothing shared serializes launching, creating and removing a library across processes | ldgr S2, kora P11 |
| M5 | `KafkadeKeychain` can't check that an item exists without a prompt, list items, or delete an app's items | rook (v0.2.1), kora P3, ldgr S13 |

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call the shared packages, and through them the person whose library must never
be changed by an app that then refuses it, mistaken for a missing one, or opened by two processes deciding at once.

### User Story 1 - An app decides about a library behind a hot journal in one shared step (Priority: P1)

An app inspects its library at launch and learns that a rollback journal must be rolled back. Today it can't learn
whether it even accepts the library (newer, another app's, or never migrated) until after it lets the rollback
happen, and each pilot built its own "roll back, inspect again, refuse with a note" path. With this story the shared
code gives the app the library's standing for that case through one documented path (D1), and the vault format says
exactly what that path may change.

**Why this priority**: All three pilots reported it. It is the one place where a library the app refuses may still
have been changed, and each app handling it alone is the kind of special case the stop and check exists to remove.

**Independent Test**: Build a library with a hot rollback journal from made-up data, at each standing (part way,
complete, newer, another set, never migrated), and confirm that the app learns the standing through the shared path,
that every file is as D1 says, and that a refused library's committed content is unchanged.

**Acceptance Scenarios**:

1. **Given** a library with a hot rollback journal that the app accepts, **When** the app follows the shared path,
   **Then** it gets the library's standing and an open library, and the journal has been rolled back as row L13 says.
2. **Given** a library with a hot rollback journal that is newer than the app's set, or belongs to another set,
   **When** the app follows the shared path, **Then** it learns the standing and refuses, and the only change to the
   files is SQLite's rollback, which the result reports (D1).
3. **Given** a library with a hot rollback journal and a key check that doesn't match, **When** the app follows the
   shared path, **Then** nothing is rolled back and the app gets "needs repair" as rows L12 and L14 say today.
4. **Given** a log without its index (the other reason a library needs repair), **When** the app inspects it,
   **Then** the result is as today; this story covers rollback journals only.

---

### User Story 2 - "Busy" means the same thing everywhere (Priority: P1)

An app inspects and opens its library, and then migrates it. Another process takes the write lock in between. Today
inspecting and opening would have said "busy", but the migration runner returns a raw SQLite error, so each app reads
SQLite's codes to find out. With this story the runner says "busy" the same way inspecting and opening do.

**Why this priority**: Two pilots mapped SQLite codes by hand to get this, and a missed code turns "try again later"
into "damaged". Telling the person their library is damaged when it is only busy invites them to delete it.

**Independent Test**: Hold a library's write lock from a second process, run each runner operation (migrate, check
progress) against it, and confirm each reports busy, with no step applied and no file changed.

**Acceptance Scenarios**:

1. **Given** another process holds the write lock, **When** the app migrates and the runner's lock wait runs out,
   **Then** the result is busy, and the library is as it was before the call.
2. **Given** another process holds the write lock while a migration step runs, **When** the step can't write, **Then**
   the result is busy and names the step, and the library is as it was after the step before.
3. **Given** creating a library whose migration reports busy, **When** creating returns, **Then** its result says
   busy through the migration it carries, and nothing is published.

---

### User Story 3 - An app gets a category, not SQLite's error (Priority: P2)

When the runner or creating fails for a reason outside the app's control, the app gets a category from a small,
fixed set (such as read-only, out of space, damaged, or other; busy has its own result) that it can turn into a
message, without reading SQLite's codes or carrying SQLite's error types (D3).

**Why this priority**: It finishes what spec 010 started for creating (P10). It matters less than busy because
the other categories need the same answer from the app: tell the person and stop.

**Independent Test**: Make each category happen against a made-up library (a lock held, a read-only file, a full
disk, a damaged page), and confirm the category is exact and the error's text names no path, key, SQL or content.

**Acceptance Scenarios**:

1. **Given** any runner or creating failure caused by SQLite, **When** the app reads the result, **Then** it can tell
   its category without matching SQLite's numeric codes itself.
2. **Given** any such failure, **When** the app prints the error or its debug form, **Then** neither includes a path,
   key, SQL text or any value read from the library.

---

### User Story 4 - Only one process decides about a library at a time (Priority: P2)

An app has more than one process that can touch its library: a second window on the Mac, a widget or extension on the
iPhone, or a command-line tool beside an app. Before it inspects, creates, repairs or removes its library, it takes the
shared lease on the library's path. A second process that asks while the first holds it waits up to a limit or is
told the library is busy. A process that holds the library open can hold the lease in a shared way, so another
process can't remove the library under it (D4).

**Why this priority**: The format already says inspecting and opening rely on the app serializing its launch, and
spec 010 left that to each app. ldgr and kora each built their own lock files to do it, and every app with a reset
needs the same. A mistake here is a library removed while another window has it open.

**Independent Test**: From two processes, take the lease on the same path in each combination (exclusive and
exclusive, exclusive and shared, shared and shared), and confirm which waits, which is told busy, and that a process
stopped while holding it releases it.

**Acceptance Scenarios**:

1. **Given** one process holds the lease exclusively, **When** a second asks for it, **Then** the second waits up to
   the limit it gave, then is told busy. Nothing about the library changes.
2. **Given** one process holds the lease shared while its library is open, **When** a second asks for it
   exclusively, such as to remove the library, **Then** the second is told busy.
3. **Given** a process holding the lease stops without releasing it (killed or crashed), **When** another process
   asks, **Then** it gets the lease; a stopped process never leaves it held.
4. **Given** the lease's file is there and no process holds it, **When** the app inspects the path, **Then** the
   lease's file is neither a library file nor a leftover, so it never makes the path look like a library.
5. **Given** no library has ever been at the path, **When** the app takes the lease, **Then** it can, so the first
   launch is serialized too.

---

### User Story 5 - An app can see and clean up its own Keychain items without a prompt (Priority: P2)

An app asks whether a key item exists without the system asking for Face ID, so it can decide whether to offer
unlocking with the device. It lists its own items under one service and access group, to find an item no library
names any more or to count its test items. And during a reset the person asked for, it removes its items (D5).

**Why this priority**: All three pilots kept their own Keychain queries beside `KafkadeKeychain` for this, which is
the platform code `KafkadeKeychain` exists to hold. Asking whether an item exists by reading it shows a Face ID
prompt, or makes a key that needs Face ID look missing, and an app that thinks a key is missing must never create a
new library over the old one.

**Independent Test**: In the Simulator, and on the Mac, save items with each availability and Face ID setting, then
check each exists without a prompt, list them, and remove them; then run the same against the test double, which must
agree.

**Acceptance Scenarios**:

1. **Given** an item that needs Face ID, **When** the app asks whether it exists, **Then** the answer is "exists",
   with no prompt, and no secret is read.
2. **Given** no item with that name, **When** the app asks, **Then** the answer is "missing".
3. **Given** the device is locked and the system can't say, **When** the app asks, **Then** the answer is "not
   available now", never "missing".
4. **Given** items under the app's service and access group and items under others, **When** the app lists its
   service, **Then** it gets the names of its own items only, and never any item's bytes.
5. **Given** a reset the person confirmed, **When** the app removes its items, **Then** each item under that service
   and access group is gone and items under any other service or group are untouched.
6. **Given** the test double, **When** an app's tests run the same calls, **Then** the double answers as the real
   Keychain does, including "not available now".

### Edge Cases

- A hot rollback journal beside a key check that is missing or newer: no rollback happens without a matching key
  check, as today (row L14).
- A hot rollback journal whose rollback fails part way, such as on a full disk: the result says what was done, and the
  library is never reported as fine.
- A process stopped during the shared path for a hot journal (D1): the next launch finds either the same hot journal,
  or a rolled-back library, never a library in between.
- Busy during the runner's progress check, which only reads: reported as busy, like a write.
- An app that set its own lock wait, or a custom busy handler: the runner keeps its current rule (it uses the app's
  wait, or 5 seconds if none) and reports busy when that runs out.
- The lease on a network or synced folder where the system's file locks don't hold across machines: the lease is for
  processes on one device, and the documentation says so.
- The lease's file removed by something else while held: the plan says how the lease notices or why it can't happen.
- The lease and the app's own older lock files during a move: both may be held for one release; nothing requires an
  app to delete its own.
- A Keychain item saved under the right name but a different access group: neither listed nor removed.
- An app's service holding items for many libraries: listing returns every one, never a truncated list.
- Removing during a reset when one item can't be removed (the device locked): the result says which failed, and the
  app's reset doesn't report success.

## Requirements *(mandatory)*

### Functional Requirements

#### Hot rollback journals (M1)

- **FR-001**: An app MUST be able to learn the standing of a library behind a hot rollback journal through one shared,
  documented path, without reading SQLite's journal itself (D1).
- **FR-002**: That path MUST roll nothing back unless the key check matches, as rows L12 to L14 say today.
- **FR-003**: A library the app refuses on that path MUST end with its files exactly as D1 decides, and the result
  MUST say whether a rollback was made.
- **FR-004**: That path MUST NOT read or decrypt SQLCipher pages outside SQLite (spec 010 D3, option A
  refused), or add `unsafe` code outside the key module (spec 005, P1).
- **FR-005**: The vault format's local library rows MUST state what this path may change, with new rows for each
  outcome, before the code changes.

#### Busy and error categories (M2, M3)

- **FR-006**: Every runner operation MUST report busy as its own result, whether it happens before a step, during a
  step, or while checking progress. A busy result during a step MUST name the step.
- **FR-007**: Creating MUST carry a busy migration through as busy, as FR-006 says.
- **FR-008**: Every failure that comes from SQLite and that the package reports, from the runner, creating, opening
  or inspecting, MUST give the app a category from a small fixed set (D3).
- **FR-009**: Errors, messages and debug forms from these packages MUST NOT include a path, key, SQL text, or a
  value read from a library.
- **FR-010**: The migration runner's existing refusals (another set, ahead, unmarked, read-only, invalid set) MUST
  keep their meaning.

#### The lease (M4)

- **FR-011**: `kafkade-store` MUST offer a lease on a library's path, held across processes on one device, in an
  exclusive way and a shared way (D4).
- **FR-012**: Taking the lease MUST either succeed, wait up to a limit the app gives, or report busy. It MUST never
  block without a limit.
- **FR-013**: A process that stops for any reason MUST stop holding the lease, with nothing left to clean up by hand.
- **FR-014**: The lease's file, if it has one, MUST be named in the vault format, MUST be neither a library file nor a
  leftover, and MUST NOT be removed by the package while anything may hold it.
- **FR-015**: Taking the lease MUST work where no library has ever been, and MUST NOT create the library's folder.
- **FR-016**: The lease MUST NOT read or need the library's key, so a Protected app can take it before unlocking.
- **FR-017**: The documentation MUST say which calls an app makes while holding the lease exclusively (inspect,
  create, repair, remove) and when it holds it shared (while open), replacing the current "serialize your launch"
  rule with a mechanism.

#### Keychain (M5)

- **FR-018**: `KafkadeKeychain` MUST answer whether an item exists without showing a prompt and without reading its
  bytes, with "exists", "missing", "not available now", or a failure code. An item that needs Face ID MUST be
  reported as existing.
- **FR-019**: `KafkadeKeychain` MUST list the names of the items under one service and access group, completely, and
  never return any item's bytes.
- **FR-020**: `KafkadeKeychain` MUST let an app remove its items under one service and access group, as D5 decides,
  and MUST NOT touch items under any other service or group.
- **FR-021**: `KafkadeTestSupport`'s Keychain double MUST support each new call, including making it fail, and its
  conformance checks MUST cover them, so the double and the real Keychain agree.
- **FR-022**: These calls MUST NOT decide what a missing or existing item means for a library. That stays in the
  app's Rust code, and no shared code creates, resets or replaces a library because an item is missing.

#### Release

- **FR-023**: The changes ship together in one release, with `CHANGELOG.md` and "Using a release in an app" saying
  what each app changes, and an entry in `security/affected.json`.

### Key Entities

- **Standing behind a journal**: where a library behind a hot rollback journal stands against the app's set, and
  whether reaching it rolled the journal back.
- **Busy**: a result shared by inspecting, opening, creating and the runner.
- **Error category**: one of a small fixed set of reasons a call failed for reasons outside the app.
- **Lease**: a hold on a library's path, exclusive or shared, held by one process and released when it ends or stops.
- **Item listing**: the names of an app's Keychain items under one service and access group.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every standing in the test matrix, an app learns a hot-journal library's standing through the
  shared path, and the files after each refusal match D1 exactly, in 100% of the format's new rows.
- **SC-002**: With another process holding the write lock, every runner operation reports busy and none reports a
  database error, in 100% of the busy tests on macOS, Linux and Windows.
- **SC-003**: No error text or debug form from the store or the runner contains a made-up path, key, SQL text or
  library content, checked with the shared secrecy check.
- **SC-004**: In two-process tests of every lease combination, at most one process holds the lease exclusively at any
  time, a killed holder releases it, and no wait goes past its limit.
- **SC-005**: Checking that a Face ID item exists shows no prompt and reports it as existing, in the Simulator and on
  the Mac.
- **SC-006**: rook, ldgr and kora each remove their own lock files, SQLite-code mapping and Keychain queries for
  these cases when they adopt the release, and pass the shared checks without them. Recorded in each pilot's report.

## Assumptions

- The pilots' reports on #25 are complete for M1 to M5 as of 2026-12-30; kora's PRs 2 and 3 may add to M5.
- The lease is for processes on one device. Two devices sharing a folder through a sync service are out of reach of
  file locks, and sync is Phase 3.
- Apps run their own Keychain code only on Apple systems; nothing here is needed on Linux or Windows except the store
  changes and the lease.
- The release is `v0.4.0`, a minor release that breaks callers, as `v0.3.0` did (conventions, "Releases").
- The other stop-and-check items (M6 to M11 and O1 to O21) are separate work.

## Traceability *(mandatory)*

- **Release requirements**: None in a release contract yet. Serves [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys),
  "Stop and check: if any needed special cases, fix the shared design first", and its exit, "all seven active apps
  encrypt by default through the shared code and pass the shared checks".
- **Issue**: #25 (the stop and check). No issue of its own yet.
- **Related ADRs**: None. Specs [005](../005-store-safe-opening/spec.md) (P1, no new `unsafe`),
  [007](../007-swift-keychain-protection/spec.md) and [010](../010-store-inspect-create/spec.md) (D3, R3).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Inspecting a hot rollback journal | Reports `Database::NeedsRepair(RollbackJournal)` with no header, and changes nothing | [`inspect.rs:118`](../../crates/kafkade-store/src/inspect.rs), [`outcome.rs:52`](../../crates/kafkade-store/src/outcome.rs) |
| Reading behind a hot journal without a rollback | Refused: reading SQLCipher's journal pages is close to inventing cryptography; an in-memory rollback needs a custom VFS in `unsafe` code | spec 010 D3, [research R3](../010-store-inspect-create/research.md#r3-spec-d3-option-b-rolling-back-a-copy-in-memory) |
| Opening with repair allowed | Rolls a hot journal back before the app can classify the library (row L13) | [vault format, Local library](../../docs/vault-format.md#local-library) |
| Busy in inspecting and opening | `OpenError::Busy` for `SQLITE_BUSY` and `SQLITE_LOCKED`, with no lock wait | [`open.rs:260-273`](../../crates/kafkade-store/src/open.rs) |
| Busy in the runner | Waits the app's lock wait, or 5 seconds, then returns `StoreError::Database` or `StepFailed` carrying `rusqlite::Error` | [`runner.rs:241-258`](../../crates/kafkade-store/src/runner.rs), [`error.rs:23-30`](../../crates/kafkade-store/src/error.rs) |
| Errors from SQLite | `OpenError::Database(i32)` carries the extended code only; `StoreError` carries `rusqlite::Error`, and `CreateError::Migration` carries a `StoreError` | [`outcome.rs:141-169`](../../crates/kafkade-store/src/outcome.rs), [`outcome.rs:231`](../../crates/kafkade-store/src/outcome.rs) |
| Serializing launch | A documented rule only: the app makes sure nothing else touches the library while it decides, and creates one at a time | [vault format](../../docs/vault-format.md#local-library) "Creating" and "Inspecting", [conventions](../../docs/conventions.md#using-a-release-in-an-app) |
| Pilots' own locks | ldgr keeps `.create.lock` and `.open.lock`; kora keeps its own lock file | ldgr spec 003 S2, kora spec 006 P11 |
| `KafkadeKeychain` | `save`, `read` and `delete` of one named item; no exists, list or remove-all | [`KeychainStore.swift`](../../swift/Sources/KafkadeKeychain/KeychainStore.swift) |
| Pilots' own Keychain queries | rook (Debug-only, tests) and ldgr (attributes-only exists, list for reset) query the Keychain directly | rook spec 009 R9, ldgr spec 003 S13 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: No byte of any saved format changes. The vault format gains rows for the
  hot-journal path (D1) and names the lease's file (D4). Each is a format change needing the maintainer's approval first, with tests for the rows that must be refused.
- **Encryption, keys, and secrets**: Nothing decrypts outside SQLite and SQLCipher. The lease never needs a key.
  Keychain listing and the exists check never return or read an item's bytes. No shared code creates, resets or
  replaces a library because a key is missing.
- **Interruption and recovery**: A stop during the hot-journal path leaves either the journal or a rolled-back library.
  A stop while holding the lease releases it. A stop during an app's reset
  leaves the items not yet removed, which the next reset lists again.
- **Privacy**: Errors carry categories and step names only. Keychain item names hold a library id in hexadecimal, as
  today; listing returns only the app's own names. No telemetry.

## Out of scope

- M6 to M11 and O1 to O21 on the stop-and-check list, including the access-group helper (M6) and reading a header
  without the key (O6).
- A log without its index (`RepairReason::LogIndex`): unchanged.
- Making inspect, create or open require the lease (D4 option A); this spec offers it.
- Removing a library: there is no shared remove yet; the lease is what an app's own reset holds.
- Leases across devices, and anything about sync (Phase 3).
- Android and Windows Keychain equivalents.

## Decisions

### D1: How an app learns the standing behind a hot rollback journal (M1)

- **Options**:
  - **A: Roll back a copy.** Copy the database and journal, still encrypted, to a leftover beside the library, let
    SQLite roll back the copy, read its header, and remove it. The library itself is untouched, so a refusal changes
    nothing. It writes the library's size again in ciphertext, needs free space, adds a leftover name to the format,
    and must copy without opening the database outside SQLite in a way that releases the locks of connections the
    process holds (the bug `v0.3.0` fixed); the plan must show a route, or this option fails.
  - **B: Roll back, then classify, in one shared call.** With a matching key check, the shared code rolls the journal
    back (row L13), classifies before anything else writes, and returns the standing with "rolled back". A refused
    library has had only SQLite's own rollback, which restores its last committed content but not its exact bytes
    (kora P19). The format's rule that refusals change nothing gains one written exception. No copy and no new file.
  - **C: Leave it**, and document the pattern the pilots use (spec 010 D3 stands).
- **Recommendation**: **B**. It covers what all three pilots needed with one shared, tested path, writes no extra copy
  of the library, and the rollback is the recovery SQLite would make on any open. **A** is the choice if a refused
  library must stay byte for byte untouched, and only if planning shows a safe copy.
- **Status**: Decided by the maintainer on 2026-12-30: **B**, roll back, then classify, in one shared call

### D2: Where busy appears in the runner's results (M2)

- **Options**:
  - **A: A `Busy` result of its own**, for SQLite's busy and locked codes wherever they happen, naming the step when
    it happens during one.
  - **B: Keep the variants**, and add a way to ask whether an error is busy.
- **Recommendation**: **A**. It matches `OpenError::Busy`, and an app can't miss it by matching only some variants.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, a `Busy` result of its own

### D3: What the runner's other SQLite failures carry (M3)

- **Options**:
  - **A: SQLite's extended code only**, as `OpenError::Database(i32)` does; `rusqlite::Error` leaves the public
    errors. Breaking, and the app still reads codes.
  - **B: A category**, from a fixed set (read-only, out of space, damaged, I/O, other), next to the cause the
    error carries today. Not breaking, but SQLite's error, and whatever text it holds, stays in the debug form.
  - **C: Both**: the extended code and a category, and no `rusqlite::Error`.
- **Recommendation**: **C**. One shape for every error in the package, categories for the app's messages, the code
  kept for diagnosis, and no SQL text or values in any error.
- **Status**: Decided by the maintainer on 2026-12-30: **C**, the extended code and a category, and no `rusqlite::Error`

### D4: What the lease is (M4)

- **Options**:
  - **A: Required**: inspect, create and open take a held lease, and an open library keeps it shared until closed.
    Apps can't forget it, but it breaks every call again right after `v0.3.0`.
  - **B: Offered**: a lease on a library's path, exclusive or shared, held through a file the format names beside the
    library and the system's file locks; the existing calls don't change, and the documentation says when to hold it.
  - **C: None**: keep the documented rule.
- **Recommendation**: **B**. It replaces both pilots' own locks with one tested mechanism, without breaking calls that
  just changed; making it required can follow once every app holds it.
- **Status**: Decided by the maintainer on 2026-12-30: **B**, a lease offered, exclusive or shared; existing calls don't change

### D5: How an app removes its Keychain items (M5)

- **Options**:
  - **A: One call removes every item** under a service and access group.
  - **B: List, then remove each item by name**, with no single call that removes everything.
- **Recommendation**: **B**. The same power with one sharp tool fewer: removing a key can lose a library, so each
  removal stays a named, deliberate call, and the app's reset already has the list.
- **Status**: Decided by the maintainer on 2026-12-30: **B**, list, then remove each item by name

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Spec | Accepted by the maintainer, with D1 to D5 as recommended. Planning isn't implementation |
| 2026-12-30 | Spec amendment | Accepted by the maintainer: wording only, from the analysis (I1, I3). Busy is its own result, not a category, and FR-008 covers every SQLite failure the package reports, as D3 intended |
