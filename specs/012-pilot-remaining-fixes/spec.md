# Feature Specification: Fix the pilots' remaining shared findings before v0.4.0

**Feature Branch**: `012-pilot-remaining-fixes`

**Created**: 2026-12-30

**Status**: Accepted on 2026-12-30, with D1 to D7 as recommended. Implemented on 2026-12-30 (#60), and released as
`v0.4.0` on 2026-12-31 (#62, GitHub release, immutable)

**Input**: User description: "Fix the pilots' remaining findings from #25 before v0.4.0: M6–M11 and O1–O4, O6–O20 (not
O5, O21; #59 decided separately)"

A requirement that rests on a decision names it, such as (D1). The [vault format](../../docs/vault-format.md) is the
contract, and the [design](../../docs/design.md) has the rules: this spec links to them and doesn't restate them. Any
change this spec needs in the format goes there first, with the maintainer's approval.

Words used here:

- **The stop-and-check list**: the cases the three pilots reported, gathered on
  [#25](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8239176356). [Spec 011](../011-pilot-fixes-store-keychain/spec.md)
  fixed M1 to M5. This spec takes the rest that can be fixed now.
- **`kafkade-crypt`**: the shared Rust package for keys: the key header, the password and recovery code, and the key
  check (spec 004).
- **`kafkade-store`**, **`kafkade-testkit`**: the shared storage package, and the shared checks C1 to C4 with their
  helpers (spec 008).
- **`KafkadeKeychain`**, **`KafkadeProtection`**, **`KafkadeTestSupport`**: the shared Swift modules (spec 007).
- **Protected app**: an app whose library key is unlocked with a password or recovery code (ldgr); a **Standard app**
  keeps a device key (rook, kora).
- **App files**: files an app keeps beside its library under names of its own, such as ldgr's `library.khdr`.

In scope, by item on the list:

| Item | Case | Pilots | Kind |
| --- | --- | --- | --- |
| M6 | How an app reads its Keychain access group at runtime | rook, kora P7, ldgr S13 | Docs |
| M7 | Sorting a library's folder into library files, leftovers and the rest; names for app files | rook, ldgr S19 | Shared code, format wording |
| M8 | `kafkade-store` takes `rusqlite` with its default features | rook 1, kora P8 | Shared code (breaking) |
| M9 | The inactive cover must be applied to every sheet | ldgr S12, rook | Shared code |
| M10 | `KafkadeProtection` on the Simulator and the Mac; an unreadable folder looks empty | rook, kora P6, P12 | Shared code, docs |
| M11 | Ticks during a migration inside `create`; short statements and the progress handler | rook, kora P17 | Docs |
| O1 | No way to check a key header's integrity with a vault key already held | ldgr S1 | Shared code |
| O2 | A header's hashing settings and salt can't be read | ldgr S4 | Shared code |
| O3 | Recovery codes can't be compared | ldgr S5 | Shared code |
| O4 | The normalized new password isn't available for strength scoring | ldgr S8 | Shared code |
| O6 | A Protected app can't see which library files are there before unlocking | ldgr S17 | Shared code |
| O7 | Face ID offers `userPresence` or `currentBiometry`, not "current biometry or the passcode" | ldgr S11 | Docs |
| O8 | `FaceID.none` reads like `Optional.none` | rook | Shared code (breaking) |
| O9 | An interruption run's secrets are fixed before the run makes its random keys | ldgr S15 | Shared code |
| O10 | Showing that an app's library is busy needs a second process | ldgr S18 | Shared code |
| O11 | Interruption point names allow only some characters | kora P16 | Docs |
| O12 | `kafkade-store`'s inspection values can't be built in an app's tests | kora P18 | Shared code |
| O13 | The scanner checks every secret in every encoding, so a library id in file names can't be a secret | kora P13 | Docs |
| O14 | `KafkadeTestSupport` brings a second copy of `KafkadeKeychain` into app-hosted tests | ldgr S14 | Docs or packaging |
| O15 | Keys cross Swift and Rust in buffers that aren't zeroed | kora P2 | Docs |
| O16 | Apple apps with Linux CI choose the OpenSSL provider there; Cargo can join an OpenSSL SQLCipher into an Apple build | rook 2, ldgr S7 | Docs |
| O17 | Ask the runner before repairing a key check | rook 3 | Docs |
| O18 | `create` doesn't make the folder; make it before saving the key | rook, kora P1 | Docs |
| O19 | The Keychain double is the intended test seam | rook | Docs |
| O20 | A refused, rolled-back library can't be compared byte for byte | kora P19 | Docs |

Out of scope: O5 (hashing lanes) waits for ldgr's iPhone timings (#40); #59 (the scan on Windows) waits for the
maintainer's decision; O21 is the app's own.

## User Scenarios & Testing *(mandatory)*

The "people" here are app developers using the shared packages, and through them the person whose keys and library
must stay protected when an app does these things.

### User Story 1 - A Protected app works with its key header without its own crypto code (Priority: P1)

ldgr unlocks with Face ID, which gives it the vault key without the password. It then needs to confirm the key header
belongs to that key before trusting the header's revision; to read the header's hashing settings for its dormant
sign-in; to confirm a typed recovery code matches the one it showed; and to score a new password's strength on the
same text the shared code will use (O1 to O4).

**Why this priority**: Each is a place where a Protected app would otherwise write key code of its own, which the
boundary forbids, or skip a check that protects the person.

**Independent Test**: With made-up keys and headers, check each call's answer for a matching and a non-matching case,
and that no secret appears in any result's text.

**Acceptance Scenarios**:

1. **Given** a key header and the vault key it was made with, **When** the app checks the header, **Then** it is
   accepted; with another vault key, another app's id, or one byte of the header changed, it is refused, and the
   refusal never says which.
2. **Given** a complete key header, **When** the app reads its hashing settings and salt, **Then** it gets the values
   the header holds; a recovery-only header, which has no password slot, says so.
3. **Given** a recovery code and a typed code, **When** the app compares them, **Then** equal codes compare equal and
   different ones don't, in time that doesn't depend on where they differ.
4. **Given** a new password typed with combining characters, **When** the app scores it, **Then** it scores the same
   normalized text the key is derived from, without a copy the app must wipe.

---

### User Story 2 - An app finds its files beside a library without guessing (Priority: P1)

An app removing a library, or cleaning up after an interrupted creation, sorts every name in the library's folder into
the library's files, the store's leftovers, the lease's file, and everything else (M7). A Protected app checks which
library files are there before it has the key (O6). And the vault format says which names belong to the store, so an
app's own files beside the library can never collide with a future store name (M7, D2).

**Why this priority**: rook wrote its own sorting code over `LibraryPaths`; ldgr can't inspect before unlock and
checks names itself; both keep files beside the library with nothing reserving their names. A wrong sort removes a
file that belongs to a library.

**Independent Test**: Build folders with every kind of name, including look-alikes, and check each sort; check the
keyless report against `inspect`'s `Present` for the same folder.

**Acceptance Scenarios**:

1. **Given** a folder holding library files, leftovers, the lease's file, app files and look-alike names, **When**
   the app sorts it, **Then** each name lands in exactly one group, and only exact store names are library files or
   leftovers.
2. **Given** a library, **When** a Protected app asks which library files are there without the key, **Then** it gets
   the same answer `inspect` gives in `Present`, and no file is read or changed (D1).
3. **Given** the vault format, **When** an app chooses a name for its own file beside a library, **Then** the format
   says which names the store uses, and that any other name is the app's (D2).

---

### User Story 3 - The shared code builds and behaves the same on every app (Priority: P1)

An app that turns `rusqlite`'s default features off gets none of them through `kafkade-store` (M8). An app's
`FaceID.none` reads unambiguously (O8). `KafkadeProtection` tells an unreadable folder from an empty one, and says
what it can check on the Simulator and the Mac (M10). The inactive cover covers sheets too, from one place (M9).

**Why this priority**: These break callers or change what apps rely on, so they go in the same release as spec 011's
breaking changes, and each pilot moves once.

**Independent Test**: Build a test app crate with `rusqlite`'s defaults off and check its dependency tree; run the
protection and cover tests on the Simulator and the Mac.

**Acceptance Scenarios**:

1. **Given** an app that turns off `rusqlite`'s default features, **When** it builds with `kafkade-store`, **Then**
   no default feature comes in through `kafkade-store`, and every shared check passes.
2. **Given** an item that needs no authentication, **When** an app's code names that setting, **Then** the name can't
   be mistaken for an optional's absence (D3).
3. **Given** a folder the app can't read, **When** it inspects the folder's protection, **Then** the result says it
   couldn't be read, never an empty report (D5).
4. **Given** a sheet or full-screen cover presented over the app's content, **When** the scene becomes inactive,
   **Then** the cover hides the sheet too, without the app applying anything to each sheet (D4).

---

### User Story 4 - An app's shared checks need no workarounds (Priority: P2)

An app's interruption test names the secrets its run creates, such as random keys made inside the run (O9). Its
tests show a library busy from a second process with a shared helper (O10), and build inspection values for its own
decision tables without real files (O12, D6).

**Why this priority**: ldgr scanned for each run's keys by hand; ldgr and spec 011 each wrote a child-process helper;
kora built real libraries only to test a table.

**Independent Test**: Use each helper in this repository's own tests, as an app would.

**Acceptance Scenarios**:

1. **Given** an interruption run that makes a random key, **When** the run records it as a secret, **Then** the check
   after the run scans for it, and the key never appears in any report text.
2. **Given** a library, **When** a test asks the helper to hold it from another process, **Then** the test's own
   inspecting or opening reports busy, and the child ends when the test is done or fails.
3. **Given** an app's decision table over `Inspection`, **When** its tests build each value, **Then** they need no
   file, and the values can't be built outside tests (D6).

---

### User Story 5 - The documentation answers what each pilot had to work out (Priority: P2)

The conventions, the crate documentation and the Swift documentation answer M6, M10, M11, O7, O11, O13 to O20, so
the next four apps don't rediscover them.

**Why this priority**: Every one of these cost a pilot time; none changes code.

**Independent Test**: For each item, the documentation has a passage that answers the pilot's question, linked from
the item in this spec's plan.

**Acceptance Scenarios**:

1. **Given** each documentation item, **When** a reader looks where the plan says, **Then** the answer is there.

### Edge Cases

- A key header check with another library's vault key, or a recovery-only header: the check follows the same `mac`
  rule as unlocking, so it accepts exactly the headers unlocking would trust.
- A recovery-only header asked for its hashing settings: "none", never zeroes.
- Comparing recovery codes: a typed code with a typo that its check symbols catch is refused before it is compared.
- A name in the library's folder that isn't valid text on the platform: sorted by its bytes, never converted.
- A keyless report while a creation runs in another process: a snapshot, as `inspect` is; the lease serializes.
- A folder whose protection can't be read because it is missing, versus one the app can't list: both "unreadable",
  with the reason.
- The window-level cover and an app that has several scenes: each scene covers itself.
- A test helper's child process when the test panics: it still ends.
- Inspection values built in a test and then compared with real ones: equal when the fields are equal.

## Requirements *(mandatory)*

### Functional Requirements

#### Keys (O1 to O4)

- **FR-001**: `kafkade-crypt` MUST let an app check a key header's integrity with a vault key it holds and its app
  id, accepting only the header that key made and refusing any change, another key or another app, with one refusal
  that doesn't say which.
- **FR-002**: `kafkade-crypt` MUST let an app read a complete header's hashing settings and salt, and MUST say when a
  header has no password slot. Nothing secret is returned.
- **FR-003**: `kafkade-crypt` MUST compare two recovery codes in constant time, and nothing else about a code
  becomes visible.
- **FR-004**: `kafkade-crypt` MUST let an app read a new password's normalized text for scoring without making a copy
  it must wipe, and `Debug` MUST still never show it.

#### Library files (M7, O6)

- **FR-005**: `kafkade-store` MUST sort the names in a library's folder into library files, leftovers, the lease's
  file and other names, comparing bytes, so that only exact store names are store names.
- **FR-006**: The vault format MUST say which names beside a library are the store's, and which are the app's (D2).
- **FR-007**: `kafkade-store` MUST report which of a library's files and leftovers are there without a key and
  without reading or changing any file, giving the same answer `inspect` gives (D1).

#### Behaviour every app relies on (M8, M9, M10, O8)

- **FR-008**: `kafkade-store` MUST NOT turn on any of `rusqlite`'s default features; the features it needs it names.
  Every existing check passes.
- **FR-009**: `KafkadeKeychain`'s "no authentication" setting MUST have a name that isn't `none` (D3).
- **FR-010**: `KafkadeProtection` MUST report a folder it can't read as unreadable, never as an empty report (D5), and
  its documentation MUST say what it can check on the Simulator and the Mac.
- **FR-011**: `KafkadeProtection` MUST offer a cover that hides every sheet and full-screen presentation of a scene
  when it isn't active, applied once (D4). The existing modifier keeps working. On the Mac, each window, sheets
  included, applies `coverWhenInactive`, as the documentation says.

#### Test support (O9, O10, O12)

- **FR-012**: `kafkade-testkit`'s interruption runs MUST let a run record secrets it creates, which the check after
  the run scans for; recorded secrets never appear in a report.
- **FR-013**: `kafkade-testkit` MUST offer a helper that holds a library from
  another process until the test is done, ending the child if the test fails.
- **FR-014**: `kafkade-store` MUST let an app's tests build `Inspection`, `Present`, `Header` and `Database` values
  only with its `test-support` feature, which the conventions confine to `[dev-dependencies]`; without the feature they
  don't compile (D6).

#### Documentation (M6, M10, M11, O7, O11, O13 to O20)

- **FR-015**: The documentation MUST answer each documentation item, in the place the plan names, and the Swift
  packaging note answers O14 (D7).

#### Release

- **FR-016**: These changes ship in `v0.4.0` with spec 011's, with `CHANGELOG.md` and "Moving from 0.3.x to 0.4.0"
  listing each break.

### Key Entities

- **Folder sort**: every name in a library's folder in exactly one group: library files, leftovers, the lease's file,
  other.
- **Keyless presence**: which library files and leftovers are there, without a key.
- **Header settings**: a complete header's hashing settings and salt, or none for a recovery-only header.
- **Recorded secret**: a secret an interruption run creates and adds for its check.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Each of the 25 items in scope has a test or a documentation passage that the plan's Verification table
  names, and each pilot's report can mark it answered.
- **SC-002**: A test crate with `rusqlite`'s default features off pulls none of them in through `kafkade-store`.
- **SC-003**: No new key, code, password or salt appears in any text from the new calls, checked with the shared
  secrecy check.
- **SC-004**: The folder sort and the keyless report agree with `inspect` on every folder in its tests, on Linux,
  macOS and Windows.
- **SC-005**: The window-level cover hides a presented sheet in the Simulator's app-switcher state, in a hosted test.
- **SC-006**: rook, ldgr and kora each remove their own code for these items when they adopt `v0.4.0`, recorded in
  their pilot reports.

## Assumptions

- The list on #25 is complete for these items as of 2026-12-30.
- `v0.4.0` waits for this spec; nothing from spec 011 is released before it.
- `kafkade-crypt` already depends on a constant-time comparison crate (`subtle`), so FR-003 needs no new dependency.
- The hashing settings and salt are not secret: they sit in the key header's password slot, which never leaves the
  device (vault format), and reading them locally exposes nothing new.
- The Mac app targets use SwiftUI scenes, as the pilots do.

## Traceability *(mandatory)*

- **Release requirements**: None in a release contract yet. Serves [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys),
  "Stop and check: if any needed special cases, fix the shared design first".
- **Issue**: #25. No issue of its own yet.
- **Related ADRs**: None. Specs [004](../004-crypt-keys/spec.md), [007](../007-swift-keychain-protection/spec.md),
  [008](../008-testkit-shared-checks/spec.md), [010](../010-store-inspect-create/spec.md),
  [011](../011-pilot-fixes-store-keychain/spec.md).

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Key header integrity | Checked only inside unlocking with a password or code; the `mac` check with a vault key is private | [`key_header.rs`](../../crates/kafkade-crypt/src/key_header.rs) `mac_with` |
| Hashing settings, salt | Kept in the header's private password slot contents; `HashingSettings` has accessors but the header exposes none | `key_header.rs`, [`password.rs`](../../crates/kafkade-crypt/src/password.rs) |
| Recovery code | No equality; `display()` returns text an app compares itself | [`recovery_code.rs`](../../crates/kafkade-crypt/src/recovery_code.rs) |
| New password | Normalized bytes are crate-private | `password.rs` `NewPassword::as_bytes` |
| Folder names | `LibraryPaths::leftover` classifies one name; no folder sort | [`files.rs`](../../crates/kafkade-store/src/files.rs) |
| Keyless presence | `inspect` needs the database key | [`inspect.rs`](../../crates/kafkade-store/src/inspect.rs) |
| `rusqlite` features | `rusqlite = "0.44"`, defaults on | [`Cargo.toml`](../../crates/kafkade-store/Cargo.toml) |
| Face ID setting | `FaceID.none`, `.userPresence`, `.currentBiometry` | [`KeychainItem.swift`](../../swift/Sources/KafkadeKeychain/KeychainItem.swift) |
| Folder protection | `inspect` returns `[:]` for a folder it can't read | [`FileProtector.swift`](../../swift/Sources/KafkadeProtection/FileProtector.swift) |
| Inactive cover | A view modifier; each sheet applies it again | [`Cover.swift`](../../swift/Sources/KafkadeProtection/Cover.swift) |
| Interruption secrets | Given before the run with `Interruption::secret` | [`interrupt.rs`](../../crates/kafkade-testkit/src/interrupt.rs) |
| Second process | Each test file has its own child helper | `crates/kafkade-store/tests/common/mod.rs`, `tests/lease.rs` |
| Inspection values | `#[non_exhaustive]` with no constructor | `inspect.rs` |
| Swift test support | `KafkadeTestSupport` is a static product depending on `KafkadeKeychain` | [`Package.swift`](../../Package.swift) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: No byte of any saved format changes. The vault format gains wording on the
  store's names beside a library (D2). That wording needs the maintainer's approval first.
- **Encryption, keys, and secrets**: The header check uses the existing `mac` with the vault key and refuses without
  saying why. Settings and salt aren't secret. Recovery codes compare in constant time. The normalized password is
  lent, not copied, and `Debug` stays redacted. Nothing new crosses into Swift.
- **Interruption and recovery**: The keyless report and the folder sort read names only and change nothing.
- **Privacy**: No new text holds a key, code, password, salt or path. No telemetry.

## Out of scope

- O5: argon2 lanes, until ldgr's iPhone timings (#40).
- #59: the scan on Windows, until the maintainer decides.
- O21: rook's `Package.resolved` and case-insensitive look-alikes, the app's own.
- Making any call require the lease, or a shared remove.

## Decisions

### D1: The keyless report (O6)

- **Options**:
  - **A: A new call** that takes the database path and returns `Present`, reading names only.
  - **B: `inspect` with an optional key**: without one, it reports `Present` and no database state.
- **Recommendation**: **A**. `inspect` keeps one meaning, and the keyless call can't be mistaken for a full inspection.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, a new keyless call

### D2: Which names beside a library are the store's (M7)

- **Options**:
  - **A: A closed list**: the format lists every name the store uses beside a library (the five library files, the two
    leftover kinds, the lease's file). Every other name is the app's. A new store name is a format change that must
    check it against names apps use.
  - **B: A reserved app prefix**, such as `<database>.app-`; apps use only names with it.
  - **C: A reserved store prefix** for future store names; apps avoid only that.
- **Recommendation**: **A**. ldgr's names (`library.khdr` and its temporary names) stay valid, and the list is
  already in the format.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, a closed list of the store's names

### D3: The new name for `FaceID.none` (O8)

- **Options**: **A: `notRequired`**; **B: `off`**; **C: `never`**.
- **Recommendation**: **A**, which says what it means: no authentication is required to read the item.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, `notRequired`

### D4: Where the window-level cover sits (M9)

- **Options**:
  - **A: A cover window per scene, above every sheet**, installed once from the app's scene, on iOS; on the Mac, the
    existing modifier, which already covers each window.
  - **B: Keep only the modifier**, and document applying it to each presentation.
- **Recommendation**: **A**. It's the case ldgr solved with its own window, and sheets are where content leaks.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, a cover window per scene on iOS

### D5: An unreadable folder (M10)

- **Options**:
  - **A: A result that says unreadable**, with the reason, instead of `[:]` (breaking).
  - **B: Keep `[:]`** and add a separate call to ask whether the folder was readable.
- **Recommendation**: **A**. An empty report can't be mistaken for "protected" if it can't happen.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, a result that says unreadable

### D6: Building inspection values in tests (O12)

- **Options**:
  - **A: Constructors in `kafkade-store` behind a test-support feature**, which an app turns on only in
    `[dev-dependencies]`.
  - **B: Constructors in `kafkade-testkit`**, which would then depend on `kafkade-store`.
  - **C: Drop `#[non_exhaustive]`**, so struct literals work, at the cost of breaking callers whenever a field is added.
- **Recommendation**: **A**. No new dependency, and a release build can't reach them.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, constructors behind a test-support feature

### D7: The second copy of `KafkadeKeychain` in app-hosted tests (O14)

- **Options**:
  - **A: Document it**: two static copies are harmless as long as the test target doesn't pass `KafkadeKeychain`
    types between them.
  - **B: Make the products dynamic**, so one copy loads.
- **Recommendation**: **A**. Dynamic products change how every app embeds the modules, for a problem no pilot hit at
  run time.
- **Status**: Decided by the maintainer on 2026-12-30: **A**, document it

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Spec | Accepted by the maintainer, with D1 to D7 as recommended. Planning isn't implementation |
| 2026-12-30 | Spec amendment | Accepted by the maintainer: wording only, from the analysis (A1, U1, A2). FR-014 says what a feature can enforce, FR-011 says what the Mac covers, FR-013 names `kafkade-testkit` |
