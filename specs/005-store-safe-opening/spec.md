# Feature Specification: Safe opening of an encrypted library in kafkade-store

**Feature Branch**: `005-store-safe-opening`

**Created**: 2026-12-27

**Status**: Implemented on 2026-12-27, and released as `v0.2.0` on 2026-12-27 (GitHub release, immutable). A Windows fix (plan Revision 2) was released in `v0.2.1` on 2026-12-28

**Input**: User description: "Start #19: run /speckit-specify for kafkade-store's safe opening of an
encrypted library (design.md "Safe opening", vault-format.md "Local library"), to be released with
kafkade-crypt as v0.2.0 (spec 004 D3)."

Built on 2026-12-27; see the [plan](plan.md#verification). A requirement that rests on a decision names it, such as (D1). The
[vault format](../../docs/vault-format.md#local-library) is the contract, and the
[design](../../docs/design.md#safe-opening) has the rules for opening: this spec links to them and
doesn't restate them. Where they disagree, they win and this spec is wrong. Two things this spec
needs aren't in the format yet (D1, D3); they go there first, with the maintainer's approval.

Words used here:

- **`kafkade-store`**: the shared Rust package for storage. Today it holds only the migration runner,
  released in 0.1.0.
- **Library**: an app's encrypted database on the device, with its key check beside it.
- **Database key**: the 32 bytes that encrypt the library. `kafkade-crypt` makes it (spec 004): random
  in Standard apps, derived from the vault key in Protected ones. The app hands it over as bytes.
- **Key check**: the small hint beside the database that helps tell a wrong key from a damaged file
  ([local library](../../docs/vault-format.md#local-library)). `kafkade-crypt` makes and compares it.
- **Journal**: the files SQLite keeps beside the database while it writes: a rollback journal, or a
  write-ahead log and its index. After a crash, one may hold changes that must be finished or undone
  before the database can be read.
- **Repair**: letting SQLite finish or undo what a journal holds. It writes to the database.
- **Refusal row**: a case that must be refused, with the exact result expected, as in the format's
  [records that must be refused](../../docs/vault-format.md#records-that-must-be-refused).

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call the package, and through them the person using the app,
whose library must never be lost or replaced because a check failed.

### User Story 1 - An app creates a new library (Priority: P1)

On first run, an app asks `kafkade-store` to create a library at a path with its database key. The
package checks that the database code is SQLCipher, recent enough and built as the app expects,
creates the encrypted database and its key check, and hands back an open library ready for the app's
migrations.

**Why this priority**: No pilot can encrypt through shared code without it, and creating is the only
moment a library may come into existence.

**Independent Test**: Create a library in an empty folder with a made-up key, close it, and read
the files back: the database is encrypted, nothing in it is readable without the key, and the key
check matches the key.

**Acceptance Scenarios**:

1. **Given** an empty folder and a 32-byte key, **When** an app creates a library, **Then** it gets an
   open, writable library, and the folder holds the encrypted database and a key check that matches
   the key.
2. **Given** a folder where the database, any of its journal files or its key check already exists,
   **When** an app creates a library there, **Then** it is refused and every existing file is
   unchanged.
3. **Given** creation interrupted at any step, **When** the app later opens the path, **Then** it
   finds either no library or a complete one, never a half-made file reported as damaged.

---

### User Story 2 - An app opens its library, and every failure is told apart (Priority: P1)

Each launch, the app opens the library with its key. The package refuses unsafe database code,
checks read-only first, proves the key by reading, compares the key check, and only then opens for
writing. When it can't open, it says which of the format's cases applies, and changes nothing.

**Why this priority**: This is the safeguard the whole design rests on: a misleading failure must
never lead an app to create, reset or replace a library.

**Independent Test**: Build each case of the format's key check table, and each refusal row, from
made-up data, open it, and compare the result and the bytes of every file before and after.

**Acceptance Scenarios**:

1. **Given** a library, its key check and the right key, **When** the app opens it, **Then** it gets
   an open, writable library.
2. **Given** no database at the path, **When** the app opens it, **Then** the result is "not found",
   and no file is created.
3. **Given** a key that doesn't open the database and a key check that doesn't match it, **When** the
   app opens, **Then** the result is "probably the wrong key".
4. **Given** a key check that matches but a database that doesn't open, **When** the app opens,
   **Then** the result is "probably damaged", and the library is kept.
5. **Given** a missing, unreadable or newer key check and a database that doesn't open, **When** the
   app opens, **Then** the result is "wrong key or damage, unknown".
6. **Given** a database that opens but a key check that is missing, unreadable or doesn't match,
   **When** the app opens, **Then** the library opens and the result says the key check needs repair.
7. **Given** any result other than "opened", **When** the app reads it, **Then** nothing in the
   package creates, resets, replaces or deletes a library, and the database, its journal files and
   its key check are byte-for-byte unchanged, with no new file left behind.
8. **Given** database code that isn't SQLCipher, is older than the minimum, or uses another crypto
   provider than the app expects, **When** the app creates or opens, **Then** it is refused before
   any file is touched (D2).
9. **Given** a file that is an unencrypted SQLite database, an empty file, or not a database at all,
   **When** the app opens it, **Then** it is refused as "not an encrypted library", unchanged, and
   is never opened as a new or unencrypted library.

---

### User Story 3 - A journal must be repaired first (Priority: P2)

The app crashed while writing. The next open finds that the database can't be read without SQLite
first finishing or undoing what the journal holds. The package says so instead of repairing
silently. The app may then allow the repair, and the result says it happened.

**Why this priority**: It happens only after a crash, and nobody holds real data yet, but a silent
repair with the wrong key could damage a library that was fine.

**Independent Test**: Leave a journal behind by stopping a write part way, then open with and
without the repair allowed, with the right key and with a wrong one.

**Acceptance Scenarios**:

1. **Given** a library with a journal that must be repaired, **When** the app opens it, **Then** the
   result is "needs repair", and every file is unchanged.
2. **Given** that library, the right key and a matching key check, **When** the app opens it and
   allows the repair, **Then** the library opens, the result says it was repaired, and the data is as
   SQLite's own recovery leaves it.
3. **Given** that library and a key check that doesn't match or is missing, **When** the app allows
   the repair, **Then** no repair happens and every file is unchanged (D4).

---

### User Story 4 - An app repairs its key check (Priority: P2)

The library opened, but the key check was missing or didn't match. The app asks the package to write
a new key check from the key that just opened the database.

**Why this priority**: Without it, a later failure can't be told apart. It follows the first open,
and nothing is lost meanwhile.

**Independent Test**: Delete or change the key check, open, repair, and open again.

**Acceptance Scenarios**:

1. **Given** a library just opened with the result "key check needs repair", **When** the app asks
   for the repair, **Then** a new key check is written, and the next open matches.
2. **Given** a key check with a newer version than this build knows, **When** the app asks for the
   repair, **Then** it is refused, and the newer key check is left alone.
3. **Given** a library that wasn't opened in this session, **When** the app asks for the repair,
   **Then** it is refused.

---

### User Story 5 - The refusal rows prove the rules (Priority: P1)

Every case that must be refused becomes a refusal row in the format, and a test that builds that case
from made-up data and checks the exact result (D3).

**Why this priority**: The format promises it for every part it defines, and it is how a mistake
in the shared code is caught before it reaches seven apps.

**Independent Test**: Run the refusal-row tests in CI on the SQLCipher build and on a plain SQLite
build.

**Acceptance Scenarios**:

1. **Given** the refusal rows, **When** CI runs, **Then** every row has at least one test, and each
   gives exactly the result expected.
2. **Given** a build without SQLCipher, **When** any test creates or opens, **Then** it is refused,
   and no file is created.

### Edge Cases

- **Another process holds the library**, such as an app extension. The result is "busy", never
  damage and never wrong key.
- **A read-only check creates journal side files** of its own. They are removed again if they didn't
  exist before and are empty; files that existed before are never removed.
- **The folder can't be written.** Creating is refused; opening may still check read-only, then
  reports that it can't open for writing.
- **The key check exists but the database doesn't.** Opening says "not found". Creating is refused,
  because a key check is there (User Story 1, scenario 2); the app decides what to do.
- **A key that isn't 32 bytes.** Refused before any file is touched.
- **A database that belongs to another app or library** but uses the same key. It can't be told
  apart here; the migration runner's mark refuses another app's migrations afterwards.
- **The key held in memory.** It is wiped as soon as the package no longer needs it, and it never
  travels as SQL text.
- **A newer key check version.** Treated as doubtful in the table, reported as unsupported, and
  never rewritten.

## Requirements *(mandatory)*

### Functional Requirements

#### Rules for every operation

- **FR-001**: Creating and opening MUST be separate operations. Opening MUST NOT create any file, and
  nothing else in the package may create a library.
- **FR-002**: Before touching any file, the package MUST refuse unless the database code is SQLCipher,
  active, at least the minimum version, and using the crypto provider the app expects (D2).
- **FR-003**: The database key MUST be 32 bytes, applied as a raw key directly through SQLCipher's
  interface for keys, never as SQL text, and wiped after use.
- **FR-004**: The library MUST use SQLCipher 4 with a raw key, as the format says. The package MUST
  NOT offer any setting that weakens it or turns encryption off, and MUST NOT fall back to an
  unencrypted database.
- **FR-005**: No result, error, debug output or log MUST contain the key, the key check's bytes, the
  path, or library content.
- **FR-006**: The package MUST NOT create, reset, replace or delete a library, or delete a journal or
  key check, because of any check's result. No result MAY suggest doing so.
- **FR-007**: The package MUST contain no app names, schemas or app policy. The app supplies its id,
  its key, the path, its expected crypto provider (D2) and whether a repair is allowed.

#### Creating

- **FR-008**: Creating MUST be refused if the database, any of its journal files or its key check
  already exists at the path (D1).
- **FR-009**: Creating MUST make the encrypted database and its key check, using `kafkade-crypt` for
  the key check, and return an open, writable library.
- **FR-010**: Creating MUST be all or nothing from the app's point of view: if interrupted, opening
  later finds no library or a complete one. A library without its key check is complete; the open
  result then says the key check needs repair.

#### Opening

- **FR-011**: Opening MUST first check read-only: apply the key and read a page to prove it. If this
  fails, the database, its journal files and its key check MUST be byte-for-byte unchanged, and no
  file it created may remain.
- **FR-012**: Opening MUST compare the key check with the key, using `kafkade-crypt`, and give the
  result the [key check table](../../docs/vault-format.md#local-library) gives for each of its six
  rows, plus "not found".
- **FR-013**: Only after the read-only check succeeds MAY opening open the database for writing, and
  return it to the app.
- **FR-014**: A file that is an unencrypted SQLite database, empty, or not a database MUST be refused
  as "not an encrypted library", and never opened as a new or unencrypted one.
- **FR-015**: A library held by another process MUST give "busy", separate from every other result.

#### Journals and repair

- **FR-016**: If the database can't be read without first repairing a journal, opening MUST report
  "needs repair" and change nothing, whatever the journal mode.
- **FR-017**: A repair MUST happen only when the app allows it for that call, and only when the key
  check matches the key (D4). The result MUST say that a repair happened.

#### Key check repair

- **FR-018**: After a successful open whose result says the key check needs repair, the app MAY ask
  for a new key check made from the same key. The package MUST refuse this at any other time, and
  MUST NOT replace a key check whose version is newer than it knows.
- **FR-019**: The key check MUST be written so that an interruption leaves the old one or the new
  one, never a partial file.

#### Proof and release

- **FR-020**: Every case that must be refused MUST be a refusal row in the format, with at least one
  test that builds it from made-up data and checks the exact result (D3).
- **FR-021**: The tests MUST run in CI on the SQLCipher build and on a plain SQLite build, and
  **CI Pass** MUST require them.
- **FR-022**: The package MUST be released together with `kafkade-crypt`'s keys as `v0.2.0`, as
  [spec 004](../004-crypt-keys/spec.md#d3-when-it-is-released) decided, with an entry in
  [`security/affected.json`](../../security/affected.json) and in the changelog.

### Key Entities

- **Library**: an encrypted database at a path, its journal files, and its key check beside it.
- **Database key**: 32 bytes, from `kafkade-crypt`, held only while needed.
- **Key check**: a marker, version, salt and value derived from the database key; one file beside
  the database (D1).
- **Open result**: one of opened (with notes: key check needs repair, repaired), not found, probably
  the wrong key, probably damaged, wrong key or damage unknown, needs repair, busy, not an encrypted
  library, or unsafe database code.
- **Minimum SQLCipher version**: the oldest SQLCipher the package accepts (D2).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every refusal row, and every row of the key check table, gives exactly the expected
  result in CI.
- **SC-002**: For 100% of results other than "opened", the database, its journal files and its key
  check are byte-for-byte identical before and after, and no new file remains, checked
  automatically for every case.
- **SC-003**: Across the whole test suite, a library or key check comes into existence only through
  an explicit create or key check repair, and the package deletes no library file in any test.
- **SC-004**: On a build without SQLCipher, 100% of create and open attempts are refused and leave
  the folder empty.
- **SC-005**: Creation interrupted at every one of its steps leaves no library or one that opens;
  none is reported as damaged.
- **SC-006**: No result, error or debug text from any test contains any byte of the key, in raw,
  hexadecimal or Base64 form, or the path, checked automatically.
- **SC-007**: One end-to-end test, with made-up data, makes a key with `kafkade-crypt`, creates a
  library, runs migrations with the existing runner, writes, closes and reopens it; then gets
  "probably the wrong key" with another key, "probably damaged" after changing one page, and
  "key check needs repair" after deleting the key check, repairs it, and opens with a match.
- **SC-008**: All acceptance scenarios in User Stories 1 to 5 pass in CI under **CI Pass**, and
  `v0.2.0` is released with both packages.

## Assumptions

- No app holds real data ([roadmap](../../docs/roadmap.md)), so no app's existing database is carried
  over, and nothing unencrypted is converted. The format stays at version 0 for test data only until
  Phase 4.
- `kafkade-store` uses `kafkade-crypt` for the key check and the key's type, so the key check table
  is decided once, in shared code. Both ship in the same release (spec 004 D3).
- `kafkade-store` may read and write files; `kafkade-crypt` still has no file access.
- Each app keeps choosing how SQLite is built, as it does today; Cargo combines the choices
  ([spec 003](../003-store-migration-runner/spec.md)).
- The journal mode stays the app's choice. The package handles both rollback journals and
  write-ahead logs.
- SQLCipher's default settings for version 4 apply. A plaintext header or any other setting would
  be a format change, not part of this spec.
- Where the key comes from (Keychain, Face ID, password) belongs to `kafkade-crypt`, the
  `KafkadeKeychain` module and the apps. How the files are protected while the phone is locked
  belongs to `KafkadeProtection`.
- The package follows the repository's Rust checks, including the oldest supported Rust version.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys) ("Build ... `kafkade-store`"), whose exit
  is that all seven active apps encrypt by default through the shared code and pass the shared checks.
- **Issue**: #19, in the order of work in #26.
- **Related ADRs**: None in this repository. [Spec 004](../004-crypt-keys/spec.md) D3 (joint
  release); the format's [local library](../../docs/vault-format.md#local-library) and
  [versions](../../docs/vault-format.md#versions); the design's
  [safe opening](../../docs/design.md#safe-opening).

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-27 against each app's main branch.

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-store | Only the migration runner. It never opens or creates a file and never sees a key | `crates/kafkade-store/src/lib.rs` |
| kafkade-crypt | Makes and compares the key check (matches, doesn't match, unreadable, newer version); unreleased | `crates/kafkade-crypt/src/key_check.rs` |
| SQLite build | `rusqlite` 0.44 bundles SQLCipher 4.21.0 with SQLite 3.54.1. Its SQLCipher source can also use libtomcrypt as the crypto provider | `Cargo.lock` (`libsqlite3-sys` 0.41.0, `sqlcipher-src` 421.0.0) |
| Vault format | Defines the key check's bytes and its table, but not its file name, and has no refusal rows for opening | [Local library](../../docs/vault-format.md#local-library) |
| kora | Prototype: separate create and open; checks SQLCipher and its provider; checks read-only first; keeps a `.keycheck` file beside the database; removes empty side files its check made | kora `crates/kora-trust-lab/src/vault.rs` |
| rook | Raw key as SQL text; checks SQLCipher is present; proves the key before migrating; separate open that doesn't create; rollback journal | rook `crates/rook-db/src/lib.rs` |
| ldgr | Raw key as SQL text; one path checks SQLCipher is active; one path creates if missing, another doesn't; removes files only for a store that call created | ldgr `crates/ldgr-ffi/src/lib.rs`, `crates/ldgr-cli/src/db.rs` |
| toku | Raw key as SQL text; checks SQLCipher is present; opens or creates, with a separate open that doesn't create | toku `crates/toku-db/src/database.rs` |
| fond | Raw key through SQLCipher's key interface; checks SQLCipher and that a provider is set; opens or creates; avoids checkpointing a pending write-ahead log on a failed open | fond `crates/fond-store/src/cipher.rs`, `src/db.rs` |
| brega | Raw key as SQL text; no SQLCipher check on that path; separate create and open | brega `crates/brega-storage/src/vault.rs` |
| kento | Plain SQLite, not encrypted; opens or creates | kento `crates/kento-storage/src/db.rs` |

No app checks a minimum SQLCipher version, and none but kora checks read-only first or keeps a key
check.

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: The library is SQLCipher 4 with a raw key, as the format already
  says. New: the key check's file name (D1) and the refusal rows for opening (D3), both added to the
  format first. No real data exists, so nothing migrates.
- **Encryption, keys, and secrets**: The library is always encrypted. The package never falls back to
  plaintext, never applies the key as SQL text, and wipes it after use. It stores no key; only the
  key check, which can't reveal the key.
- **Interruption and recovery**: Creating is all or nothing; a failed open changes nothing; a journal
  is repaired only when the app allows it and the key check matches; the key check is replaced in
  one step. No result leads the package to create, reset or replace a library. The person's way back
  from damage is the app's backup, offered by the app.
- **Privacy**: No telemetry. Results and errors name what went wrong, never keys, paths or content.

## Out of scope

- Choosing when to create a library, what to tell the person, and whether to offer a backup: the
  app's policy.
- Changing a library's database key in place. Standard key changes don't touch it, and Protected
  libraries move to a new library (format D5).
- Converting an unencrypted database, or any app's existing one.
- Backups, restoring and deleting a library (Phase 2).
- Removing `adopt` from the migration runner (#21).
- Swift code, the Keychain, Face ID and file protection (#23).
- Adopting the package in any app (the pilots).

## Decisions

### D1: Where the key check lives

The format says the key check is "beside" the database, but not under what name.

- **Options**:
  - **A: a fixed name, added to the format**: the database's file name followed by `.kchk`. Every app
    and later shared code, such as deleting everything in Phase 2, finds it the same way.
  - **B: the app gives its path.** More freedom, but each app picks its own place, and shared
    deletion would have to be told.
- **Recommendation**: **A**. One name is one less thing to get wrong, and kora's prototype already
  works this way with another name. It is a format change, so it goes into the format first.
- **Status**: Decided by the maintainer on 2026-12-27: **A. A fixed name, `<database file>.kchk`, added to the format**

### D2: Which SQLCipher is safe enough

The design says "recent enough and using the expected crypto provider".

- **Options**:
  - **A: the package sets the minimum version, and the app names its provider.** The minimum starts
    at SQLCipher 4.21.0, which `rusqlite` 0.44 bundles, and is raised only in a release, which the
    version check then reports to every app. The app says which provider it builds with, such as
    CommonCrypto or OpenSSL, and anything else is refused.
  - **B: the app gives both.** Simpler here, but each app keeps its own minimum, and a security fix
    no longer reaches them all from one place.
  - **C: the package fixes both**, with the provider chosen by platform. No app can get it wrong,
    but shared code then holds a build policy, and a new platform needs a release.
- **Recommendation**: **A**. The minimum protects data, so it belongs in shared code; the provider
  follows how each app builds SQLite, which stays the app's choice.
- **Status**: Decided by the maintainer on 2026-12-27: **A. The package sets the minimum version, starting at SQLCipher 4.21.0, and the app names its provider**

### D3: How the rules are proved

The format asks for test vectors for each part, made by one program and checked by a second.

- **Options**:
  - **A: refusal rows in the format, each built at test time from made-up data.** The rows are added
    to the format's [records that must be refused](../../docs/vault-format.md#records-that-must-be-refused).
    The only new bytes are the key check's, which already have vectors from two programs (spec 004).
    No library files are committed.
  - **B: A, plus committed library files** checked by a second program, such as SQLCipher's own shell.
    It proves files from an older build still open, but encrypted files carry random salts and can't
    be made again byte for byte, so they would have to be kept and refreshed by hand.
- **Recommendation**: **A**. Opening adds rules, not byte layouts, and every row is still checked on
  every run.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Refusal rows in the format, each built at test time from made-up data**

### D4: What must be true before a journal is repaired

A repair writes to the database. With a wrong key, it might damage a library that was fine.

- **Options**:
  - **A: only when the key check matches the key.** A library with a missing key check and a journal
    to repair stays untouched, and the app says so.
  - **B: also when the key check is missing**, relying on SQLCipher to refuse pages a wrong key can't
    open. Fewer stuck libraries, but it rests on behaviour this package would have to prove.
  - **C: copy the database and its journal aside first**, then repair, so any repair can be undone.
    Safe in every case, but it needs as much free space as the library.
- **Recommendation**: **A**. Both conditions together are rare: creating writes the key check, and a
  crash during a write leaves it in place. A case that does happen can be revisited before Phase 4.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Repair only when the key check matches the key**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | D1 to D4 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-27 | Spec | Accepted by the maintainer, with D1 to D4 as recorded above. Planning and implementation aren't authorized by this |
