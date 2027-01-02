# Feature Specification: Remove a library, its leftovers and its lease's file safely

**Feature Branch**: `013-store-remove-library`

**Created**: 2027-01-01

**Status**: Accepted on 2027-01-01, with D1 to D3 as recommended. Implemented on 2027-01-01 (#68, with the Windows
fix #69), and released as `v0.4.1` on 2027-01-01 (#70, GitHub release, immutable)

**Input**: User description: "for the shared library-folder removal"

A requirement that rests on a decision names it, such as (D1). The [vault format](../../docs/vault-format.md#local-library)
is the contract: this spec links to it and doesn't restate it. Where they disagree, it wins and this spec is wrong.
This feature changes the format's text and adds rows to it, so that change goes there first, with the maintainer's
approval (FR-012).

Words used here:

- **`kafkade-store`**: the shared Rust package for storage: creating, opening and inspecting a library, and its
  lease ([spec 010](../010-store-inspect-create/spec.md), [spec 011](../011-pilot-fixes-store-keychain/spec.md)).
- **Library**: an app's encrypted database on the device. Its **library files**, **leftovers** and **lease's file**
  are the store's names beside it, as the vault format defines them; every other name in its folder is the app's.
- **Lease**: a hold on a library's path, across processes on one device, exclusive or shared
  ([spec 011](../011-pilot-fixes-store-keychain/spec.md), D4). Taking it may create the lease's file.
- **Removing a library**: deleting its library files and leftovers, and then its lease's file, so nothing of it is
  left at its path. It is what an app does on a reset the person confirmed, when a restore replaced the library, or
  when it discards a candidate or an unfinished first launch.
- **The stop-and-check item**: item 1 of the [summary after the pilots moved to `v0.4.0`](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289121479)
  on #25. rook (case 1) and kora (P26) each wrote their own removal of the lease's file, and ldgr removes the
  library files by exact name for its reset; the format says nothing in the store removes the lease's file (row
  L35), so each app works around the store.

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call `kafkade-store`, and through them the person whose library must be gone
when they asked for it to go, and must never be half-removed in a way that later opens, or removed while another
process of the app is using it.

### User Story 1 - An app removes a library in one shared step (Priority: P1)

The person confirms a reset, or a restore has replaced the library, or an app discards an unfinished first launch.
The app holds the library's lease exclusively, removes its own files beside the library, and asks the store to remove
the rest. The store removes the library files and leftovers, then the lease's file, in an order that never leaves
something that opens as the library, and says what it removed.

**Why this priority**: All three pilots remove libraries, and each wrote the order and the exact names itself. It
decides whether a person's data is really gone, and whether an interrupted removal can be finished.

**Independent Test**: Build folders from made-up data with every combination of library files, leftovers, the lease's
file, app files and look-alike names; remove each while holding the lease exclusively, and check that exactly the
store's names are gone, every other name remains, and the result says what happened.

**Acceptance Scenarios**:

1. **Given** a library with its key check, journal files and leftovers, and the app holding its lease exclusively,
   **When** the app removes it, **Then** none of the store's names remain at the path, and the store reports the
   library removed.
2. **Given** the same library with the app's own files beside it, **When** the app removes it, **Then** the app's
   files remain, untouched, and so does every look-alike name that isn't exactly a store name.
3. **Given** a folder that holds only the lease's file, **When** the app removes the library, **Then** the lease's
   file is gone and the store reports that there was no library.
4. **Given** nothing of the library at the path, **When** the app removes it again, **Then** the store reports that
   there was no library, and changes nothing.

---

### User Story 2 - A removal that stops part way can be finished, and never leaves a library that opens (Priority: P1)

The app is killed, or the device loses power, in the middle of a removal. At the next launch the app inspects the path
as usual. What is left never opens as a library, never lets the app create a new library on top of it, and removing
again finishes the job.

**Why this priority**: Removal deletes several files one by one, and a stop between two of them is the normal case of
an interruption. A half-removed library that opens, or that an app mistakes for an empty path, would lose or mix data.

**Independent Test**: Stop a removal at every point between two of its steps, in a child process, from made-up data;
after each, inspect, try to open and try to create, then remove again and check the path is empty of store names.

**Acceptance Scenarios**:

1. **Given** a removal stopped after any of its steps, **When** the app inspects the path, **Then** it never reports
   a library that opens; either some library files are reported, or none are.
2. **Given** a removal stopped while any library file is still there, **When** the app tries to create a library at
   the path, **Then** creating is refused, as it is today for any library file at the path.
3. **Given** a removal stopped at any point, **When** the app removes the library again, **Then** it finishes, and
   nothing of the library is left.
4. **Given** a removal that reported the library removed, **When** the device loses power right after, **Then** none
   of the removed names comes back.

---

### User Story 3 - Removing the lease's file never lets two processes decide about one path at once (Priority: P1)

Another process of the app, such as a second window, a widget or an extension, is waiting for the lease, or starts
while the library is being removed. It must never end up holding a lease on a file that is no longer at the path
while a third process holds the lease on a new one, and it must never find half of a library.

**Why this priority**: The lease is what stops two processes deciding at once. Removing its file is the one act
that could defeat it, which is why the format forbids it today. Both apps that remove it now accept a gap because
each runs as one process; shared code can't assume that.

**Independent Test**: With child processes built from made-up data, remove a library while another process waits for
its lease, and while another starts taking it at each step of the removal; check that no two processes ever hold the
lease on the path at once, and that every waiter ends busy, refused, or holding the lease on the file at the path.

**Acceptance Scenarios**:

1. **Given** another process waiting for the lease, **When** the library is removed and the remover lets go,
   **Then** the waiter either holds the lease on the file now at the path, or is refused because the folder is gone,
   or is busy; it never holds a lease on a removed file.
2. **Given** a process that takes the lease while the remover still holds it, **When** the removal runs,
   **Then** that process waits, and after the removal finds no library at the path.
3. **Given** a process holding the lease shared, **When** an app tries to remove the library, **Then** it can't take
   the lease exclusively, the removal doesn't start, and nothing changes.

---

### User Story 4 - The library's folder goes too, when it is empty (Priority: P2)

rook removes a whole library folder after a restore, and kora removes a folder that holds only the lease's file
before starting again. Once the store's names and the app's own files are gone, the folder should go too, so folders
don't pile up and a first launch that expects one library folder finds one (D1).

**Why this priority**: Both rook and kora need it, but a folder left empty harms no data; it matters for tidiness and
for apps that count library folders.

**Independent Test**: Remove libraries whose folders hold nothing else, the app's files, a look-alike name, or a
subfolder, with and without asking for the folder to go; check the folder goes only when it was left empty and the
app asked.

**Acceptance Scenarios**:

1. **Given** a folder that holds only the library's names, **When** the app removes the library and asks for the
   folder to go, **Then** the folder is gone.
2. **Given** a folder that still holds any other name, **When** the app asks for the folder to go, **Then** the folder
   and that name remain, and the store reports that the folder was kept.
3. **Given** another process that took the lease in the folder after the lease's file was removed, **When** the store
   tries to remove the folder, **Then** the folder remains with that process's lease file, and the store reports that
   the folder was kept.

---

### Edge Cases

- **A lease for another path**: can't happen. The removal takes the library's path from the lease it is given, so
  there is no second path to disagree with.
- **A link among the names**: a library file, the lease's file or the folder is a symbolic link. The store removes the
  link itself, never what it points to, and never follows a link out of the folder.
- **A name the store can't remove**: a file is read-only, in use on Windows, or the folder denies deleting. The store
  stops at that name, removes nothing after it, and reports which kind of name it couldn't remove; removing again
  after the cause is fixed finishes (User Story 2).
- **A connection to the library open without the lease**: the format already requires every connection to be under
  the lease. If an app breaks that rule, a removal on Linux or macOS would delete files an open connection still
  uses, and on Windows it fails at that file. What the store checks beyond the rule is D3.
- **The database in write-ahead-log format, with its log and index**: all are library files and are removed like the
  rest.
- **The lease's file held by this process in another lease**: the lease allows one holder per path in a process, so
  the app already holds every hold it has; removal takes the one it is given.
- **Windows**: the lease's file can't be removed while it is held, because it is opened without delete sharing
  ([spec 011, research R5](../011-pilot-fixes-store-keychain/research.md#r5-the-leases-mechanism-spec-d4)). The store
  must still remove it, and only when no one holds it, with the same guarantees as on Linux and macOS.
- **An app group container on iOS**: removing needs the lease exclusively, as any other decision does; the conventions
  already cover suspension.
- **A Protected app**: removing needs no key, like taking the lease. Whether to remove without the password is the
  app's rule.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `kafkade-store` MUST offer a way to remove a library at a path, which removes exactly its library files
  and leftovers and then its lease's file, and no other name.
- **FR-002**: Removing MUST happen only while the caller holds the library's lease exclusively, given to the removal;
  the removal MUST take the library's path from that lease, so it can't remove another path, and MUST refuse a lease
  held shared before anything changes (D2).
- **FR-003**: Removing MUST remove the library's names in an order such that, if it stops after any step, inspecting
  never reports a library that opens, creating at the path is refused while any library file remains, and removing
  again finishes.
- **FR-004**: The lease's file MUST be the last store name removed, and MUST be removed only while no one else can
  hold the lease on it.
- **FR-005**: After the removal, no process MUST be able to hold the lease on a file that is no longer at the path
  while another process holds the lease on the file at the path.
- **FR-006**: Removing MUST report what it did: the library was removed, or there was no library, and whether the
  folder was removed or kept; and, if it stopped, which kind of name it couldn't remove and why, as a category.
- **FR-007**: When the app asks, removing MUST remove the library's folder if, and only if, the folder is empty once
  the store's names are gone; otherwise it MUST keep the folder and report it kept (D1).
- **FR-008**: Once removing reports success, the removed names MUST stay removed across a power loss. On Windows,
  where a folder can't be synced, it relies on the file system's own journal, as creating does.
- **FR-009**: Removing MUST NOT follow links: a name that is a link is removed as a link, and nothing outside the
  folder is touched.
- **FR-010**: Removing MUST need no key, open no database, and never read a library's content.
- **FR-011**: Removing MUST keep FR-003 to FR-005's guarantees on Linux, macOS and Windows, and the store's tests
  MUST run there. Only whether the lease's file or the folder is reported kept, when another process takes the lease
  during the removal, may differ between them.
- **FR-012**: The vault format MUST say that the store removes a library and its lease's file only through this
  removal, replacing "The store never removes it" and row L35's "nothing in the store removes it", and MUST gain rows
  for removal, including ones that must be refused. The maintainer approves that text before any code.
- **FR-013**: Every new row MUST be a test in the SQLCipher build that builds its case from made-up data and checks its
  exact result, as the existing rows are.
- **FR-014**: The conventions MUST say how an app removes a library: take the lease exclusively, close its own
  connections, remove its own files, then call the removal; and MUST drop "never remove the lease's file" in favour of
  that.
- **FR-015**: Removing MUST log nothing, and its results MUST hold no path, file content, key or library id beyond
  what the app passed in.

### Key Entities

- **Removal**: one request to remove the library at a path, made with an exclusive lease on that path, and whether the
  folder should go too.
- **Removal result**: removed, or nothing there; and the folder removed, kept, or not asked for.
- **Removal failure**: the kind of name that couldn't be removed (library file, leftover, lease's file, folder) and a
  category for why, such as in use, permission, or input/output.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every folder state the tests build, a removal leaves none of the store's names and every other name,
  on Linux, macOS and Windows.
- **SC-002**: For a removal stopped at each of its steps, no state opens as a library, creating is refused while any
  library file remains, and one more removal leaves none of the store's names.
- **SC-003**: Across repeated runs with other processes waiting for or taking the lease at each step, no two processes
  ever hold the lease on the path at once, and no waiter holds a lease on a removed file.
- **SC-004**: Each new format row has a test with its exact result, including each row that must be refused, and all
  pass in the SQLCipher build on the three systems.
- **SC-005**: rook, kora and ldgr each replace their own removal of library files and the lease's file with the shared
  one when they adopt the release, recorded in their pilot reports.

## Assumptions

- The lease already checks, once it holds a lock on Linux and macOS, that the path still names the file it locked,
  and tries again if not; on Windows the lease's file can't be removed or renamed while held
  ([spec 011, research R5](../011-pilot-fixes-store-keychain/research.md#r5-the-leases-mechanism-spec-d4)). This spec
  relies on both.
- Removing the app's own files, Keychain items and anything else outside the store's names stays the app's job, under
  the same lease.
- Deleting files doesn't erase their bytes from the storage; an encrypted library whose key is gone is what makes
  removed data unreadable. Forgetting the key is the app's part of a reset.
- No app has real data, so nothing needs carrying over.
- The release is the maintainer's choice. The removal adds to the store's interface and breaks nothing, so before 1.0
  it raises the last number (conventions, "Releases").

## Traceability *(mandatory)*

- **Release requirements**: None in a release contract yet. Serves [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys),
  "Stop and check: if any needed special cases, fix the shared design first", and its exit, that every active app
  encrypts by default through the shared code and passes the shared checks.
- **Issue**: #25 (the stop and check, item 1 of the [summary](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289121479)).
  No issue of its own yet.
- **Related ADRs**: None. Specs [010](../010-store-inspect-create/spec.md) (names beside a library, creating) and
  [011](../011-pilot-fixes-store-keychain/spec.md) (D4, the lease).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Removing a library | No call in `kafkade-store`; only creating removes its own leftovers | [`files.rs`](../../crates/kafkade-store/src/files.rs), [`create.rs`](../../crates/kafkade-store/src/create.rs) |
| The lease's file | "The store never removes it"; row L35: "nothing in the store removes it" | [vault format, Local library](../../docs/vault-format.md#local-library) |
| Conventions | "Never remove the lease's file, nor the library's folder while another process of the app may hold the lease" | [conventions](../../docs/conventions.md#using-a-release-in-an-app) |
| A replaced lease's file | On Linux and macOS, once locked, the lease compares the file it holds with the path and tries again if they differ; on Windows the file is opened without delete sharing | [`lease.rs`](../../crates/kafkade-store/src/lease.rs), spec 011 research R5 |
| rook | Takes the lease exclusively, removes the library's files, then removes `<database>.lease` and the folder, only when nothing else is left; accepts the gap because it is one process | rook `apple/Rook/RecoveryStorage.swift`, rook spec 013 research R3, pilot report case 1 |
| kora | Exports a hold on the lease; Swift removes the lease's file and the empty folder while holding it, before starting again | kora `crates/kora-store/src/store.rs` (`FolderHold`), `apple/KoraKit/Sources/KoraKit/LibraryVault.swift`, spec 008 plan Revision 2, P26 |
| ldgr | Its reset removes the library's files and leftovers by exact name from `LibraryPaths`, and its own files, and leaves the lease's file | ldgr pilot report, "kafkade-core v0.3.0" |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: No byte of any saved format changes. The vault format's text about the lease's
  file changes, and it gains rows for removal (FR-012), which needs the maintainer's approval first, with tests for the
  rows that must be refused.
- **Encryption, keys, and secrets**: Removing needs no key and reads nothing. It never creates, resets or replaces a
  library; it only removes one the app asked to remove, under an exclusive lease. Forgetting the key stays the app's.
- **Interruption and recovery**: A stop at any point leaves a state that never opens as a library and that removing
  again finishes (FR-003). A stop while holding the lease releases it.
- **Privacy**: No logs. Results carry categories and which kind of name, not paths or content. No telemetry.

## Out of scope

- Removing the app's own files, or choosing which library to remove; that is the app's policy.
- Secure erasure of deleted bytes.
- Turning a lease from exclusive to shared, or the other way (kept out on purpose, spec 011 research R5).
- The conventions' other docs items from the stop-and-check summary (items 2 to 6), and items 7 to 9.
- #59, the testkit scan and the lease's file on Windows.
- Removing backups, the iCloud copy, or anything about sync (Phases 2 and 3).

## Decisions

### D1: Whether the store removes the library's folder

- **Options**:
  - **A: On request, only when empty.** After the store's names are gone, the store removes the folder if the app asked
    and nothing else is in it; otherwise it keeps it and says so.
  - **B: Never.** The store stops at the lease's file, and the app removes the empty folder itself.
- **Recommendation**: **A**. rook and kora both need the folder gone, and removing it last, in the same call, is what
  stops a folder with a new process's lease file from being removed. With **B**, each app repeats that check.
- **Status**: Decided by the maintainer on 2027-01-01: **A**, on request, only when empty

### D2: How the removal knows the caller holds the lease

- **Options**:
  - **A: The app gives its exclusive lease to the removal**, which checks it is for the same path and keeps it until
    it has removed the lease's file. The app removes its own files first, under that same lease.
  - **B: The removal takes the lease itself**, with the app's wait. Simpler to call, but the app then can't remove its
    own files under the same hold before the store removes the lease's file.
- **Recommendation**: **A**. It makes removing without the lease impossible to write, and keeps one hold from the app's
  first deletion to the last.
- **Status**: Decided by the maintainer on 2027-01-01: **A**, the app gives its exclusive lease to the removal

### D3: What the store checks beyond the lease before removing

- **Options**:
  - **A: The lease only.** The format already requires every connection to be under the lease; the store relies on it,
    and the documentation says what breaking it does.
  - **B: Also ask SQLite whether any connection holds the database**, without a key, and refuse as busy if one does.
    Catches an app that broke the rule, if SQLite can tell without the key; planning must show it can, or this option
    fails.
- **Recommendation**: **A**, unless planning finds **B** cheap and reliable on all three systems. One rule, already
  tested, is easier to keep true than a second check that may not see every case.
- **Status**: Decided by the maintainer on 2027-01-01: **A**, the lease only

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2027-01-01 | Spec | Accepted by the maintainer, with D1 to D3 as recommended. Planning isn't implementation |
| 2027-01-01 | Spec amendment | Accepted by the maintainer: wording only, from the analysis (I1, I2, U2). FR-002: the path comes from the lease; FR-008: Windows relies on the file system's journal; FR-011: the same guarantees, not always the same report |
