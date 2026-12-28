# Research: KafkadeKeychain and KafkadeProtection Swift modules

Checked on 2026-12-27, with Xcode 27.3 and Swift 6.4 on the maintainer's Mac. Behaviour marked **verify first** is
from Apple's documentation and the apps' code, not yet run here; the first tasks prove it with tests before anything
relies on it, as spec 005 did for SQLite.

## R1: The Keychain calls and attributes

- **Decision**: Generic-password items (`kSecClassGenericPassword`) through `SecItemAdd`, `SecItemCopyMatching`,
  `SecItemUpdate` and `SecItemDelete`, always with:
  - `kSecUseDataProtectionKeychain: true`, so macOS uses the same Keychain and rules as iOS;
  - `kSecAttrService` set to the service the app passes, and `kSecAttrAccount` to the item's name;
  - `kSecAttrAccessGroup` set to the group the app passes, when it passes one;
  - `kSecAttrSynchronizable: false`, explicitly, on every add and every query (D1);
  - `kSecAttrAccessible` set to `WhenUnlockedThisDeviceOnly` or `AfterFirstUnlockThisDeviceOnly`, as the app chooses
    (FR-006); or, with Face ID, `kSecAttrAccessControl` built with `WhenPasscodeSetThisDeviceOnly` (R3).
- **Rationale**: These are the calls every app already uses (kora, rook, ldgr, fond, brega). The data protection
  Keychain on macOS keeps one set of rules for both platforms. Naming the service and group explicitly keeps one app's
  or library's items apart from another's (spec, edge cases). Setting "not synchronizable" on queries as well as adds
  means an item someone else made synced is never read as device-only.
- **Alternatives considered**: `kSecClassKey` items (meant for keys the system uses for cryptography, not stored bytes);
  the legacy file-based macOS Keychain (different rules from iOS, and deprecated for new code).

## R2: Telling results apart

- **Decision**: Map Apple's status codes to the read results in [data-model.md](data-model.md#read-results), and report
  any other code as "other failure" with the code only.

  | Status | Code | Result |
  | --- | --- | --- |
  | `errSecSuccess` | 0 | Found |
  | `errSecItemNotFound` | -25300 | Missing, unless R4's check says the item exists but can't be used |
  | `errSecInteractionNotAllowed` | -25308 | Not available now |
  | `errSecUserCanceled` | -128 | Cancelled |
  | `errSecAuthFailed` | -25293 | Authentication failed |
  | `errSecDuplicateItem` | -25299 | (on save) Already exists |
  | `errSecMissingEntitlement` | -34018 | Other failure: the app's entitlements are wrong |

- **Rationale**: ldgr and brega already tell "locked" apart from "missing" this way; kora treats not-found as missing.
  "Not available now" must never read as "missing", or an app's Rust code could be told no key exists while the device
  is simply locked (FR-007).
- **Verify first**: that a read of a "while unlocked" item while the protected data is unavailable gives -25308 on the
  iOS Simulator, which may not model a locked device. If it can't be caused there, the test double covers it and the
  plan records why (SC-001 allows this).
- **Verified on 2026-12-27** (T007, `swift/TestHost/Tests/VerifyFirstHosted.swift`, iOS 18.2 Simulator, hosted):
  saving, reading and deleting work; a locked device can't be caused in the Simulator, so `notAvailableNow` comes from
  the test double (SC-001). An update changes an item's bytes and protection in one step, which `replacing: true`
  uses.

## R3: Face ID

- **Decision**: An item with Face ID is saved with a `SecAccessControl` made by `SecAccessControlCreateWithFlags`, with
  `kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly` and one of two flags the app chooses:
  - `.userPresence`: Face ID, Touch ID or the passcode; survives enrolment changes.
  - `.biometryCurrentSet`: only the faces or fingerprints enrolled now; the item can't be used after enrolment changes
    (spec, User Story 2, scenario 4).

  Reads pass an `LAContext` only to set the prompt text the app gives; the system decides.
- **Rationale**: The access control lives on the item, so the system enforces it; an app-side `LAContext` check alone,
  as fond has today, could be skipped by code (FR-009). `WhenPasscodeSetThisDeviceOnly` makes saving fail when no
  passcode is set, instead of saving the key unprotected. brega and ldgr already use this pattern.
- **Alternatives considered**: `.biometryAny` (accepts newly enrolled faces, which defeats the reason to choose
  biometry over the passcode); gating with `LAContext.evaluatePolicy` alone (not enforced by the system).

## R4: "No longer usable" after enrolment changes

- **Decision** (revised after the independent review): when any read finds nothing, ask again for the item's
  attributes only, without data and without any prompt, through an `LAContext` with `interactionNotAllowed`. Only a
  confirmed absence (`errSecItemNotFound`) is "missing"; if the item is there, "no longer usable"; if the device is
  locked, "not available now"; any other status is a failure with its number. Asking for every item, not only
  `.biometryCurrentSet` ones, keeps the result the same however the app describes the item, as the test double does.
  Whether an enrolment change leaves the item findable this way is still to be seen on a device; the test double
  covers the result meanwhile.
- **Verify first**: what Apple returns for an item invalidated by an enrolment change. The Simulator can change its
  enrolment (Features, Face ID, Enrolled), which may or may not invalidate items as a device does. If the Simulator
  doesn't, the result is tested with the test double, and once on a device during a pilot, recorded in the plan.
