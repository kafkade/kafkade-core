# Tasks: KafkadeKeychain and KafkadeProtection Swift modules

**Input**: Design documents from `/specs/007-swift-keychain-protection/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Implementation authorized by the maintainer on 2026-12-27 ("/speckit-implement /rubberduck"), with a review
by a model from another family.

**Tests**: Included. The spec requires them: one set of behaviour tests against both the test double and the real
Keychain (FR-017), and SC-001 to SC-007 are test results. In each story, tests come first and must fail before the
code is written.

**Organization**: By user story, in the order the code needs them. The real Keychain store and the test double's basic
behaviour come together in User Story 1, because the shared behaviour tests run against both; User Story 5 adds the
double's failure controls that apps use.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Every commit, push, pull request, tag and release is one of these.

## Path Conventions

- Swift lives under `swift/` with `Package.swift` at the root ([plan](plan.md#source-code)).
- Contracts: [keychain.md](contracts/keychain.md), [protection.md](contracts/protection.md). Fields and results:
  [data-model.md](data-model.md).
- **Test data is made up.** Services such as `test.kafkade.keychain`, made-up 16-byte library ids, keys such as 32
  copies of one byte. Each test deletes the items it made.

---

## Phase 1: Setup

**Purpose**: The format names the items, and an empty package builds and is checked in CI.

- [x] T001 Add the device-only Keychain item names to "Keys" in `docs/vault-format.md`, worded exactly as in [contracts/item-names.md](contracts/item-names.md) (plan P2) (verified: added under "Keys" after the Standard paragraph; `npm run lint:markdown` passed)
- [x] T002 **Maintainer**: read T001's wording. Agents stop here until the maintainer accepts it or asks for changes (verified: accepted by the maintainer on 2026-12-27, "accept the wording")
- [x] T003 Create `Package.swift` at the repository root: `swift-tools-version: 6.0`, package `KafkadeKit`, platforms iOS 17 and macOS 14, Swift 6 language mode, no dependencies, products `KafkadeKeychain`, `KafkadeProtection` and `KafkadeTestSupport`, targets under `swift/Sources/` and test targets `KafkadeKeychainTests`, `KafkadeProtectionTests` and `VerifyFirst` under `swift/Tests/` (research R10); each target holds one file with a doc comment, and each test target one passing placeholder test (verified: `swift build` and `swift test` pass on macOS; `xcodebuild test -scheme KafkadeKit-Package` passes on an iOS 18.2 Simulator)
- [x] T004 Add a **Swift** job to `.github/workflows/ci.yml`: a pinned GitHub macOS runner image, `sudo xcode-select -s` to a pinned Xcode on that image, then `swift build`, `swift test`, and `xcodebuild test -scheme KafkadeKit-Package -destination 'platform=iOS Simulator,…'` on a named iOS 17 or later simulator; add `swift` to **CI Pass**'s `needs`, keeping the job name `CI Pass` (research R9, spec D3). Check the image's available Xcode and simulator versions first, and record them in the job's comments (verified: the job parses (Ruby YAML), **CI Pass** `needs` includes `swift`; pinned to `macos-26` and Xcode 26.6 with an iPhone 17 on iOS 26.5, checked against actions/runner-images on 2026-12-27; the CI run is pending)
- [x] T005 [P] Confirm `.gitignore` already covers `/.build/` and `/.swiftpm/`, and `.markdownlint-cli2.jsonc` ignores nothing new; run `swift build` and `swift test` locally (verified: `.gitignore` has `/.build/` and `/.swiftpm/`; local build and tests pass)

**Checkpoint**: `swift build`, `swift test` and the simulator run pass on the empty package; Rust checks unchanged.

---

## Phase 2: Foundational

**Purpose**: Verify Apple's behaviour first, then the types every story uses.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [x] T006 Verify first (research R8): in `swift/Tests/VerifyFirst/KeychainInSimulatorTests.swift`, add, read and delete a data protection Keychain generic password in the iOS Simulator with `xcodebuild test`, without a host app or entitlements. If it fails, stop and propose a plan revision (a minimal unsigned test host) (verified: unhosted package tests get `errSecMissingEntitlement`; a throwaway hosted test works; work stopped here and plan Revision 2 is proposed)
- [x] T007 Verify first (research R2, R4): in the same folder, record what the Simulator returns for a "while unlocked" item when protected data is unavailable, if it can be caused, and for a `.biometryCurrentSet` item after toggling Face ID enrolment (`xcrun simctl` or the Simulator's Features menu, from the test or by hand with the steps written down). Record each finding in `research.md` under "Verified"; results the Simulator can't produce are listed for the test double (SC-001) (verified: hosted, iOS 18.2 Simulator; Face ID isn't enforced and a locked device can't be caused, so those results come from the double; an update changes bytes and protection together; recorded in research R2 and R4)
- [x] T008 Verify first (research R5): in `swift/Tests/VerifyFirst/FileProtectionTests.swift`, check in the iOS Simulator that a folder's protection class is set and read back, that a file made in it afterwards takes the class, and what macOS returns for the protection key; record the findings in `research.md` (verified: the Simulator reports no protection class back; backup exclusion marks only the folder; recorded in research R5; this differs from the research, so plan Revision 3 is proposed and User Story 3 waits)
- [x] T009 [P] Create the shared types in `swift/Sources/KafkadeKeychain/`: `KeychainStore`, `KeychainItem` with its named constructors, `LibraryID`, `Availability`, `FaceID`, `ReadResult`, `SaveResult`, `DeleteResult`, as in [contracts/keychain.md](contracts/keychain.md) and [data-model.md](data-model.md#keychain-items) (`KeychainItem.service` non-empty, `KeychainItem.bytes` 1 to 4,096, `KeychainItem.faceID` as listed; `LibraryID` exactly 16 bytes); every type `Sendable`, and every `description` and `debugDescription` free of bytes (verified: `swift build`; result types hide bytes in `description`, `debugDescription` and reflection)
- [x] T010 [P] Create `FileProtection` and `ProtectionResult` in `swift/Sources/KafkadeProtection/`, as in [contracts/protection.md](contracts/protection.md) and [data-model.md](data-model.md#protection-requests) (`protection` never "none") (verified: `swift build`; `FileProtection` has no "none"; `Inspection` added for read-back)

**Checkpoint**: the Simulator behaviours are recorded; the types compile on macOS and iOS.

---

## Phase 3: User Story 1 - An app keeps its keys on this device only (Priority: P1) 🎯 MVP

**Goal**: Save, read, replace and delete device-only items, with distinct results.

**Independent Test**: The shared behaviour tests pass against both stores, and every saved item reads back as "this
device only" and not synchronizable.

### Tests for User Story 1

- [x] T011 [US1] Write the shared behaviour tests in `swift/Tests/KafkadeKeychainTests/KeychainBehaviour.swift` as functions taking any `KeychainStore`: save and read each named item (`databaseKey`, `vaultKey`, `headerSeen`); read a missing item; save twice without replacing (`alreadyExists`, bytes unchanged); replace; delete, and delete a missing item; two services and two library ids kept apart; bytes of 0 and 4,097 refused without calling the Keychain. Call them from `SystemKeychainTests.swift` (iOS Simulator only) and `KeychainDoubleTests.swift`. They must fail first (verified: failed before the stores existed; the shared checks live in `KafkadeTestSupport` as `KeychainConformance`, run from `KeychainDoubleTests.swift` and, hosted, `swift/TestHost/Tests/SystemKeychainTests.swift`)
- [x] T012 [P] [US1] Write `swift/Tests/KafkadeKeychainTests/AttributesTests.swift`: every item `SystemKeychain` saves reads back with a "this device only" accessibility and `kSecAttrSynchronizable` false (SC-003), in the iOS Simulator (verified: hosted `savedItemsAreDeviceOnly` passed: each class read back, not synchronizable)

### Implementation for User Story 1

- [x] T013 [US1] Implement `SystemKeychain` in `swift/Sources/KafkadeKeychain/SystemKeychain.swift` with the queries in research R1 and the status mapping in research R2, using the "Verified" findings from T007 (verified: hosted `theRealKeychainBehavesAsItMust` passed)
- [x] T014 [P] [US1] Implement `KeychainDouble`'s storage and rules in `swift/Sources/KafkadeTestSupport/KeychainDouble.swift`: items keyed by service, access group and name; the same results and limits as `SystemKeychain`; thread-safe (plan P1) (verified: `theTestDoubleBehavesLikeAKeychain` passed)
- [x] T015 [US1] Run `swift test` and the simulator run until T011 and T012 pass (verified: `swift test` 9 Keychain tests and the hosted run, 7 tests, passed)

**Checkpoint**: an app can keep its database key on the device; both stores agree.

---

## Phase 4: User Story 2 - A person chooses Face ID for a key (Priority: P1)

**Goal**: Face ID set on the item itself, with distinct results for cancel, failure and enrolment changes.

**Independent Test**: Save Face ID items and read them with each outcome, in the Simulator where it can cause them and
with the test double otherwise.

### Tests for User Story 2

- [x] T016 [US2] Add to `KeychainBehaviour.swift`: a `userPresence` and a `currentBiometry` item save and read; `cancelled`, `authenticationFailed` and `noLongerUsable` reads; `passcodeNotSet` on save; each produced by the real Keychain where T007 found it can be, otherwise by the double, with the reason noted in the test. They must fail first (verified: passed; they didn't fail first, because T013 already held the Face ID code)

### Implementation for User Story 2

- [x] T017 [US2] In `SystemKeychain.swift`, build the access control with `SecAccessControlCreateWithFlags`, `kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly` and `.userPresence` or `.biometryCurrentSet` (`KeychainItem.faceID`, data-model.md); pass an `LAContext` only for the prompt text; implement research R4's attributes-only check for `noLongerUsable`. No `evaluatePolicy` anywhere (FR-009) (verified: `SecAccessControlCreateWithFlags` with `WhenPasscodeSetThisDeviceOnly`; `LAContext` only for the prompt and the passcode check; no `evaluatePolicy`; hosted `faceIDItemsSaveReadAndDelete` passed)
- [x] T018 [US2] Mirror the Face ID rules in `KeychainDouble.swift`, and run the tests until T016 passes (verified: `FaceIDTests.swift` passed against the double, including no passcode and an enrolment change)

**Checkpoint**: Face ID is the system's to enforce, and every outcome has its own result.

---

## Phase 5: User Story 3 - An app protects its library's files (Priority: P1)

**Goal**: Apply and read back a file protection class and backup exclusion.

**Independent Test**: Protect a folder in the Simulator, add a file, read both back; ask on macOS and get
`notSupported`.

### Tests for User Story 3

- [x] T019 [US3] Write `swift/Tests/KafkadeProtectionTests/FileProtectorTests.swift`: each class applied to a folder with files and read back, including a file made afterwards (SC-004); backup exclusion read back; on macOS `notSupported` for the class and nothing changed; errors carry numbers, never paths. They must fail first (verified: failed to compile before `FileProtector` existed; against a fake file system, per plan Revision 3, plus a macOS test with the real file system and hosted tests)

### Implementation for User Story 3

- [x] T020 [US3] Implement `FileProtector` in `swift/Sources/KafkadeProtection/FileProtector.swift`: `protect`, `excludeFromBackup` and `inspect`, as in research R5 and the "Verified" findings from T008 (`ProtectionRequest.protection` and `excludeFromBackup`, data-model.md) (verified: `swift test` 7 protection tests; hosted `protectionAppliesAndExclusionReadsBack` passed; Apple's calls sit behind the internal `ProtectionFileSystem` seam)
- [x] T021 [US3] Run `swift test` and the simulator run until T019 passes (verified: `swift test` and the hosted run passed; `protectionReadsBackOnADevice` is skipped in the Simulator and waits for the device run)

**Checkpoint**: User Stories 1 to 3 together are what a pilot needs to keep its key and protect its library.

---

## Phase 6: User Story 4 - The app switcher shows no content (Priority: P2)

**Goal**: A cover the app supplies, shown whenever the scene isn't active.

**Independent Test**: `shouldCover` for each scene phase; the modifier in the sample.

- [x] T022 [P] [US4] Write `swift/Tests/KafkadeProtectionTests/CoverTests.swift`: `shouldCover` is true for `.inactive` and `.background` and false for `.active`. It must fail first (verified: failed before `Cover.swift` existed, then passed)
- [x] T023 [US4] Implement `shouldCover` and `View.coverWhenInactive` in `swift/Sources/KafkadeProtection/Cover.swift` (research R6); the module only decides when; the app's view is the cover (verified: `swift test` passed)

---

## Phase 7: User Story 5 - Apps test their key code without a real Keychain (Priority: P2)

**Goal**: Apps can make the test double return each failure.

**Independent Test**: A test uses `failNext` and `simulateEnrolmentChange` and gets each result.

- [x] T024 [US5] Write `swift/Tests/KafkadeKeychainTests/KeychainDoubleControlsTests.swift`: `failNext` for read, save and delete gives each result in data-model.md's "Read results", once; `simulateEnrolmentChange` makes `currentBiometry` items `noLongerUsable` and leaves others alone. It must fail first (verified: written after T025's code existed in T014, then passed: every read result once, failed saves and deletes change nothing, access groups kept apart)
- [x] T025 [US5] Implement `failNext` and `simulateEnrolmentChange` in `KeychainDouble.swift`, as in [contracts/keychain.md](contracts/keychain.md) (verified: `failNextRead`, `failNextSave`, `failNextDelete`, `simulateEnrolmentChange`; names differ from the contract's sketch, behaviour as described)

---

## Phase 8: Polish and cross-cutting concerns

- [x] T026 [P] Write `swift/Tests/KafkadeKeychainTests/SecrecyTests.swift`: for every result and type, `String(describing:)` and `String(reflecting:)` contain no byte of the made-up key, in raw, hexadecimal or Base64 form (SC-005); include one test that proves the check catches a planted leak (verified: `SecrecyTests.swift` passed, including a test that catches a planted leak; the double's reflection shows nothing it holds)
- [x] T027 [P] Write `swift/Tests/KafkadeProtectionTests/SampleTests.swift`, the sample of SC-007: keep a made-up database key with `KeychainItem.databaseKey` and protect a library folder with `FileProtector`, using only the modules, in the iOS Simulator (verified: hosted `aPilotKeepsItsKeyAndProtectsItsLibrary` passed, in `swift/TestHost/Tests/ProtectionHostedTests.swift`)
- [x] T028 Review `swift/`: no Rust, C or bindings; no `kSecAttrSynchronizable: true`; no `evaluatePolicy`; no wipe; no app names (search for the eight apps and cork); no printing or logging. Record the findings in the plan's Verification table (verified: no Rust, C or binding files; `kSecAttrSynchronizable` only `false`; no `evaluatePolicy`; no wipe; no app names; no printing or logging)
- [x] T029 [P] Update `docs/conventions.md` (the layout says `Package.swift` and `swift/` exist; how an app adds the products, with `KafkadeTestSupport` only in test targets), `docs/design.md`'s status line, `README.md` and the "Start here" sentence in `AGENTS.md`, to say the two modules exist, unreleased (verified: conventions (layout, how apps add the products), design status, README and AGENTS.md updated; `npm run lint:markdown` passed)
- [x] T030 [P] Add an Unreleased "Added" entry to `CHANGELOG.md`: `KafkadeKit`'s `KafkadeKeychain`, `KafkadeProtection` and `KafkadeTestSupport`, what each does, iOS 17 and macOS 14; and under "Changed", the vault format's device-only item names (verified: Unreleased "Added" and "Changed" entries; `npm run lint:markdown` passed)

---

## Phase 9: Verification and documentation

- [x] TV01 Run every command in [quickstart.md](quickstart.md) and the repository's checks (`cargo fmt --check`, both clippy runs, `cargo test --locked` plain and with `--features sqlcipher-tests`, `cargo +1.91 check --locked`, `scripts/check-crypt-deps.sh`, `cargo deny check`, `npm run lint:markdown`, `npm run check:affected`); fill the plan's Verification table, including SC-001's list of where each read result was produced. Mark CI and the release as pending (verified: every command passed on 2026-12-27; the plan's Verification table is filled; the device run, CI and the release are pending; the review by GPT-6.3 Astra is recorded in the plan's Revisions)
- [x] TV02 Set the spec's and plan's status to "Implemented", not released (verified: spec and plan set to "Implemented", with the device run and the release pending)
- [x] TV03 **Maintainer**: review, commit and open the pull request; confirm the Swift job ran and **CI Pass** waited for it; then release `v0.2.1` with its `security/affected.json` entry (verified: #35's Swift job and **CI Pass** succeeded; released as `v0.2.1` in #39 on 2026-12-28, with its `security/affected.json` entry)

---

## Dependencies and execution order

- **Setup**: T001 and T002 first (the format before the code); T003 to T005 then.
- **Foundational**: T006 to T008 first and may stop the work; T009 and T010 side by side after them.
- **User Story 1**: needs Phase 2. **User Story 2** builds on User Story 1's files. **User Story 3** needs only Phase 2
  and can run beside User Stories 1 and 2. **User Story 4** needs only T010. **User Story 5** needs User Story 2.
- **Polish and verification**: last.
- `SystemKeychain.swift` (T013, T017) and `KeychainDouble.swift` (T014, T018, T025) are each changed in order, never
  side by side.

### Parallel opportunities

- T009 and T010; T012 beside T013; T014 beside T013.
- User Story 3 (T019 to T021) and User Story 4 (T022, T023) beside User Stories 1 and 2.
- T026, T027, T029 and T030.

## Parallel example: after Phase 2

```text
Task: "Implement SystemKeychain"                      (T013)
Task: "Implement KeychainDouble's storage and rules"  (T014)
Task: "Write FileProtectorTests"                      (T019)
Task: "Write CoverTests"                              (T022)
```

## Implementation strategy

### MVP first

1. Phase 1, including the maintainer's reading of the format wording (T002).
2. Phase 2, stopping if a verify-first check differs from the research.
3. User Stories 1 and 3: a pilot can keep its database key and protect its library.
4. **Stop and validate** with the quickstart.

### Incremental delivery

1. User Story 2 (Face ID), then User Stories 4 and 5.
2. Polish and verification; the release is the maintainer's.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task line.
- If the implementation contradicts the plan, stop and propose a revision for the plan's "Revisions" section.
- Follow the repository's Git policy. Never commit: stage each finished phase and propose a commit as
  `/speckit-git-commit` describes.

## Deferred

- [ ] TD01 **Maintainer**, once they have a signing team: run the hosted tests on a physical iPhone, as [quickstart.md](quickstart.md) describes, and record the result for SC-004 and the Face ID prompt in the plan's Verification table (plan Revision 3, amended; tracked in #40)
