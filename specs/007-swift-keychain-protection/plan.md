# Implementation Plan: KafkadeKeychain and KafkadeProtection Swift modules

**Branch**: `007-swift-keychain-protection` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

**Status**: Accepted. P1 and P2 decided.

## Summary

Add the repository's first Swift code: the `KafkadeKit` package with two modules, and a third for tests. `KafkadeKeychain`
keeps the database key, the vault key and the remembered key header in device-only Keychain items (spec D1). Each read
gives one of seven distinct results, and Face ID, when an app asks for it, is set on the item so the system enforces it.
`KafkadeProtection` applies the file protection class an app chooses to its library folder, refuses "none", excludes
the folder from backups, reads both back, and covers the app's content in the app switcher. `KafkadeTestSupport` holds a
Keychain test double that apps add only to their test targets (P1). One set of behaviour tests runs against the double
on macOS and against the real Keychain in the iOS Simulator. A new **Swift** CI job on GitHub's macOS runners (spec D3)
joins **CI Pass**. The device-only item names go into the vault format first (P2). Wiping waits for Phase 2 (spec D2).

## Technical Context

**Language/Version**: Swift 6 language mode, `swift-tools-version: 6.0`; built with the Xcode the CI job pins
(research R9). Locally: Xcode 27.3, Swift 6.4.

**Primary Dependencies**: none. Apple's Security, LocalAuthentication, Foundation and SwiftUI frameworks only.

**Storage**: the data protection Keychain; file attributes.

**Testing**: XCTest or Swift Testing: `swift test` on macOS (test double, protection logic, secrecy), and `xcodebuild
test` in the iOS Simulator (real Keychain, file protection).

**Target Platform**: iOS 17 and macOS 14 or later.

