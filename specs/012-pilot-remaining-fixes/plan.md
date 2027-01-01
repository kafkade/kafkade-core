# Implementation Plan: Fix the pilots' remaining shared findings before v0.4.0

**Branch**: `012-pilot-remaining-fixes` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/012-pilot-remaining-fixes/spec.md`

**Status**: Accepted on 2026-12-30, with the format wording in [contracts/format.md](contracts/format.md).
Implemented on 2026-12-30 (#60), and released as `v0.4.0` on 2026-12-31 (#62)

## Summary

The 25 remaining items on #25 that can be fixed now, as the spec's decisions chose, released with spec 011 as
`v0.4.0`:

- **Keys** (O1 to O4): `KeyHeader::verify` over the existing private `mac` check; `password_settings`; constant-time
  `RecoveryCode` equality; `NewPassword::as_str` ([research R1 to R4](research.md)).
- **Library files** (M7, O6): `present` without a key, shared with `inspect`; `LibraryPaths::kind` and `folder`; the
  format lists the store's names (D1, D2, R5).
- **Behaviour every app relies on** (M8, M9, M10, O8): `rusqlite` without default features; a per-scene cover window
  on iOS; `FolderInspection` with `.unreadable`; `FaceID.notRequired` (R6, R7, R8, R12).
- **Test support** (O9, O10, O12): `Interruption::secrets_from`, `kafkade_testkit::child`, and constructors behind
  `kafkade-store`'s `test-support` feature (R9, R10, R11).
- **Documentation**: thirteen items, each in the place research R13 names.

## Technical Context

**Language/Version**: Rust, edition 2024, oldest supported 1.91; Swift 6 with Xcode 26.6.

**Primary Dependencies**: unchanged. `kafkade-crypt` already has `subtle`; `kafkade-store` drops `rusqlite`'s default
features; `kafkade-testkit` gains no dependency. Swift: `SwiftUI`, and `UIKit` on iOS for the cover window.

**Storage**: no saved byte changes. The format gains "Names beside a library" and rows L37 and L38
([contracts/format.md](contracts/format.md)).

**Testing**: `cargo test` plain and with `sqlcipher-tests`, and `kafkade-store` with `test-support`; Linux, macOS and
Windows in CI. `swift test`, the package in the Simulator, and the hosted tests.

**Target Platform**: macOS, iOS, Linux, Windows.

**Project Type**: Rust libraries and a Swift package, existing members of this repository.

**Performance Goals**: none measurable; every new call reads names or memory only.

**Constraints**: no new dependency and no new `unsafe`; `kafkade-crypt` keeps no file, network or platform access; no
key, code, password, salt or path in any text; rows L1 to L36 unchanged.

**Scale/Scope**: about 400 lines of Rust and 600 of tests; about 200 lines of Swift and 250 of tests; the format's
local library section; the conventions, the testkit README and doc comments.

Every unknown is answered in [research.md](research.md).

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | Each new call is a mechanism: checking a header, reading settings, sorting names, covering a scene. What an app accepts or removes stays in the app | Pass |
| Code earns its place: two apps and protects data | M6 to M11 each came from two or three pilots. O1, O2, O4 and O6 serve the two Protected apps, ldgr and pildora (`docs/design.md`), as the maintainer confirmed on 2026-12-30; O3 also serves every Standard app, which shows recovery codes on a second device. O9, O10 and O12 strengthen the shared checks every app runs, which protect data. O8 renames a case and adds no code; documentation items add none | Pass |
| Rust decides, Swift carries | Decisions stay in Rust; Swift gains a renamed case, a report that says unreadable, and a cover window | Pass |
| `kafkade-crypt` has no file, network or platform access | Its additions read memory only | Pass |
| Don't invent cryptography | `verify` is the existing `mac` check; equality uses `subtle` | Pass |
| Never fall back to plaintext, or create, reset or replace a library | Nothing new creates or removes a library; the folder sort reports, it doesn't remove | Pass |
| No telemetry; no secrets in logs or errors | `PasswordSettings` holds no secret; `RecoveryCode` and `NewPassword` keep redacted `Debug`; the secrecy tests cover the new values | Pass |
| Saved formats need a spec and approval first | No byte changes; the format's new wording goes in first ([contracts/format.md](contracts/format.md)) | Pass |
| Test vectors, including ones that must be refused | L37 and L38 are tests; `verify` is tested against changed headers | Pass |
| No unfixed weakness written publicly | Only the pilots' published reports | Pass |
| Test data is made up | Made-up keys, headers, codes, passwords and folders | Pass |
| Checks | Existing jobs; the Rust job adds `kafkade-store` with `test-support`. **CI Pass** unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/012-pilot-remaining-fixes/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── rust.md              # kafkade-crypt, kafkade-store, kafkade-testkit
│   ├── swift.md             # KafkadeKeychain, KafkadeProtection
│   └── format.md            # the format additions, as proposed
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
docs/vault-format.md                         # "Names beside a library", rows L37 and L38 (first task)
docs/conventions.md                          # M6, O14, O15, O16, O18; moving from 0.3.x
CHANGELOG.md
.github/workflows/ci.yml                     # kafkade-store with test-support
crates/kafkade-crypt/src/
├── key_header.rs                            # verify, password_settings, PasswordSettings
├── recovery_code.rs                         # PartialEq, Eq
├── password.rs                              # NewPassword::as_str
└── lib.rs                                   # exports
crates/kafkade-store/
├── Cargo.toml                               # rusqlite without defaults; test-support feature
├── src/files.rs                             # LibraryPaths::kind, NameKind, folder, FolderContents
├── src/inspect.rs                           # present, shared with inspect; test-support constructors
├── src/lib.rs                               # exports; crate docs O17, O20
└── tests/                                   # L37, L38, test-support; child helpers move to kafkade-testkit
crates/kafkade-testkit/
├── src/interrupt.rs                         # secrets_from
├── src/child.rs                             # new
└── README.md                                # M11, O11, O13
swift/Sources/KafkadeKeychain/               # FaceID.notRequired; O7 and O19 docs
swift/Sources/KafkadeProtection/             # FolderInspection; coverScenesWhenInactive; M10 docs
swift/Tests/, swift/TestHost/Tests/          # the Swift tests
```