- **Verified on 2026-12-27** (T007): the Simulator doesn't enforce Face ID at all. It saves `.userPresence` and
  `.biometryCurrentSet` items with no face enrolled and hands them back with no prompt. So `cancelled`,
  `authenticationFailed` and `noLongerUsable` come from the test double (SC-001); the real behaviour is for a device.

## R5: File protection and backup exclusion

- **Decision**: `FileManager.setAttributes([.protectionKey: …])` on the folder and on each file in it, read back with
  `attributesOfItem`; `URLResourceValues.isExcludedFromBackup = true` on the folder, read back with `resourceValues`.
  The app chooses the class: `.complete`, `.completeUnlessOpen` or `.completeUntilFirstUserAuthentication`. `.none` is
  refused.
- **Rationale**: rook and toku use these calls today. On iOS, files made in a folder take the folder's class, which is
  how new files get it (SC-004). The class choice stays with the app because it decides whether the app can work in the
  background while the phone is locked: a library under `.complete` can't be opened then
  ([design](../../docs/design.md#two-key-policies)).
- **Verify first**: that new files inherit the folder's class on the iOS Simulator, and what macOS does with the
  protection key. Apple documents file protection classes for iOS; on macOS the module reports "not supported" for the
  class rather than claiming it was applied (FR-014). Backup exclusion works on both.
- **Verified on 2026-12-27** (T008): the Simulator accepts a protection class but reports none back, for folders and
  files alike, so SC-004 can't be proved there; the plan's Revision 3 proposes how. Backup exclusion reads back on the
  folder; files inside it report `false` themselves, so `inspect` counts a file as excluded when its folder is.

## R6: The app-switcher cover

- **Decision**: A SwiftUI view modifier that overlays the app's own cover view whenever `scenePhase` isn't `.active`,
  for SwiftUI apps; and a small function an app can call from UIKit's scene callbacks. The decision when to show it is
  one pure function, tested directly.
- **Rationale**: fond and ldgr do this today; iOS takes the app-switcher picture after the scene leaves the active
  state, so covering on `.inactive` is in time. What the cover shows is the app's (FR-015).
- **Alternatives considered**: blurring the content (a blur can still show shapes and lengths of text); covering only on
  `.background` (too late for the picture).

## R7: Where the Keychain test double lives

- **Decision**: In a separate module and product, `KafkadeTestSupport`, which apps add only to their test targets. See
  plan P1.
- **Rationale**: The [design](../../docs/design.md#swift-packages) already plans "a fake iCloud and Keychain" in
  `KafkadeTestSupport`. A fake in `KafkadeKeychain` itself could be wired into a release build by mistake: it forgets
  keys at every launch, so the app's Rust code would see the key "missing" and could never open the library again.

## R8: Testing against the real Keychain

- **Decision**: One set of behaviour tests, written against the module's protocol, runs against the test double with
  `swift test` on macOS, and against the real Keychain in the iOS Simulator with `xcodebuild test`. The real-Keychain
  run on macOS isn't attempted.
- **Rationale**: The data protection Keychain on macOS refuses an unsigned test runner (`errSecMissingEntitlement`); a
  signed host app with entitlements would need signing in CI. The iOS Simulator runs package tests without signing.
- **Verify first**: that `xcodebuild test` of the package's tests in the iOS Simulator can add and read data protection
  Keychain items without a host app or entitlements. If not, add a minimal unsigned test host app under `swift/` and
  record it as a plan revision.
- **Verified on 2026-12-27** (T006, `swift/Tests/VerifyFirst/KeychainInSimulatorTests.swift`, Xcode 27.3, iOS 18.2
  Simulator): without a host app, every Keychain call returns `errSecMissingEntitlement` (-34018). A throwaway hosted
  test, built outside the repository with an app signed ad hoc (`CODE_SIGN_IDENTITY: "-"`, no team), added, read and
  deleted an item (0, 0 with 3 bytes, 0). So the real-Keychain tests need a host app; the plan's Revision 2 proposes
  how. Also seen: the Simulator reports a passcode as set, and no Face ID enrolled (`LAError` -7).

## R9: CI

- **Decision**: A new **Swift** job on GitHub's macOS runners (spec D3), pinned to one runner image and one Xcode
  version by `xcode-select`, running `swift build`, `swift test`, and `xcodebuild test` on one iOS Simulator. **CI Pass**
  adds it to `needs`; the job named `CI Pass` keeps its name.
- **Rationale**: The repository's Actions policy allows only `actions/checkout`, so the job uses the Xcode already on
  the image rather than a setup action. Pinning the image and Xcode keeps a runner update from changing results
  silently.
- **Verify first**: which macOS image and Xcode version GitHub offers when the job is written, and that it has an iOS
  Simulator runtime at or above iOS 17.

## R10: Swift settings

- **Decision**: `swift-tools-version: 6.0`, Swift 6 language mode, no dependencies, platforms iOS 17 and macOS 14
  ([design](../../docs/design.md#swift-packages)). Every public type is `Sendable`. `Package.swift` at the repository
  root, sources under `swift/Sources/<Module>/`, tests under `swift/Tests/` ([conventions](../../docs/conventions.md#layout)).
- **Rationale**: rook and kora compile in Swift 6 mode, and spec 002's prototype proved the package shape with both
  binding styles. Strict concurrency catches sharing mistakes at compile time.