**Project Type**: a Swift package beside the Rust workspace, as the [conventions](../../docs/conventions.md#layout)
lay out.

**Performance Goals**: none beyond the system's own; each call is one Keychain or file operation.

**Constraints**: plain Swift, no Rust, bindings or C (FR-001); no app names (FR-004); no key bytes in any text
(FR-003); no synced items (D1); no wipe (D2).

**Scale/Scope**: about 600 lines of Swift, about 800 lines of tests, one CI job, and a short addition to the format.

Every unknown is answered in [research.md](research.md). Four behaviours are marked **verify first** there (R2, R4,
R5, R8) and the first tasks test them before anything relies on them.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | Classes, Face ID, the cover's look and every name's service and group come from the app; the modules only carry them out | Pass |
| Code earns its place: two apps and protects data | Every encrypting app needs its key kept and its files protected; six apps have their own versions today | Pass |
| Rust decides, Swift carries | The modules report results; whether a missing key means anything is the app's Rust code's decision. No Rust, UniFFI or C in the package | Pass |
| `kafkade-crypt` has no file, network or platform access | Unchanged; platform access is in Swift, where it belongs | Pass |
| Don't invent cryptography | None: Apple's Keychain and file protection | Pass |
| Never fall back to plaintext, or create, reset or replace a library | "No protection" can't be asked for; a save never overwrites unless allowed; no result creates or replaces anything | Pass |
| No telemetry; no secrets in logs or errors | No output; results carry status numbers only; a secrecy test checks it | Pass |
| Saved formats need a spec and approval first | The device-only item names go into the format first, with the maintainer's approval (P2) | Pass |
| Test data is made up | Made-up keys, services and library ids | Pass |
| Checks: add Swift checks with the first Swift code, and include every required job in **CI Pass** | A **Swift** job, added to **CI Pass**'s `needs`; the job name `CI Pass` stays | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/007-swift-keychain-protection/
├── spec.md
├── plan.md                 # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── keychain.md         # KafkadeKeychain and the test double
│   ├── protection.md       # KafkadeProtection
│   └── item-names.md       # the format addition, as proposed (P2)
├── checklists/requirements.md
└── tasks.md                # made by /speckit-tasks after approval
```

### Source code

```text
Package.swift                                   # KafkadeKit: products KafkadeKeychain, KafkadeProtection, KafkadeTestSupport
swift/
├── Sources/
│   ├── KafkadeKeychain/                        # KeychainStore, KeychainItem, SystemKeychain, results, names
│   ├── KafkadeProtection/                      # FileProtector, the cover modifier
│   └── KafkadeTestSupport/                     # KeychainDouble (P1)
└── Tests/
    ├── KafkadeKeychainTests/                   # shared behaviour tests, run against both stores; secrecy
    ├── KafkadeProtectionTests/
    └── VerifyFirst/                            # the research's "verify first" checks (R2, R4, R5, R8)
docs/vault-format.md                            # device-only item names (P2), first task
.github/workflows/ci.yml                        # Swift job; CI Pass needs it
docs/conventions.md, docs/design.md, README.md  # say the Swift modules exist
CHANGELOG.md                                    # Unreleased: Added
```

**Structure Decision**: One Swift package at the repository root, as Swift Package Manager requires, with its code under
`swift/` as the conventions planned. The Rust workspace is untouched.

## Order of work

1. The format: add the device-only item names, worded as in [contracts/item-names.md](contracts/item-names.md). Stop
   for the maintainer to read it.
2. `Package.swift` and empty modules; the Swift CI job, so every later step is checked.
3. Verify first (R2, R4, R5, R8). If a behaviour differs from the research, stop and propose a revision.
4. `KafkadeKeychain` and `KafkadeTestSupport`, behaviour tests first, run against both.
5. `KafkadeProtection`: file protection and backup exclusion, then the cover.
6. Secrecy test and the sample (SC-005, SC-007); documents and the changelog. The release is the maintainer's: as the
   modules add to the package without breaking anything, the [conventions](../../docs/conventions.md#releases) make it
   `v0.2.1`.

## Planning decisions

The spec's D1 to D3 are settled. These are smaller choices made while planning, each with a recommendation.

### P1: Where the Keychain test double lives

- **A (recommended)**: in `KafkadeTestSupport`, a separate module and product that apps add only to their test targets,
  as the [design](../../docs/design.md#swift-packages) planned. A fake that forgets keys at every launch can't end up in
  a release build by mistake. The spec's FR-011 then reads "the package MUST offer a test double", and its out-of-scope
  line becomes "the rest of `KafkadeTestSupport`": a revision recorded here.
- **B**: inside `KafkadeKeychain`. One module fewer, as the spec now words it, but apps ship the fake in every build.
- **Status**: Decided by the maintainer on 2026-12-27: **A. In `KafkadeTestSupport`, linked only into tests**

### P2: The device-only item names

- **A (recommended)**: add `database.<library_id>`, `vault.<library_id>` and `header-seen.<library_id>` to the vault
  format, as [contracts/item-names.md](contracts/item-names.md) proposes. Every app, and deletion in Phase 2, then finds
  a library's items the same way.
- **B**: leave names to each app; the module takes any name. Less in the format, but every app picks its own, and
  deletion has to be told each app's names.
- **Status**: Decided by the maintainer on 2026-12-27: **A. Add the device-only item names to the vault format**

## Complexity Tracking

No rule is broken, so nothing needs justifying.

## Architecture decisions

- None in this repository. The format addition is P2; the module split follows the design.

## Data, security, and recovery design

- **Migrations and compatibility**: new Keychain items, named as P2 decides. No app has real data, so nothing migrates
  from an app's own items.
- **Failure and interruption handling**:
  - A save that isn't allowed to replace never overwrites.
  - A failed replace leaves the old item, as the Keychain's update is one step.
  - "Not available now" is never reported as "missing".
  - A protection request that fails part way returns `failed`. Running it again applies the rest; it never removes
    protection.
- **Security boundaries**:
  - Keys cross only as `Data`, and only in a read result. Every text form hides them.
  - Face ID is enforced by the item's access control.
  - Device-only items are never synchronizable, and every query says so explicitly.
  - The test double lives in a module that apps link only into tests (P1).
- **Unchanged guarantees**: the Rust crates, their tests, vectors and releases; `security/affected.json`'s format.

## Verification

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `Package.swift`: no dependencies, platforms iOS 17 and macOS 14, Swift 6 mode; review: no Rust, C or bindings under `swift/` | Pending | |
| FR-002 | Review: no result is turned into an action; the modules only return results | Pending | |
| FR-003 | The secrecy test | Pending | |
| FR-004 | Search `swift/` for the apps' names; review: service, group and names come from the caller | Pending | |
| FR-005 | Behaviour tests: save, read, replace, delete for each named item, against both stores | Pending | |
| FR-006 | Behaviour tests read each item's attributes back: "this device only" class, not synchronizable | Pending | |
| FR-007 | Behaviour tests for each read result (R2, R4), against the real Keychain where it can be caused | Pending | |
| FR-008 | Behaviour test: a second save without replacing is `alreadyExists`, bytes unchanged | Pending | |
| FR-009 | Behaviour tests for Face ID items; review: no `LAContext.evaluatePolicy` gate | Pending | |
| FR-010 | Review: no `kSecAttrSynchronizable: true` anywhere | Pending | |
| FR-011 | The behaviour tests run against `KeychainDouble` | Pending | |
| FR-012 | Protection tests, in the iOS Simulator | Pending | |
| FR-013 | Protection tests: exclusion read back | Pending | |
| FR-014 | Protection test on macOS: `notSupported` | Pending | |
| FR-015 | Unit test of `shouldCover`; the modifier in the sample | Pending | |
| FR-016 | Review: no wipe | Pending | |
| FR-017 | The same test functions run against both stores | Pending | |
| FR-018 | The Swift job in `ci.yml`, and in **CI Pass**'s `needs` | Pending | |
| FR-019 | At the release | Pending | |
| SC-001 | The results table in the Verification evidence, naming where each result was produced | Pending | |
| SC-002 | `swift test` and `xcodebuild test` both pass | Pending | |
| SC-003 | Attribute read-back tests | Pending | |
| SC-004 | Protection tests, including a file made after the request | Pending | |
| SC-005 | The secrecy test | Pending | |
| SC-006 | The pull request's CI run, with the Swift job under **CI Pass** | Pending | |
| SC-007 | The sample test | Pending | |

## Revisions

### Revision 1: the test double's module (2026-12-27, from P1)

P1 (A) puts the Keychain test double in `KafkadeTestSupport`. The spec is updated to match: FR-011 says the package,
not the module, offers the test double, and the out-of-scope line names the rest of `KafkadeTestSupport`. No other
requirement changes.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | P1 and P2 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-27 | Plan | Accepted by the maintainer, with P1, P2 and Revision 1 as recorded above. Implementation isn't authorized by this |
