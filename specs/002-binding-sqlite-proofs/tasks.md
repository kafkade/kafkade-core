# Tasks: Shared Swift types and one SQLite library across the apps

**Input**: Design documents from `/specs/002-binding-sqlite-proofs/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/prototype-types.md](contracts/prototype-types.md), [quickstart.md](quickstart.md)

**Status**: Accepted. Implementation is authorized.

**Tests**: Included, because the plan's verification depends on them and the contract lists five test cases. In each
story they come first and must fail before the code is written.

**Organization**: By user story. User Story 3 needs no new work beyond recording, because D4 is already decided.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files or repositories.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every branch, commit, push and pull request is
  one of these.

## Path Conventions

- Paths such as `Package.swift` are in this repository, on the branch `proof/kafkadekit-types`.
- Paths starting with `rook/`, `toku/` or `brega/` are in those checkouts, beside this one, each on its proof branch.
- **Nothing merges** into any main branch (D1), and the prototype is discarded afterwards (D5).
- **Test data is made up.** Use the identifiers and the marker in the contract's test cases.

---

## Phase 1: Setup

**Purpose**: The proof branches, which only the maintainer makes.

- [x] T001 **Maintainer**: commit what is uncommitted on this repository's `main`, then create `proof/kafkadekit-types` here from an up-to-date `main` (verified: the docs merged and `proof/kafkadekit-types` exists here, from `01885c9`)
- [x] T002 [P] **Maintainer**: create `proof/kafkadekit-types` in `rook/` and in `toku/` from an up-to-date `main`. Check first that neither has uncommitted work (verified: both branches exist, clean, from rook `dc62c3c` and toku `30f7f57`)
- [x] T003 [P] **Maintainer**: create `proof/rusqlite-0.44` in `brega/` from an up-to-date `main` (verified: `proof/rusqlite-0.44` exists in brega, clean, from `06f149d`)

---

## Phase 2: Foundational

**Purpose**: The KafkadeKit prototype. Both adapters need it.

### Tests

- [x] T004 Write `swift/Tests/KafkadeProofTests/KafkadeProofTests.swift`: the limits each type enforces, following `data-model.md` for `Identifier.Holds`, `Change token.Holds`, `Record.Holds` and `Failure.Holds`; equality; and that `description` and `debugDescription` of every type show sizes and never the bytes, using the marker `KAFKADE-PROOF-SECRET-MARKER` (contract test cases 3 and 4) (verified: 6 tests, which failed to compile before T006 and pass after it)

### Implementation

- [x] T005 Create `Package.swift` for the package `KafkadeKit` with one library and module, `KafkadeProof`, for iOS 17 and macOS 14, in Swift 6 language mode (P1), with no dependencies and no Rust, generated bindings or C code (FR-002) (verified: tools version 6.0, Swift 6 language mode, no dependencies)
- [x] T006 Write the types in the contract in `swift/Sources/KafkadeProof/KafkadeProof.swift`: `KafkadeID`, `ChangeToken`, `SealedRecord`, `RefusalReason`, `KafkadeFailure` and `SaveResult`, each `Sendable` and comparable for equality, following `data-model.md` for `Identifier.Holds`, `Change token.Holds`, `Record.Holds` and `Failure.Holds`. No app names (verified: `swift test` passes with no warnings; the file names no app)
- [x] T007 Run `swift test`, and build for iOS 17 and macOS 14 with `xcodebuild -scheme KafkadeKit -destination 'generic/platform=iOS'` and `-destination 'platform=macOS'` (verified: `swift test` passed; `xcodebuild` for `generic/platform=iOS` and `generic/platform=macOS` both printed BUILD SUCCEEDED, on Xcode 27.3 and Swift 6.4.4)
- [x] T008 **Maintainer**: commit and push `proof/kafkadekit-types` here, so rook and toku can use it from the branch (P2) (verified: pushed as `bd9551c` on `proof/kafkadekit-types`)

**Checkpoint**: The prototype builds on both platforms and its own tests pass.

---

## Phase 3: User Story 1 - Shared Swift types cross both kinds of binding (Priority: P1) 🎯 MVP

**Goal**: Every prototype type makes the round trip unchanged through UniFFI in rook and through toku's C interface.

**Independent Test**: Each app's adapter tests pass on an iPhone simulator and a Mac, through its usual build and CI,
on a draft pull request.

### rook: UniFFI

- [x] T009 [P] [US1] Write `rook/apple/RookKit/Tests/RookKitTests/KafkadeProofAdapterTests.swift` with contract test cases 1 to 5: every round trip with the listed payloads, tokens and identifiers; every failure in both directions; limits refused before crossing; the marker absent from every description and failure; and a Rust panic arriving as a thrown error (verified: 7 tests, covering contract cases 1 to 5 and the 1 MiB timing)
- [x] T010 [P] [US1] Write `rook/crates/rook-ffi/src/kafkade_proof.rs`: records and one typed error matching `data-model.md` for `Record.Holds` and `Failure.Holds`, and the contract's four operations (echo a record, echo a failure, save, size). Add Rust unit tests for the operations and for the marker never appearing in an error's text. Declare the module in `rook/crates/rook-ffi/src/lib.rs` (verified: 6 Rust unit tests, Clippy and formatting pass; all 9 of `rook-ffi`'s tests pass)
- [x] T011 [US1] Regenerate rook's bindings as rook's own scripts do, into `rook/apple/RookKit/Sources/RookKit/Generated/` (verified: generated with the same `uniffi-bindgen` command as `scripts/build-apple.sh`, for the Mac and the iPhone simulator; the generated files aren't committed in rook)
- [x] T012 [US1] Write `rook/apple/RookKit/Sources/RookKit/KafkadeProofAdapter.swift`, converting both ways between KafkadeKit's types and the generated ones. It is the only file that knows both (verified: 106 lines of Swift; the Rust side is 141 lines before its tests)
- [x] T013 [US1] Add KafkadeKit from this repository's `proof/kafkadekit-types` branch in `rook/apple/RookKit/Package.swift` and `rook/apple/project.yml` (P2). Allow it in any of rook's checks that refuse it, on this branch only (verified: RookKit's `Package.swift` takes `KafkadeProof` from the branch; no rook check refuses it, and `project.yml` needs no change because the app gets it through RookKit)
- [x] T014 [US1] Run rook's Rust tests and its usual Apple tests on an iPhone simulator and a Mac. Record the adapter's size in lines, the copies of the bytes at the boundary read from the generated code, and the 1 MiB round-trip time (R6, FR-008) (verified: Mac, `swift test` as rook's CI runs it: the 7 proof tests and RookKit's other 8 pass. iPhone simulator, `xcodebuild test -scheme RookKit` on rook's own simulator: 7 pass. rook's CI runs RookKit's tests on the Mac only. 1 MiB round trip 5.4 ms on the Mac and 5.8 ms on the simulator; one way 2.2 and 2.3 ms. Bytes are copied 3 times each way: into a Swift array, into a Rust buffer, and into a Rust `Vec` one byte at a time, and the same back)
- [x] T015 [US1] **Maintainer**: commit, push and run `gh pr create --draft` in rook with a title starting `chore:`. Don't use `pr-submit`. rook's required check must pass (verified: rook#147 opened as a draft; every required check passed, CI run 52053286554)

### toku: C interface

- [x] T016 [P] [US1] Write `toku/toku-apple/TokuKit/Tests/TokuKitTests/KafkadeProofAdapterTests.swift` with the same contract test cases 1 to 5 (verified: the same 7 tests, through toku's C interface)
- [x] T017 [P] [US1] Write `toku/crates/toku-ffi/src/kafkade_proof.rs` following toku's rules in R3: a status per call, a new status for a typed failure and a function reporting its kind and details, caller-owned inputs copied by Rust, outputs written into caller buffers with the needed size reported when too small, and panics caught. Match `data-model.md` for `Record.Holds` and `Failure.Holds`. Add Rust unit tests, including the marker. Declare the module in `toku/crates/toku-ffi/src/lib.rs` (verified: 7 Rust unit tests, Clippy and formatting pass; all 85 of `toku-ffi`'s tests pass. Adds `TOKU_STATUS_ERROR_PROOF_FAILURE` (15) to toku's statuses on this branch only)
- [x] T018 [US1] Regenerate `toku/crates/toku-ffi/toku.h` as toku's build does (verified: `toku.h` regenerated by toku's build, with the new status, `TokuProofKind`, both record structs and six functions)
- [x] T019 [US1] Write `toku/toku-apple/TokuKit/Sources/TokuKit/FFI/KafkadeProofAdapter.swift`, converting both ways and following the buffer rules (verified: 170 lines of Swift; the Rust side is 370 lines before its tests. Sizes cross as `UInt`, because cbindgen maps `usize` to `uintptr_t`)
- [x] T020 [US1] Add KafkadeKit from this repository's `proof/kafkadekit-types` branch in `toku/toku-apple/TokuKit/Package.swift` and `toku/toku-apple/project.yml` (P2). toku compiles in Swift 5 mode, which tests the other direction (R4) (verified: TokuKit's `Package.swift` takes `KafkadeProof` from the branch; `project.yml` needs no change, because the app gets it through TokuKit. toku compiles it in Swift 5 mode without warnings)
- [x] T021 [US1] Run toku's Rust tests and its usual Apple tests on an iPhone simulator and a Mac. Record the adapter's size, the copies at the boundary, and the 1 MiB time (R6, FR-008) (verified: `build-xcframework.sh`, then `xcodebuild test -scheme Toku -only-testing:TokuKitTests/KafkadeProofAdapterTests` as toku's CI runs it: 7 pass on the Mac and 7 on toku's own simulator. 1 MiB round trip 0.11 ms on the Mac and 0.29 ms on the simulator. Bytes are copied once each way: Rust copies the input, and writes its output straight into Swift's buffer)
- [x] T022 [US1] **Maintainer**: commit, push and run `gh pr create --draft` in toku. Don't use `pr-submit`. toku's required check must pass (verified: toku#354 opened as a draft; every required check passed, CI run 52053317432)

**Checkpoint**: SC-001 and SC-002 hold in both apps.

---

## Phase 4: User Story 2 - One `rusqlite` version for every app (Priority: P1)

**Goal**: Each of the seven active apps has a recorded result on `rusqlite` 0.44 (D3).

**Independent Test**: The result table in the plan has one row per app: passed, with its CI run, or blocked, with the
blocker.

- [x] T023 [P] [US2] In `brega/Cargo.toml` change `rusqlite` to 0.44, and in `brega/crates/brega-storage/Cargo.toml` change `libsqlite3-sys` to 0.41, keeping every feature (FR-011). Refresh `brega/Cargo.lock` and run `cargo test -p brega-storage` and `cargo check -p brega-uniffi` (verified: `rusqlite` 0.44.0 and `libsqlite3-sys` 0.41.0 in `Cargo.lock`; `cargo test -p brega-storage --locked` passed 94, 2, 23, 20, 9 and 0 tests in six groups; `cargo check -p brega-uniffi --locked` passed. A second `sqlcipher-src` appears only under `sqlite-wasm-rs`, for WebAssembly, which brega doesn't build)
- [x] T024 [US2] **Maintainer**: commit, push and run `gh pr create --draft` in brega. brega's required check must pass (verified: brega#304 opened as a draft; every required check passed, CI run 52048439531)
- [x] T025 [P] [US2] Record the latest green CI run on `main` for kento, kora, ldgr and rook, and confirm each `Cargo.lock` has `rusqlite` 0.44 (P3) (verified: each `main` has `rusqlite` 0.44.0 and no `refinery`. Green CI on the current commit: kento run 51848971468, kora 51849052434, ldgr 51844977160, rook 51977954214. Later scheduled runs of the same commits in kento and ldgr failed only because their Mac job was cancelled)
- [x] T026 [P] [US2] Record toku's latest green CI run on `main` since toku#351, with `rusqlite` 0.44 and no `refinery` in `toku/Cargo.lock` (D3's update). fond's row waits for its spec 003 adoption; leave it until the maintainer says fond is ready (verified: toku `main` `30f7f57`, after toku#351, has `rusqlite` 0.44.0 and no `refinery`; CI run 52036600002 passed. fond `main` `eaba8f6`, after fond#272, has `rusqlite` 0.44.0 and no `refinery`; `Validate` run 52048502264 passed)
- [x] T027 [US2] Write the result table in `specs/002-binding-sqlite-proofs/plan.md`, one row per app, with the fields in `data-model.md` for `Proof result.App`, `Proof result.Version tried`, `Proof result.Outcome`, `Proof result.Evidence` and `Proof result.Blocker` (verified: the Results section of `plan.md` has one row per app, all seven passing on 0.44)

**Checkpoint**: SC-003 holds.

---

## Phase 5: User Story 3 - Count what the rehearsal already showed (Priority: P2)

**Goal**: The roadmap item "Rust and Swift release together from one tag" is closed on the rehearsal's evidence.

**Independent Test**: The plan's Verification table cites the evidence, and the roadmap says the item is done.

- [x] T028 [US3] Add a row for D4 to the Verification table in `specs/002-binding-sqlite-proofs/plan.md`, citing spec 001's T064 and `v0.0.1` and `v0.0.2`. Confirm `docs/roadmap.md` already says the item is done, and change nothing else (verified: a D4 row in the Verification table; the roadmap already said the item is done)

---

## Phase 6: Afterwards

- [x] T029 **Maintainer**: close the drafts in rook, toku and brega unmerged, and delete every `proof/kafkadekit-types` and `proof/rusqlite-0.44` branch, here and in the apps (verified: rook#147, toku#354 and brega#304 closed unmerged; no `proof/*` branch on GitHub in any of the four repositories, and none locally in rook, toku or brega)
- [x] T030 Confirm that no app's `main` and not this repository's `main` contains `KafkadeProof`, `kafkade_proof` or the proof's `rusqlite` change in brega (FR-013, SC-005) (verified on 2026-12-26: no file on `main` in kafkade-core, rook, toku or brega mentions `KafkadeProof`, `kafkade_proof` or the proof branch, outside specs; brega's `main` is still on `rusqlite` 0.43 and `libsqlite3-sys` 0.40)

---

## Phase 7: Verification and documentation

- [x] TV01 Fill the Verification table in `specs/002-binding-sqlite-proofs/plan.md` with each command, result and evidence, including the adapter sizes, copy counts and 1 MiB times. Name no app's weakness (FR-015) (verified: every row filled except FR-013 and SC-005, which wait for T029 and T030, and SC-004, which is the maintainer's decision)
- [x] TV02 Update Phase 0 in `docs/roadmap.md` only as far as the evidence supports, and ask the maintainer to decide KafkadeKit's shape and the store's `rusqlite` version from the results (SC-004) (verified: the maintainer kept KafkadeKit's shape as written and chose `rusqlite` 0.44; Phase 0 in `docs/roadmap.md` says all three unknowns are proven)
- [x] TV03 Add nothing to `CHANGELOG.md`: nothing from the proofs is released (verified: nothing from the proofs is released, so `CHANGELOG.md` is unchanged)

---

## Dependencies & Execution Order

```text
Setup ─▶ Foundational (prototype) ─▶ US1 rook ┐
                                   └▶ US1 toku ┼─▶ Afterwards ─▶ Verification
Setup ─▶ US2 (brega, records) ────────────────┘
US3 at any time
```

- **The prototype** needs T001 and must be pushed (T008) before rook or toku can use it.
- **rook and toku** are independent of each other and run in parallel.
- **US2** needs only T003; it doesn't need the prototype. fond's row is filled in when the maintainer says fond is
  ready, so SC-003 and US2's checkpoint wait for it; nothing else does.
- **Afterwards** waits for both drafts in US1 and brega's in US2 to report.

### Parallel Opportunities

- T002 and T003, in different repositories.
- In US1: rook (T009 to T015) beside toku (T016 to T022). Within each, the tests and the Rust file can be written
  together.
- US2 beside US1 entirely. T023, T025 and T026 together.

### Parallel Example: User Story 1

```text
Together: T009 rook tests, T010 rook Rust, T016 toku tests, T017 toku Rust
Then: T011 and T018 (regenerate), then T012 and T019 (adapters), then T013 and T020 (packages)
Then: T014 and T021 (run and measure)
```

## Implementation Strategy

1. **MVP**: Phases 1 to 3. KafkadeKit's planned shape is tested through both kinds of binding.
2. **Then**: Phase 4, which can run at the same time and is mostly recording.
3. **Close**: Phases 5 to 7, then the maintainer decides KafkadeKit's shape and the store's `rusqlite` version.

Stop at each checkpoint for the maintainer's review.

## Completion rules

- Tick a task only after its check passes, and note the evidence on its line.
- If the work contradicts the plan, stop and propose a revision for the plan's "Revisions" section.
- Work only on tasks in this list. If something else is needed, stop and say so.
- Agents leave every change uncommitted, in this repository and in the apps.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Tasks | Accepted by the maintainer |
| 2026-12-26 | Implementation | Authorized by the maintainer: "accept spec 002 tasks and start implementation" |