**Structure Decision**: the existing crates and Swift package; one new Rust module, `kafkade-testkit`'s `child.rs`.
No new crate, product or CI job.

## Complexity Tracking

No violations.

## Architecture decisions

- None. The spec's D1 to D7 record the trade-offs.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: no saved byte changes. Breaking for apps: `FaceID.none` is `notRequired`;
  `FileProtector.inspect` returns `FolderInspection`; an app relying on `rusqlite`'s defaults through `kafkade-store`
  turns them on itself. All go into "Moving from 0.3.x to 0.4.0".
- **Failure and interruption handling**: the new calls change no file. A child helper's process ends when the parent
  is done or fails. `secrets_from` failing to work out a secret fails that run's check, never passes it.
- **Security boundaries**: `verify` refuses with one error; `PasswordSettings` holds the salt, which isn't secret;
  recovery codes compare in constant time; `as_str` lends the normalized password, never copies it; the cover window
  shows only the app's cover view.
- **Unchanged guarantees**: rows L1 to L36; inspecting changes no file; no new `unsafe`; `kafkade-crypt`'s boundary.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test --locked -p kafkade-crypt`: `verify` with the right key, another key, another app, each changed byte, a recovery-only header | Pass | `tests/lifecycle.rs` a_header_is_checked_with_the_vault_key_that_made_it: complete and recovery-only accepted; another key, another app and every readable one-bit change refused with `UnlockFailed` |
| FR-002 | The same: `password_settings` against the settings the header was made with; `None` for recovery-only | Pass | a_header_gives_its_hashing_settings_and_salt |
| FR-003 | The same: equal and unequal codes; the implementation uses `ct_eq` | Pass | recovery_codes_compare_by_their_secret; `PartialEq` uses `ct_eq` |
| FR-004 | The same: `as_str` on a password with combining characters equals its NFC form; `Debug` redacted | Pass | a_new_password_lends_its_normalized_text |
| FR-005 | `cargo test --locked -p kafkade-store --test folder` (L37) | Pass | `tests/folder.rs` (L37), both builds |
| FR-006 | [contracts/format.md](contracts/format.md) in `docs/vault-format.md`, approved before code | Pass | `docs/vault-format.md` "Names beside a library", rows L37 and L38 (T001) |
| FR-007 | `--features sqlcipher-tests --test inspect` (L38): `present` equals `inspect`'s `Present` in every state, snapshot unchanged | Pass | `tests/inspect.rs`: `inspected()` compares `present` with every inspection, snapshot unchanged; l38_a_missing_folder_reports_nothing_present_without_the_key |
| FR-008 | `cargo tree` shows no `rusqlite` `cache` through `kafkade-store`; every check passes | Pass | `scripts/check-store-features.sh`, in CI: no `rusqlite` default feature through `kafkade-store`; fails on the old line |
| FR-009 | `swift build` with `FaceID.notRequired`; no `none` case remains | Pass | `swift build`; no `none` case remains |
| FR-010 | `swift test` with a fake file system for each `Unreadable` case; hosted test of a real folder | Pass | anUnreadableFolderIsNeverAnEmptyReport; hosted aRealUnreadableFolderIsReportedSo |
| FR-011 | Hosted test: the cover window above a presented sheet, shown and hidden with the scene phase | Pass | Hosted theCoverWindowCoversAPresentedSheetWhileTheSceneIsntActive and twoCoverWindowsAreIndependent (iPhone 17, iOS 26.5) |
| FR-012 | `cargo test --locked -p kafkade-testkit`: `secrets_from` finds a planted run secret | Pass | secrets_a_run_creates_are_scanned_for_when_named_after_the_run |
| FR-013 | The same: `child` starts, holds, ends, and ends after a panic; the store's tests use it | Pass | `tests/child.rs` (5 tests); the store's tests use `child` |
| FR-014 | `cargo test --locked -p kafkade-store --features test-support`: built values equal real ones; without the feature they don't compile | Pass | `tests/test_support.rs` with the feature; the constructors are behind `#[cfg(feature = "test-support")]` |
| FR-015 | Review: each row of research R13 has its passage | Pass | Each row of research R13 has its passage (T018, T027 to T030) |
| FR-016 | `CHANGELOG.md` Unreleased and "Moving from 0.3.x to 0.4.0" updated | Pass | `CHANGELOG.md` and "Moving from 0.3.x to 0.4.0"; released as `v0.4.0` (#62) on 2026-12-31, with its changelog section |
| SC-001 | FR-001 to FR-015 | Pass | FR-001 to FR-015 |
| SC-002 | FR-008 | Pass | FR-008 |
| SC-003 | `kafkade-crypt` and `kafkade-store` secrecy tests over the new values | Pass | The new values' `Debug` holds no made-up password, code or key (US1 tests); `ListResult`-style redaction unchanged |
| SC-004 | FR-005 and FR-007 on Linux, macOS and Windows | Pass | FR-005 and FR-007 on macOS, both builds; Linux and Windows run in CI |
| SC-005 | FR-011 in the Simulator | Pass | FR-011 in the Simulator |
| SC-006 | Each pilot's report after it adopts `v0.4.0` | Pass, with two recorded exceptions | All three moved to `v0.4.0` and posted their reports on #25 (rook kafkade/rook#177, [report](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289088845); ldgr kafkade/ldgr#479, [report](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289089292); kora kafkade/kora#135, [report](https://github.com/kafkade/kafkade-core/issues/25#issuecomment-8289089578)). They replaced their own folder sorting, cover windows, child-process helpers, key-header checks, recovery-code comparison and secret scans with `folder`, `present`, `coverScenesWhenInactive`, `kafkade_testkit::child`, `KeyHeader::verify`, `RecoveryCode ==` and `secrets_from`, where each applies. Exceptions: ldgr keeps its own normalization to hint at a refused password's length, which has no `NewPassword` (ldgr S8); kora keeps a file-backed Keychain probe for two-process tests, since `KeychainDouble` lives in one process (kora P21) |

## Revisions

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Plan | Accepted by the maintainer, with the vault format wording in [contracts/format.md](contracts/format.md). Implementation isn't authorized by this |
| 2026-12-30 | Analysis | The maintainer confirmed ldgr and pildora count as two apps for O1, O2, O4 and O6 (analysis D1), and the analysis fixes were applied |
| 2026-12-30 | Implementation | Authorized by the maintainer, who ran `/speckit-implement` |
