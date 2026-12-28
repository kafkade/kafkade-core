# Feature Specification: kafkade-testkit with the plaintext scanner and the shared checks

**Feature Branch**: `008-testkit-shared-checks`

**Created**: 2026-12-27

**Status**: Implemented on 2026-12-27. Pending: the pull request's CI run and the release

**Input**: User description: "#24: `kafkade-testkit` is where the shared checks live: a plaintext scanner for a
library's files, journals and temporary files, interruption tests, and helpers for the shared vectors. Starts from
kora's and fond's. Phase 1's exit is that every active app 'encrypts by default through the shared code and passes the
shared checks'. Ends in a new kafkade-core release."

A requirement that rests on a decision names it, such as (D1). The [design](../../docs/design.md#rust-packages),
the [roadmap](../../docs/roadmap.md#phase-1-storage-and-keys) and the [vault format](../../docs/vault-format.md) are
the contract: this spec links to them and doesn't restate them.

Words used here:

- **`kafkade-testkit`**: the shared Rust crate for checks, listed in the [design](../../docs/design.md#rust-packages)
  as "vectors, plaintext scanner, crash and interruption tests". Apps and this repository's crates use it only in
  their tests.
- **Shared check**: a named test that every app runs against its own library, the same way, so "passes the shared
  checks" in the Phase 1 exit means one thing in every app.
- **Marker**: a made-up word, such as `KTKMARK7Q2X9`, that a test types into every piece of content it writes. If the
  marker can be read anywhere on disk, content was saved unencrypted.
- **Secret**: key bytes a test uses, such as a made-up database key. They must never appear in a file or in text.
- **Scan root**: a folder the scanner reads, such as the library's folder, the app's caches or its temporary folder.
- **Finding**: one place the scanner found a marker or secret: which file, which marker or secret by number, and how
  it was written. Never the bytes around it.
- **Interruption**: the process stopping mid-operation, as when the system ends an app or it crashes.
- **Vector file**: a file of cases every implementation of a format must agree on, such as
  [`vectors/crypt/v0.json`](../../vectors/crypt/v0.json), including cases that must be refused.

## User Scenarios & Testing *(mandatory)*

The "people" here are the developers of each app and of this repository, and through them the person whose library
the checks protect.

### User Story 1 - An app proves no content is readable at rest (Priority: P1)

A developer runs the app's journeys with a marker in every piece of content: titles, notes, search terms, file names
the person chose. Then they scan the library's folder, its journals, the key check, the app's caches and its
temporary files. The scan finds nothing, and says exactly what it read.

**Why this priority**: It is the check that encryption is really on. Every app needs it for the Phase 1 exit, and
kora and fond each built their own.

**Independent Test**: Scan made-up folders that hold the marker in each encoding and place, and folders that don't.

**Acceptance Scenarios**:

1. **Given** a marker in a file's contents as UTF-8, UTF-16 in either byte order, or in a different letter case,
   **When** the folder is scanned, **Then** each is a finding.
2. **Given** a marker in a file or folder name, **When** the folder is scanned, **Then** it is a finding.
3. **Given** an unencrypted SQLite library holding the marker, with its write-ahead log or rollback journal beside
   it, **When** the folder is scanned, **Then** the marker is found in each file that holds it.
4. **Given** an encrypted library, its journals and key check, written with the same marker through
   `kafkade-store`, **When** the folder is scanned, **Then** there are no findings.
5. **Given** any finding, **When** the result is shown, **Then** it names the file, the marker's number and the
   encoding, and never the marker, the secret or the bytes around them.

---

### User Story 2 - A scan can't pass by mistake (Priority: P1)

A scan that read nothing, or skipped a file it couldn't open, must not look like a pass.

**Why this priority**: A check that passes silently is worse than none: it says a library is safe when nobody looked.

**Independent Test**: Scan a missing folder, an empty folder, a folder with an unreadable file and a folder with a
symbolic link, and check that none counts as a pass.

**Acceptance Scenarios**:

1. **Given** a scan root that doesn't exist or isn't a folder, **When** it is scanned, **Then** the scan fails.
2. **Given** a scan root with no files, **When** it is scanned, **Then** the scan fails, unless the test says the root
   may be empty.
3. **Given** a file the scanner can't read, **When** it is scanned, **Then** the scan fails and names the file.
4. **Given** a symbolic link, **When** it is scanned, **Then** it isn't followed, and the report lists it as not read.
5. **Given** a file the app writes as plaintext on purpose, such as an export the person asked for, **When** the test
   excludes it by its exact path, **Then** the report lists the exclusion; nothing is ever excluded silently.
6. **Given** a marker shorter than the minimum or with characters other than ASCII letters and digits, **When** a scan
   starts, **Then** it is refused, so a weak marker can't produce chance findings or miss tokenized copies.

---

### User Story 3 - An interrupted operation leaves a library that opens, or none (Priority: P1)

A developer runs an operation on a library, such as creating it, migrating it or saving a change, in a separate
process, and stops that process at many points. After each stop, the library either opens with the state before or
after the operation, or opening reports what needs repair. It is never reported as missing when it existed, never
replaced by a new one, and no stop leaves content readable.

**Why this priority**: The format and the design both require that a failure never leads to an unencrypted, reset or
replaced library. A real stop is the only way to see what is left on disk.

**Independent Test**: Run the check on `kafkade-store`'s own create, open, migrate and write, and on a test operation
that is broken on purpose, which the check must catch.

**Acceptance Scenarios**:

1. **Given** an operation and a check of the result that the test supplies, **When** the process is stopped at each
   point (D2), **Then** after each stop the test's check runs against the files left behind.
2. **Given** any stop, **When** the library is opened afterwards, **Then** the result is "open", "needs repair" or the
   test's expected refusal, never "not found" for a library that existed and never a new library.
3. **Given** any stop, **When** the scan roots are scanned with the operation's marker, **Then** there are no findings.
4. **Given** a failure, **When** it is reported, **Then** it names the point, or the number that reproduces it, so it
   can be run again with the same result.
5. **Given** an operation broken on purpose, such as one that writes content unencrypted before encrypting it, **When**
   the check runs, **Then** it fails.

---

### User Story 4 - Text never carries a secret (Priority: P2)

A test hands the checks a secret, such as a made-up database key, and every text it captured: errors, debug output and
logs. The check fails if any of them holds the secret in any common written form.

**Why this priority**: The [boundaries](../../AGENTS.md#boundaries) forbid keys in logs and errors.
`kafkade-store` already checks this its own way; apps need the same check.

**Independent Test**: Check texts that hold a made-up key in each form, and texts that don't.

**Acceptance Scenarios**:

1. **Given** a secret written as raw bytes, lowercase or uppercase hexadecimal, standard or URL-safe base64, or a list
   of byte numbers, **When** a text holding it is checked, **Then** the check fails.
2. **Given** the same check over the scan roots, **When** a file holds the secret in any of those forms, **Then** it is
   a finding.
3. **Given** a failure, **When** it is reported, **Then** the report never contains the secret.

---

### User Story 5 - The shared vectors are checked the same way everywhere (Priority: P3)

This repository's crates, and later formats, read their vector files through one helper that runs every case,
including the ones that must be refused, and names the case that failed.

**Why this priority**: `kafkade-crypt` already reads its vectors its own way. The helper matters as sealed records and
backups add their own vector files, so each doesn't invent its own reader.

**Independent Test**: Move `kafkade-crypt`'s vector tests onto the helper; every case still runs and passes, and a case
changed on purpose fails by its id.

**Acceptance Scenarios**:

1. **Given** a vector file, **When** the helper reads it, **Then** each case reaches the test with its id, inputs and
   expected result, refusals included.
2. **Given** a case whose result doesn't match, **When** the tests run, **Then** the failure names its id.
3. **Given** a file with no cases, an unknown format version or a case with fields the test doesn't use, **When** the
   helper reads it, **Then** it refuses instead of passing with nothing checked.

### Edge Cases

- **A marker split across the scanner's reads** of a large file is still found.
- **Compressed or transformed content**: a marker that the app compressed, hashed or split into pieces can't be found
  by searching. The report says the scan searches only the listed encodings; such content needs its own test.
- **A search index that lowercases words** would hide an uppercase marker, so markers match regardless of letter case,
  and are letters and digits only, so an index stores each as one word.
- **Files that change while being read**: the scan runs after the app has stopped writing. A file that disappears or
  changes during the scan fails the scan, naming it.
- **Very large files and many files**: the scanner reads in pieces, so memory doesn't grow with file size.
- **A chance match**: random bytes matching a marker or a 32-byte secret is too unlikely to matter, given the minimum
  marker length.
- **Stopping the process isn't losing power.** The system keeps written data that wasn't yet flushed when a process
  stops. Checking a loss of power is out of scope, and the report says so.
- **SQLite's temporary files** may be outside the library's folder. The test names every scan root, including the
  app's temporary folder; the scanner never guesses. Files deleted as soon as they are made, as SQLite's temporary
  files are on Unix, can't be seen by any scan, so the checks cover only files left on disk (research R6).
- **A file the app keeps unencrypted on purpose**, such as the key check, holds no content or key: the scan reads it
  like any other file and must find nothing.

## Requirements *(mandatory)*

### Functional Requirements

#### Shared rules

- **FR-001**: `kafkade-testkit` MUST be a Rust crate in this repository, for tests only. Apps and this repository's
  crates MUST add it only as a test dependency, and the documentation MUST say so.
- **FR-002**: The crate MUST contain no app names, schemas or screens. The app supplies its markers, secrets, scan
  roots, operations and checks ([boundaries](../../AGENTS.md#boundaries)).
- **FR-003**: No finding, error, report, debug output or log from the crate MUST contain a marker, a secret, or bytes
  read from a scanned file.
- **FR-004**: The crate MUST only read the files it scans, never change or delete them, except files it created itself
  in a folder of its own.
- **FR-005**: The crate MUST build with the repository's oldest supported Rust and pass its licence and dependency
  checks. `kafkade-crypt` MAY use it only as a test dependency, so its normal dependencies stay as they are.

#### Plaintext scanner

- **FR-006**: The scanner MUST search every regular file under each scan root for each marker as UTF-8 and as UTF-16
  in both byte orders, ignoring letter case, and every file and folder name for each marker.
- **FR-007**: The scanner MUST search every file for each secret as raw bytes, lowercase and uppercase hexadecimal,
  standard and URL-safe base64 with and without padding, and as a list of byte numbers.
- **FR-008**: Markers MUST be ASCII letters and digits, at least 12 characters long; the scanner MUST refuse others.
- **FR-009**: The scanner MUST fail when a root is missing or isn't a folder, when a root has no files unless the test
  allows it, or when a file can't be read or changes during the scan in a way the
  [scanner contract](contracts/scanner.md#when-a-scan-fails) lists, with the roots kept still (plan Revision 1).
- **FR-010**: The scanner MUST NOT follow symbolic links, and MUST list each one it skipped.
- **FR-011**: A test MUST be able to exclude a file by its exact path; the report MUST list each exclusion. There MUST
  be no exclusion by pattern.
- **FR-012**: The report MUST list each root, how many files and bytes were read, each finding, each skipped link and
  each exclusion, and that only the listed encodings were searched.
- **FR-013**: The scanner MUST find a marker or secret that spans the pieces it reads a file in, and its memory MUST NOT
  grow with file size.
- **FR-014**: Apps whose journeys are driven from Swift MUST be able to scan their container, as D1 decides.

#### Interruption checks

- **FR-015**: The crate MUST run an operation the test supplies in a separate process, stop that process at points
  chosen as D2 decides, and after each stop run the test's own check against the files left behind.
- **FR-016**: After each stop, the check MUST also scan the test's roots with its markers and secrets (FR-006, FR-007).
- **FR-017**: Each failure MUST name its point, or the number that reproduces it, and running it again with that MUST
  give the same stop.
- **FR-018**: The crate MUST offer a check that, after a stop, a library that existed before the operation isn't
  reported as missing, and that nothing created a new library in its place.

#### Text secrecy

- **FR-019**: The crate MUST check given texts for a secret in every form in FR-007, and report a failure without the
  secret.

#### Vector helpers

- **FR-020**: The crate MUST read a vector file, refuse a file with no cases or an unknown version, and give each case
  to the test with its id and expected result, so a failure names the case (D3).
- **FR-021**: `kafkade-crypt`'s vector tests MUST use the helper, and every case in
  [`vectors/crypt/v0.json`](../../vectors/crypt/v0.json) MUST still run. The file itself MUST NOT change.

#### The shared checks

- **FR-022**: The crate's documentation MUST name each shared check that an app runs for the Phase 1 exit, as D4
  decides, and say how an app shows it passed.
- **FR-023**: `kafkade-store` MUST pass every shared check that applies to it, in CI, in the encrypted build. In the
  plain build, the scanner MUST find the marker, which proves the scan can fail.
- **FR-024**: The crate's tests MUST include an app-shaped example with a made-up schema that runs every shared check
  using only `kafkade-store`, `kafkade-crypt` and `kafkade-testkit`.

#### Release

- **FR-025**: The crate MUST be released in a new kafkade-core version, with its entry in
  [`security/affected.json`](../../security/affected.json) and the changelog.

### Key Entities

- **Marker**: a made-up ASCII word that tests put in content; numbered in findings, never shown.
- **Secret**: made-up key bytes a test uses; numbered in findings, never shown.
- **Scan root**: a folder the test names, with whether it may be empty.
- **Exclusion**: an exact file path the test allows to hold plaintext, with a reason shown in the report.
- **Finding**: a file, a marker or secret number, and an encoding or "name".
- **Scan report**: roots, counts read, findings, skipped links, exclusions and the encodings searched.
- **Stop point**: where an interruption check stopped the process, named or numbered so it can be repeated.
- **Vector case**: an id, inputs and an expected result, which may be a refusal.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every encoding and place in FR-006 and FR-007, a made-up folder with the marker or secret there gives
  exactly one finding for it, and the same folder without it gives none: 100% of the cases.
- **SC-002**: The scanner finds the marker in an unencrypted SQLite library and in each of its journals, and finds
  nothing in an encrypted library, journals and key check written with the same marker.
- **SC-003**: Each failure case in User Story 2 makes the scan fail; none passes.
- **SC-004**: No text the crate produces in its tests contains any marker, secret or scanned byte, checked
  automatically.
- **SC-005**: The interruption check catches an operation broken on purpose in every run, and passes on
  `kafkade-store`'s create, open, migrate and write at every point D2 sets.
- **SC-006**: Any failure in SC-005 repeats exactly when run again with the point or number it reports.
- **SC-007**: `kafkade-crypt`'s vector tests run every case through the helper, and changing one expected result fails
  the tests with that case's id.
- **SC-008**: Scanning a folder holding 1 GiB of made-up files finishes in under one minute on CI.
- **SC-009**: The app-shaped example (FR-024) runs every shared check, so an app needs no scanner of its own.

## Assumptions

- Apps drive their own journeys and choose their scan roots; the crate doesn't know where an app keeps its files.
- The pilots adopt the checks in their own repositories, after this ships. Nothing here changes an app.
- `KafkadeTestSupport` keeps only the Keychain double from [spec 007](../007-swift-keychain-protection/spec.md) unless D1
  chooses a Swift scanner.
- Fault injection inside an app's code, such as kora's, stays in the app.
- Phase 1 has no backups or sync; their checks come with Phases 2 and 3, and use the same scanner.
- Test data is made up. No check ever runs on a real library.
- Nothing writes under a scan root while it is scanned: the app has stopped, or the interrupted process has ended.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys): "Build ... `kafkade-testkit`", and its exit, "pass the
  shared checks".
- **Issue**: #24, under the Phase 1 roadmap issue, #26.
- **Related ADRs**: None in this repository. The design's [Rust packages](../../docs/design.md#rust-packages); the
  format's [local library](../../docs/vault-format.md#local-library) and
  [records that must be refused](../../docs/vault-format.md#records-that-must-be-refused);
  [spec 004](../004-crypt-keys/spec.md)'s vectors and [spec 005](../005-store-safe-opening/spec.md)'s safe opening.

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-27 against the local checkouts.

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core | No `kafkade-testkit`; the design lists it | `docs/design.md`, `docs/conventions.md` |
| kafkade-store | Stops creating at named steps inside its own tests, and checks no library or one that opens | `crates/kafkade-store/src/create.rs` (`mod interrupted`) |
| kafkade-store | Checks that no result text holds the key, including as base64 | `crates/kafkade-store/tests/secrecy.rs` |
| kafkade-crypt | Reads `vectors/crypt/v0.json` directly in its own tests | `crates/kafkade-crypt/tests/vectors.rs`, `src/vector_tests.rs` |
| kora | A scanner for markers as UTF-8, UTF-16 in both byte orders and in names; findings name the marker by number; links aren't followed; a Python copy for exported containers | kora `crates/kora-trust-lab/src/scan.rs`, `scripts/trust_scan.py` |
| kora | A vault test that leaves a library mid-transaction, as a crash would, and checks that only ciphertext remains and that temporary storage is in memory | kora `crates/kora-trust-lab/tests/vault.rs` |
| fond | An app test that runs every journey with a marker in all content and scans the app's container; the export is written outside it | fond `apple/FondApp/Tests/FondTests/PlaintextAtRestTests.swift` |
| fond | A script that scans a Simulator or device container for the marker | fond `apple/scripts/scan-container.py` |
| All apps | No shared definition of the checks Phase 1's exit needs | `docs/roadmap.md` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. The crate saves no format and reads vector files as they are. No app
  has real data.
- **Encryption, keys, and secrets**: The crate holds only made-up secrets a test gives it, and never writes them.
  Checks fail closed: anything not read is a failure, never a pass.
- **Interruption and recovery**: This is what the interruption checks test. The crate itself only reads files, so
  stopping it leaves nothing behind except in its own temporary folder.
- **Privacy**: No telemetry and no network. Reports never include markers, secrets or scanned bytes.

## Out of scope

- Adopting the checks in any app; each pilot does that in its own repository.
- Checks for backups and sync, which come with Phases 2 and 3.
- Losing power or a damaged disk; only a stopped process is tested.
- A fake iCloud for `KafkadeTestSupport`.
- Fault injection inside an app's own code.
- Finding compressed, hashed or otherwise transformed content.

## Decisions

### D1: How Swift-driven journeys are scanned

fond drives its journeys from Swift and scans in the same test; kora and fond also scan a container from outside.
This repository's packages have no Rust bindings ([boundaries](../../AGENTS.md#boundaries)), so Swift can't call the
Rust scanner directly.

- **Options**:
  - **A: Rust only, with a command-line scanner.** Apps run it on the Simulator's or a device's container after their
    Swift tests, as fond's script does. One implementation, but the scan is a separate step after the tests.
  - **B: A, plus a Swift scanner in `KafkadeTestSupport`.** Swift tests scan in place, as fond does today. Two
    implementations, both held to one set of scanner cases.
  - **C: Each app calls the Rust scanner through its own test-only bindings.** No second implementation here, but each
    app builds the same bindings.
- **Recommendation**: **A**. One scanner to trust, and it already matches how kora and fond scan a device. Add B only
  if two apps need to scan inside their Swift tests.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Rust only, with a command-line scanner**

### D2: Where an interruption check stops the process

- **Options**:
  - **A: Named points.** The operation marks its steps in test builds, and the check stops at each. Repeatable and
    complete for the marked steps, but blind to steps nobody marked.
  - **B: Seeded random moments.** Many runs, each stopped after a delay chosen from a number the report gives. Finds
    unmarked steps, but which steps are covered varies.
  - **C: Both.** Every named point, then a set number of seeded runs.
- **Recommendation**: **C**. Named points prove the known steps every time; random runs find the ones not marked.
  kora's merge simulator already reports a replayable number this way.
- **Status**: Decided by the maintainer on 2026-12-27: **C. Both: named points, then seeded random moments**
- **Note**: The plan makes the random moments repeatable by counting the operation's own steps instead of time
  ([plan Revision 1](plan.md#revision-1-after-the-analysis-and-review-2026-12-27), research R1).

### D3: Who uses the vector helpers

- **Options**:
  - **A: This repository only.** The crates check their vector files through the helper; apps use the crates and
    don't need the vectors.
  - **B: Apps too.** An app also checks that its own binding carries each case's bytes unchanged. Spec 002 already
    showed the types cross both binding styles unchanged.
- **Recommendation**: **A**, until an app's binding converts the bytes itself.
- **Status**: Decided by the maintainer on 2026-12-27: **A. This repository only**

### D4: The shared checks for the Phase 1 exit

- **Options**:
  - **A: Four checks.** (1) No content readable at rest after the app's journeys; (2) no secret in files or in the
    texts the tests capture; (3) interrupting create, open, migrate and a save leaves a library that opens, or one that
    reports what needs repair, never missing or replaced; (4) no content readable after any interruption.
  - **B: Only check 1 now**, and the others when backups and sync come.
- **Recommendation**: **A**. The roadmap's exit is encryption by default through the shared code, and a failure
  mid-write is where a library would most likely be left unencrypted or replaced.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Four checks**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | D1 to D4 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-27 | Spec | Accepted by the maintainer, with D1 to D4 as recorded above. Planning and implementation aren't authorized by this |
