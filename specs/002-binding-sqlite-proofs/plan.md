# Implementation Plan: Shared Swift types and one SQLite library across the apps

**Branch**: `002-binding-sqlite-proofs` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/002-binding-sqlite-proofs/spec.md`

**Status**: Accepted. Nothing here is built.

## Summary

Two proofs, both on temporary branches that are never merged.

1. **Bindings:** a throwaway KafkadeKit package with five small types crosses from Swift to Rust and back in rook, through
   UniFFI, and in toku, through its C interface. Each app gets an adapter and tests that run on an iPhone simulator and a
   Mac through its normal CI.
2. **`rusqlite`:** research has mostly answered it. Four apps are already on 0.44, brega moves with a two-line change,
   and fond and toku were held at 0.43 by `refinery` until they adopt kafkade-core's runner (spec 003): toku has, on
   0.44; fond follows. Only brega needs a proof branch.

## Technical Context

**Language/Version**: Swift 6 language mode for the prototype package. Rust 1.100.1 and each app's own Swift mode
(Swift 6 in rook, Swift 5 in toku).

**Primary Dependencies**: None new. rook's UniFFI 0.33; toku's C interface and header generator.

**Storage**: None

**Testing**: Swift tests in the prototype package, RookKit and TokuKit; Rust unit tests in `rook-ffi` and `toku-ffi`;
each app's CI

**Target Platform**: iOS 17 and macOS 14 or later

**Project Type**: Proof of concept across three repositories

**Performance Goals**: None set. The 1 MiB round-trip time is recorded, not judged.

**Constraints**: No Rust, bindings or C code in this repository's packages. Nothing merges. Made-up data only.

**Scale/Scope**: Five types, two apps for the bindings proof; seven apps for `rusqlite`

Nothing is left to clarify. The evidence is in [research.md](research.md).

## Constitution Check

*Checked before research and again after design. The gate passes.*

| Principle | Result |
| --- | --- |
| Share mechanisms, keep policy in the app; no app names in shared code | Pass. The prototype names no app. The adapters live in the apps |
| Code earns its place | Pass. The prototype is discarded (D5) |
| Rust decides, Swift carries; no Rust, UniFFI or C bindings here | Pass. The bindings and adapters live in rook and toku |
| No invented cryptography; no secrets in logs | Pass. No cryptography; FR-006 is tested |
| Saved or synced formats need approval first | Pass. No format changes |
| Nothing public about an unfixed weakness | Pass. The results name apps only for versions and build outcomes |
| Spec Kit for the interface apps use | Pass. This spec. rook's own rule for UniFFI changes doesn't apply, since nothing merges |
| Agents don't commit, branch or open pull requests | Pass. Every such step is the maintainer's |

## Project Structure

### Documentation (this feature)

```text
specs/002-binding-sqlite-proofs/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/prototype-types.md
└── checklists/requirements.md
```

### Source Code (only on proof branches)

```text
kafkade-core, branch proof/kafkadekit-types
├── Package.swift                         KafkadeKit, one module: KafkadeProof
└── swift/{Sources/KafkadeProof, Tests/KafkadeProofTests}/

rook, branch proof/kafkadekit-types
├── crates/rook-ffi/src/kafkade_proof.rs  records, typed error, four operations
├── apple/RookKit/Sources/RookKit/KafkadeProofAdapter.swift
├── apple/RookKit/Tests/RookKitTests/KafkadeProofAdapterTests.swift
└── apple/project.yml, RookKit/Package.swift   the prototype from kafkade-core's branch

toku, branch proof/kafkadekit-types
├── crates/toku-ffi/src/kafkade_proof.rs  C functions, status, failure details
├── crates/toku-ffi/toku.h                regenerated
├── toku-apple/TokuKit/Sources/TokuKit/FFI/KafkadeProofAdapter.swift
├── toku-apple/TokuKit/Tests/…/KafkadeProofAdapterTests.swift
└── toku-apple/project.yml, TokuKit/Package.swift

