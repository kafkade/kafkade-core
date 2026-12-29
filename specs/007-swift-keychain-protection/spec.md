# Feature Specification: KafkadeKeychain and KafkadeProtection Swift modules

**Feature Branch**: `007-swift-keychain-protection`

**Created**: 2026-12-27

**Status**: Implemented on 2026-12-27 and released as `v0.2.1` on 2026-12-28. A run on a physical iPhone is deferred
(plan Revision 3, amended; #40)

**Input**: User description: "#23: the two Swift modules Phase 1 lists. KafkadeKeychain: device-only and synced keys,
Face ID, clear errors, a test double; holds the database key, the vault key and the key header's Keychain items as the
format names them. KafkadeProtection: file protection, backup exclusion, hiding content in the app switcher, wiping the
device. Plain Swift, no Rust inside. Adds Swift checks to CI and **CI Pass**."

Built on 2026-12-27; see the [plan](plan.md#verification). A requirement that rests on a decision names it, such as (D1). The
[design](../../docs/design.md#swift-packages) and the [vault format](../../docs/vault-format.md#keys) are the
contract: this spec links to them and doesn't restate them.

Words used here:

- **`KafkadeKit`**: the one shared Swift package, with a module for each job
  ([design](../../docs/design.md#swift-packages)). This spec adds its first two modules.
- **Keychain item**: a secret Apple's Keychain keeps for the app. **Device-only** items never sync, and a backup
  restores them only to the same device; **synced** items travel through iCloud Keychain.
- **Database key**, **vault key**, **key header**: as in [spec 004](../004-crypt-keys/spec.md) and the
  [format](../../docs/vault-format.md#keys). The Rust code makes and checks them; Swift only keeps their bytes.
- **Face ID**: here, any of Face ID, Touch ID or the device passcode, which Apple treats together.
- **File protection**: Apple's encryption of a file while the device is locked. Its classes differ in when a file can
  be read: only while unlocked, or from the first unlock after a restart.
- **Test double**: a stand-in for the Keychain that apps use in their own tests, which behaves like the real one,
  including its failures.

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that use the modules, and through them the person whose keys and library they protect.

### User Story 1 - An app keeps its keys on this device only (Priority: P1)

kora and rook keep a random database key; ldgr keeps its vault key and remembers the last key header revision it saw.
Each saves the bytes Rust gives it in a device-only Keychain item, reads them back at launch, and gets a clear answer
when the item is missing, when the device is locked, or when something else is wrong.

**Why this priority**: Every pilot needs it before it can encrypt through shared code: without a place for the key,
there is no library to open.

**Independent Test**: Save, read, replace and delete each kind of item in the iOS Simulator and on macOS, and check
each failure the module reports.

**Acceptance Scenarios**:

1. **Given** 32 bytes for a library's database key, **When** an app saves them, **Then** they are in a device-only
   item that never syncs and can't be restored to another device, and reading it back returns the same bytes.
2. **Given** no item, **When** an app reads it, **Then** the answer is "missing", and nothing else about it.
3. **Given** a device that is locked, or an item the system can't hand over yet, **When** an app reads it, **Then** the
   answer is "not available now", never "missing".
4. **Given** an existing item, **When** an app saves it again without saying it may replace it, **Then** it is refused
   and the item is unchanged.
5. **Given** two libraries of one app, or two apps, **When** each saves its database key, **Then** neither can read or
   replace the other's.

---

### User Story 2 - A person chooses Face ID for a key (Priority: P1)

An app that offers it can save a key so that reading it needs Face ID, Touch ID or the passcode. The system enforces
it; the app's own code can't skip it.

**Why this priority**: The design leaves asking for Face ID to each app; when an app asks, the protection must be
Apple's, not a prompt that code could bypass.

**Independent Test**: Save a protected item, read it with a successful, a cancelled and a failed authentication, and
with no passcode set.

**Acceptance Scenarios**:

1. **Given** an item saved with Face ID, **When** an app reads it, **Then** the system asks, and returns the bytes only
   after a success.
2. **Given** the person cancels, or authentication fails, **When** the read ends, **Then** the answers are "cancelled"
   and "authentication failed", each separate from "missing".
3. **Given** a device with no passcode, **When** an app saves an item with Face ID, **Then** it is refused, never saved
   without protection.
4. **Given** the person changes their enrolled faces or fingerprints, **When** the app reads an item that required the
   current enrolment, **Then** the answer says the item can't be used any more, and the app decides what to do.

---

### User Story 3 - An app protects its library's files (Priority: P1)

An app marks its library folder and files with a file protection class it chooses, keeps them out of device backups,
and checks that both stuck.

**Why this priority**: The library is encrypted, but the key check and the app's other files aren't, and a library
copied into a device backup would leave the device's protection behind. rook and fond already do this, each their own
way.

**Independent Test**: Apply protection and backup exclusion to a folder and its files, read the attributes back, and
check that a class weaker than the app's floor is refused.

**Acceptance Scenarios**:

1. **Given** a folder and a protection class, **When** an app protects it, **Then** the folder and every file in it
   have that class, and new files made in it get it too.
2. **Given** the same folder, **When** an app excludes it from backups, **Then** reading the attribute back shows it is
   excluded.
3. **Given** a request for no protection, **When** an app asks for it, **Then** it is refused.
4. **Given** a platform where a class doesn't exist, such as macOS, **When** an app asks for it, **Then** the answer
   says so, instead of silently doing nothing.

---

### User Story 4 - The app switcher shows no content (Priority: P2)

When the app leaves the screen, the picture the system keeps for the app switcher shows a cover instead of the
person's content.

**Why this priority**: It keeps library content out of a screenshot the system stores, but it isn't needed to encrypt.

**Independent Test**: Move a test app to the background and check the cover is shown before the system takes its
picture.

**Acceptance Scenarios**:

1. **Given** an app with the cover turned on, **When** it becomes inactive, **Then** a cover hides its content, and it
   goes away when the app is active again.
2. **Given** the cover, **When** the app draws it, **Then** the app chooses what the cover looks like; the module only
   decides when it shows.

---

### User Story 5 - Apps test their key code without a real Keychain (Priority: P2)

An app's own tests use the module's test double instead of the Keychain, and can make it return each failure the real
one can.

**Why this priority**: The Keychain is hard to use in automated tests, and the failures that matter most, such as a
locked device, are hard to cause on purpose.

**Independent Test**: Run the same set of behaviour tests against the test double and against the real Keychain, and
check both pass.

**Acceptance Scenarios**:

1. **Given** the test double, **When** a test saves, reads, replaces and deletes items, **Then** it behaves as the real
   Keychain does in User Stories 1 and 2.
2. **Given** a test that asks for a failure, such as "not available now" or "cancelled", **When** the app reads,
   **Then** it gets that failure.

### Edge Cases

- **A key that arrives while the device is locked**, such as at a background launch: the module reports "not available
  now"; it never invents or replaces a key. The app waits.
- **The app is reinstalled.** Device-only items may survive a reinstall on iOS. The module only reports what it finds;
  whether an old key still belongs to the library is Rust's decision ([spec 005](../005-store-safe-opening/spec.md)
  never creates a library because of a key).
- **The device is restored from a backup to a new phone.** Device-only items don't come back, so the key is "missing".
  The format's answer is the recovery code or a backup file, not a new library.
- **An item from another app or library**: names include the library, and items are kept apart by the app's own
  Keychain access group, so one app can't read another's.
- **A secret in memory**: the module hands bytes over and keeps no copy; it never prints them, logs them or puts them in
  an error.
- **Two writes at once**, such as the app and its extension: the second save without "may replace" is refused, as in
  User Story 1.

## Requirements *(mandatory)*

### Functional Requirements

#### Shared rules

- **FR-001**: The modules MUST be plain Swift in `KafkadeKit`, with no Rust, generated bindings or C code, and support
  iOS 17 and macOS 14 or later ([design](../../docs/design.md#swift-packages)).
- **FR-002**: The modules MUST only move bytes and talk to Apple. Every decision about what a result means, such as
  whether a missing key means a new library, stays in the app's Rust code.
- **FR-003**: No error, description, debug output or log MUST contain a key's bytes or a library's content.
- **FR-004**: The modules MUST contain no app names, and take names, the app's Keychain access group and its choices
  from the app.

#### KafkadeKeychain

- **FR-005**: The module MUST save, read, replace and delete device-only items for the database key, the vault key and
  the remembered key header revision, named as the format says where it names them, and otherwise by a rule the plan
  records (D1).
- **FR-006**: Device-only items MUST use only Apple's "this device only" classes and never sync, so a backup can
  restore them only to the same device. An app chooses between "while unlocked" and "after first unlock" for each item.
- **FR-007**: Reading MUST tell apart at least: found, missing, not available now (locked or not yet unlocked),
  cancelled, authentication failed, no longer usable (enrolment changed), and other failures with Apple's status code
  only.
- **FR-008**: Saving MUST refuse to overwrite an existing item unless the app says it may replace it.
- **FR-009**: An app MUST be able to require Face ID for an item. The requirement MUST be set on the item itself, so the
  system enforces it; the module MUST NOT offer a prompt that gates a key by itself. Saving with Face ID on a device
  without a passcode MUST be refused.
- **FR-010**: Synced items are out of scope for this spec (D1).
- **FR-011**: The package MUST offer a test double, in a module apps link only into their tests (plan P1), that behaves like the real Keychain for every operation and result in
  FR-005 to FR-009, and lets a test choose each failure.

#### KafkadeProtection

- **FR-012**: The module MUST apply a file protection class the app chooses to a folder and the files in it, and read
  it back. It MUST refuse "no protection".
- **FR-013**: The module MUST exclude a folder and its files from device backups, and read it back.
- **FR-014**: Where a platform lacks a protection class, the module MUST say so rather than doing nothing silently.
- **FR-015**: The module MUST offer a way to cover the app's content whenever it isn't active, with the app's own
  cover.
- **FR-016**: Wiping everything on the device is out of scope for this spec (D2).

#### Proof and release

- **FR-017**: One set of behaviour tests MUST run against both the test double and the real Keychain.
- **FR-018**: Swift checks MUST run in CI, and **CI Pass** MUST require them (D3).
- **FR-019**: The modules MUST be released in a new kafkade-core version, with its entry in
  [`security/affected.json`](../../security/affected.json) and the changelog.

### Key Entities

- **Keychain item**: a name, the app's access group, a protection class, whether it needs Face ID, and the bytes.
- **Read result**: one of the answers in FR-007.
- **Protection request**: a folder, a file protection class, and whether to exclude it from backups.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every result in FR-007 is produced by at least one test against the real Keychain or, where it can't be
  caused on purpose (such as a locked device), by the test double, with the reason recorded.
- **SC-002**: The same behaviour tests pass against the test double and the real Keychain, 100% of them.
- **SC-003**: Every item the module saves as device-only reads back with a "this device only" class and not
  synchronizable, checked in tests.
- **SC-004**: Every file in a protected folder reports the chosen class and backup exclusion when read back, including
  files made after the request.
- **SC-005**: No text from any error or debug output in the tests contains any byte of a key used in them, checked
  automatically.
- **SC-006**: The Swift checks run on every pull request and **CI Pass** waits for them.
- **SC-007**: kora or rook can keep its database key and protect its library with the modules alone, shown by a sample
  in the tests that does both.

## Assumptions

- The pilots may start with their own Keychain code behind a temporary adapter and switch when this ships (#23).
- Each app keeps its own Keychain access group and entitlements; the module uses what the app passes.
- Phase 1 has no sync, so nothing here writes to iCloud Keychain (D1).
- Face ID is the app's choice, and so is the file protection class; the design leaves both to each app.
- `KafkadeCloud`, and `KafkadeTestSupport` beyond the Keychain test double, are out of scope.
- No app holds real data; nothing migrates from an app's own Keychain items.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys) ("Build ... `KafkadeKeychain` and `KafkadeProtection`").
- **Issue**: #23, beside the pilots in #26.
- **Related ADRs**: None in this repository. The format's [keys](../../docs/vault-format.md#keys) and D9; the design's
  [Swift packages](../../docs/design.md#swift-packages); spec 002, which kept `KafkadeKit`'s planned shape.

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-27 against each app's main branch.

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core | No Swift code. `KafkadeKit` exists only as a plan; spec 002's prototype was discarded | `docs/design.md`, spec 002 |
| kora | A prototype Keychain store with each accessibility class, device-only or synced, refusing device-only and synced together; missing read as missing | kora `apple/TrustLab/LabKit/Sources/KoraTrustLabKit/Keychain.swift` |
| rook | Device-only, while-unlocked items; `.complete` protection and backup exclusion on its storage | rook `apple/Rook/Storage.swift`, `RecoveryStorage.swift` |
| ldgr | Device-only vault key gated by Keychain access control; tells a locked Keychain from a missing item; a privacy cover when inactive | ldgr `apps/ios/ldgr/Sources/Services/KeychainManager.swift`, `ActivityMonitor.swift` |
| toku | A synced sync key; library and its files under `.completeUntilFirstUserAuthentication` | toku `toku-apple/TokuKit/Sources/TokuKit/Sync/KeychainSyncKeyStore.swift` |
| fond | Device-only vault key; synced sync key; Face ID through an app-side prompt only; `.complete` on its vault folder; a privacy cover when inactive | fond `apple/FondApp/Sources/VaultKey.swift`, `SyncController.swift`, `FondApp.swift` |
| brega | Device-only vault key that needs a passcode and Face ID through Keychain access control; cancelled, failed and locked told apart | brega `apps/brega/Sources/Brega/Core/VaultKeyStore.swift` |
| kento | No Keychain use; its storage is excluded from backups | kento `apps/ios/Kento/App/StorageLocation.swift` |
| All apps | No Keychain test double anywhere | Survey on 2026-12-27 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: New Keychain items for the database key, vault key and remembered revision, named
  as the format says or as the plan records (D1). No app has real data, so nothing migrates.
- **Encryption, keys, and secrets**: Keys stay on the device, in "this device only" classes: never synced, and never
  restored to another device, in this phase. Face ID, when an app asks for it, is enforced by the Keychain itself. The
  modules hold no copy of a key.
- **Interruption and recovery**: Saving without "may replace" never overwrites; a failed write leaves the old item. A
  missing or unavailable key is reported, never replaced.
- **Privacy**: No telemetry. Errors carry Apple's status codes, never key bytes. The app-switcher cover keeps content
  out of the system's snapshot.

## Out of scope

- Synced items and iCloud Keychain (D1): the root key's item and the synced key header item come with sync, Phase 3.
- Wiping everything on the device (D2): Phase 2, "delete everything on this device".
- `KafkadeCloud`, and the rest of `KafkadeTestSupport` beyond the Keychain test double (plan P1).
- Any screen or wording, including what the app-switcher cover looks like.
- Adopting the modules in any app.

## Decisions

### D1: Synced Keychain items now or with sync

The format names two synced items: the Standard root key's (`root.<library_id>.<key id>`) and the Protected key
header's (`header.<library_id>.<commit>`). Both serve devices that sync.

- **Options**:
  - **A: device-only items now; synced items with sync in Phase 3.** The pilots need only device-only keys, and the
    synced items' rules (key changes, turning iCloud Keychain on and off) belong with sync.
  - **B: both now.** One module finished at once, but half of it unused until Phase 3, and its rules can't be tested
    against real sync yet.
- **Recommendation**: **A**. Each part is built when an app first needs it, as spec 004 did for `kafkade-crypt`.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Device-only items now; synced items with sync in Phase 3**

### D2: Wiping the device now or with deletion

Issue #23 lists wiping the device. The roadmap puts "delete everything on this device" in
[Phase 2](../../docs/roadmap.md#phase-2-backups-and-deletion), with backups.

- **Options**:
  - **A: with Phase 2's deletion.** Wiping has to know every file and item the shared code makes, including backups,
    which don't exist yet.
  - **B: now, for Keychain items and the library's files.** Useful to the pilots' tests, but redone when backups and
    sync add more to delete.
- **Recommendation**: **A**, as the roadmap orders it.
- **Status**: Decided by the maintainer on 2026-12-27: **A. With Phase 2's deletion**

### D3: Where the Swift checks run

The real Keychain and file protection need Apple's systems: macOS, and the iOS Simulator.

- **Options**:
  - **A: GitHub's own macOS runners.** Free for a public repository, and isolated from the maintainer's machines, so a
    pull request from a fork can't reach them.
  - **B: the maintainer's own Macs, as self-hosted runners.** Faster and already set up for the apps, but they run
    code from pull requests on the maintainer's machines, which a public repository has to fence off.
- **Recommendation**: **A**. This repository takes outside issues, and its checks change rarely.
- **Status**: Decided by the maintainer on 2026-12-27: **A. GitHub's own macOS runners**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | D1 to D3 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-27 | Spec | Accepted by the maintainer, with D1 to D3 as recorded above. Planning and implementation aren't authorized by this |