brega, branch proof/rusqlite-0.44
└── Cargo.toml, crates/brega-storage/Cargo.toml, Cargo.lock
```

**Structure Decision**: The shared types live in this repository and the adapters in the apps, as the
[design](../../docs/design.md#swift-packages) plans for KafkadeKit.

## Decisions for the maintainer

The plan is written for the recommendations.

### P1: Compile the prototype in Swift 6 language mode

- **A: Swift 6.** The strictest rules, and toku shows that a Swift 5 app can still use the package.
- **B: Swift 5.** Easier, but it could hide problems rook and kora would meet later.
- **Recommendation**: **A**.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Swift 6**

### P2: The apps use the prototype from a branch of this repository

The [conventions](../../docs/conventions.md#using-a-release-in-an-app) say apps use tags, never branches.

- **A: a branch, only on the apps' proof branches.** Nothing is published, and nothing merges.
- **B: a tag such as `v0.0.3`.** Follows the convention, but tags here are permanent, and it would need an entry in the
  list of affected versions.
- **Recommendation**: **A**. Like a local path, it's for trying things out.
- **Status**: Decided by the maintainer on 2026-12-26: **A. A branch, only on the apps' proof branches**

### P3: Apps already on 0.44 pass without a proof branch

- **A: count their latest green CI on main.** kento, kora, ldgr and rook already run every check on 0.44.
- **B: a proof branch in each anyway.** More work, for the same answer.
- **Recommendation**: **A**.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Count their latest green CI on main**

## Complexity Tracking

None. Nothing here violates the constitution.

## Architecture decisions

None. The lasting choices are D1 to D5 in the [spec](spec.md#decisions) and P1 to P3 above. What the proofs find feeds
Phase 1's specs for KafkadeKit and the shared store.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Unchanged. brega's storage tests show that libraries written with the old version
  still open.
- **Failure and interruption handling**: Failures cross as typed values. Panics become errors. A stopped proof is run
  again.
- **Security boundaries**: Made-up bytes stand in for secrets, and a marker test checks they never reach a description,
  log or failure message.
- **Unchanged guarantees**: Every app's main branch, every app's saved formats, and this repository's main branch.

## Order and gates

1. The maintainer creates `proof/kafkadekit-types` here. I write the prototype package; the maintainer pushes it.
2. The maintainer creates the same branch in rook and toku. I write the Rust types, adapters and tests; the maintainer
   pushes and opens draft pull requests.
3. The maintainer creates `proof/rusqlite-0.44` in brega. I make the two-line change; the maintainer pushes and opens a
   draft pull request.
4. Steps 2 and 3 can run in parallel. I record the results here.
5. The maintainer closes the drafts and deletes the branches.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001, FR-002 | Review the prototype; `swift test` in the package; builds for iOS 17 and macOS 14 | Pending | |
| FR-003 | Both adapters build in their apps | Pending | |
| FR-004, SC-001 | Test cases 1 and 3 in the contract, both apps, both platforms | Pending | |
| FR-005, SC-002 | Test cases 2 and 5 in the contract | Pending | |
| FR-006 | Test case 4 in the contract, Swift and Rust | Pending | |
| FR-007 | Each app's required check on its draft pull request | Pending | |
| FR-008 | Adapter sizes, copy counts and 1 MiB times recorded here | Pending | |
| FR-009, FR-011, FR-012, SC-003 | The result table, one row per app | Pending | |
| FR-010 | brega's draft passes its required check; the four apps' main CI | Pending | |
| FR-013, SC-005 | Every draft closed unmerged, every branch deleted, every main unchanged | Pending | |
| FR-014, FR-015 | Review: made-up data, no app weakness named | Pending | |
| SC-004 | The maintainer decides KafkadeKit's shape and the store's `rusqlite` version from the results | Pending | |

## Revisions

- **Approved by the maintainer on 2026-12-26**: D3's update. With the runner built and adopted by
  toku, fond and toku count on their own main branches' CI once each is on 0.44, like kento, kora, ldgr and rook, and
  need no proof branch. Changed in spec D3, the research, this summary and the quickstart.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Plan | Accepted by the maintainer, with P1 to P3 as recorded above. Tasks and implementation aren't authorized by this |
