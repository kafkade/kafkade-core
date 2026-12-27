# Feature Specification: Shared Swift types and one SQLite library across the apps

**Feature Branch**: `002-binding-sqlite-proofs` (a name only; the maintainer creates branches)

**Created**: 2026-12-26

**Status**: Accepted

**Input**: User description: the two remaining Phase 0 proofs from the roadmap. KafkadeKit's types work with both
UniFFI and toku's C interface, and every app can use one `rusqlite` version. The rehearsal already showed that Rust and
Swift release together from one tag.

Nothing here is built. A requirement that rests on a decision names it, such as (D1).

Words used here:

- **Binding**: the layer between an app's Swift code and its Rust code. Six active apps generate it with UniFFI. toku
  uses a C interface, with a header generated from its Rust code.
- **KafkadeKit**: the planned shared Swift package. It is plain Swift: no Rust, generated bindings or C code inside
  ([design](../../docs/design.md#swift-packages)).
- **Adapter**: a small piece of code in an app that converts KafkadeKit's types to the app's own Rust types, and back.
- **`rusqlite`**: the library every app's Rust code uses to reach its encrypted database. One app can contain only one
  version of it, and the shared store will need every app on the same one.
- **Active app**: brega, fond, kento, kora, ldgr, rook or toku. pildora is paused.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Shared Swift types cross both kinds of binding (Priority: P1)

The maintainer sees a few of KafkadeKit's planned types travel from an app's Swift code to its Rust code and back
unchanged: once in toku, through its C interface, and once in a UniFFI app. Each app needs only a small adapter, and
KafkadeKit itself contains no Rust.

**Why this priority**: The design depends on it. If the types can't cross both kinds of binding cleanly, KafkadeKit's
shape has to change before Phase 1 builds on it.

**Independent Test**: Run each app's tests for the adapter on an iPhone simulator and on a Mac. Every case must come
back unchanged, or as the expected failure.

**Acceptance Scenarios**:

1. **Given** a value of each prototype type, **When** the app sends it to Rust and back, **Then** it arrives unchanged,
   in both apps and on both platforms.
2. **Given** empty bytes, 1 MiB of bytes, and identifiers with accented and non-Latin characters, **When** they make the
   round trip, **Then** they are unchanged.
3. **Given** a failure raised in Rust, **When** it reaches Swift, **Then** it arrives as KafkadeKit's failure type with
   the right kind, and nothing crashes.
4. **Given** bytes that stand in for a secret, **When** a failure is described or logged, **Then** the bytes don't
   appear in it.

---

### User Story 2 - One `rusqlite` version for every app (Priority: P1)

For each of the seven active apps, the maintainer learns whether it works on one chosen `rusqlite` version, and if not,
exactly what stops it and what will remove that.

**Why this priority**: The shared store can only use one version, and each app can only contain one. An app that can't
reach the chosen version can't adopt the shared store.

**Independent Test**: Read the recorded result for each app: its own checks on the chosen version, or a named blocker.

**Acceptance Scenarios**:

1. **Given** an app that doesn't depend on anything that limits `rusqlite`, **When** it moves to the chosen version,
   **Then** its own required checks pass, including its storage tests.
2. **Given** an app held back by another library, **When** the proof runs, **Then** the result names that library, the
   highest version it allows, and what removes the limit.
3. **Given** the proof is over, **When** the apps are inspected, **Then** no app's main branch has changed.

---

### User Story 3 - Count what the rehearsal already showed (Priority: P2)

The maintainer decides whether the rehearsal's two releases prove that Rust and Swift release together from one tag,
with the evidence in front of them.

**Why this priority**: It may close a Phase 0 item without new work.

**Independent Test**: Compare the evidence in this spec with the roadmap item.

**Acceptance Scenarios**:

1. **Given** the rehearsal's releases, **When** the maintainer reviews the evidence, **Then** they can accept the item
   as proven or say what is still missing (D4).

### Edge Cases

- **A type that has no direct match in one binding style**, such as an optional value or a list. The adapter handles it
  or the result says the type has to change.
- **Very large bytes.** A copy may be needed at the boundary. The result records how many copies each style makes.
- **Concurrency rules in newer Swift.** rook and kora compile in Swift 6 language mode, which refuses types that can't
  be shared between threads safely. The prototype types must pass there too.
- **Two copies of the SQLite library in one app.** The build must refuse it, not pick one silently.
- **A version move that changes the database files.** Existing storage tests must pass, so that libraries written
  before the move still open.
- **The newest `rusqlite` changes again during the proof.** The chosen version stays fixed until the proof ends.

## Requirements *(mandatory)*

### Functional Requirements

#### Shared Swift types

- **FR-001**: Prototype KafkadeKit types MUST cover at least: bytes, an identifier, a change token, and a result that is
  either a value or a typed failure.
- **FR-002**: The prototype MUST be plain Swift, with no Rust, generated bindings or C code, and support iOS 17 and
  macOS 14 or later.
- **FR-003**: toku and one UniFFI app (D2) MUST each get an adapter, inside the app, that sends every prototype type to
  the app's Rust code and back.
- **FR-004**: Every value MUST return unchanged, including the cases in User Story 1, scenario 2.
- **FR-005**: A failure MUST cross in both directions as a typed failure, without a crash.
- **FR-006**: Neither the prototype nor the adapters may put the bytes they carry into a log or a failure's description.
- **FR-007**: The adapter's tests MUST pass on an iPhone simulator and on a Mac, through each app's usual build route and
  CI.
- **FR-008**: The result MUST record, for each kind of binding, the adapter's size, how many times bytes are copied at
  the boundary, and anything awkward.

#### One `rusqlite` version

- **FR-009**: One `rusqlite` version MUST be chosen for the proof and kept for its whole length (D3).
- **FR-010**: Each active app MUST be moved to that version and run through its own required checks, including its
  storage tests.
- **FR-011**: The move MUST change only the version. Each app keeps its own build options.
- **FR-012**: An app that can't move MUST have a recorded blocker: the library, the highest version it allows, and what
  removes the limit.

#### Both proofs

- **FR-013**: Nothing from these proofs merges into an app's main branch (D1).
- **FR-014**: All test data MUST be made up.
- **FR-015**: The results MUST be recorded in this repository without naming any app's unfixed weakness.

### Key Entities

- **Prototype type**: one of the KafkadeKit types in FR-001, and its tests.
- **Adapter**: the app-side conversion for one kind of binding, with its size and copy count.
- **App result**: for each active app, the `rusqlite` version tried, the outcome of its checks, and any blocker.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every prototype type makes the round trip unchanged in both apps, on both platforms: every test case
  passes.
- **SC-002**: Every failure test arrives as the expected typed failure, with no crash.
- **SC-003**: All seven active apps have a recorded result for the chosen version: passing, or a named blocker with its
  removal. None is left without an answer.
- **SC-004**: The maintainer can decide from this spec's results alone whether KafkadeKit's planned shape holds, and
  which `rusqlite` version the shared store uses.
- **SC-005**: No app's main branch changes, and every branch made for the proofs is deleted afterwards.

## Assumptions

- The UniFFI app uses the same UniFFI version as the other UniFFI apps, 0.33, so one proof covers all six.
- A proof in a real app is worth more than a copy: build scripts, Swift language modes and CI rules differ between apps,
  as the rehearsal showed.
- The real KafkadeKit modules, such as the Keychain and iCloud ones, and the shared store come in Phase 1, each with its
  own spec.
- `refinery`, the migration library in fond and toku, is replaced by the shared store's own migration runner, as the
  [design](../../docs/design.md#why-include-migrations) plans. This came forward from Phase 1 as
  [spec 003](../003-store-migration-runner/spec.md); see D3's update.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 0](../../docs/roadmap.md#phase-0-set-up-and-agree-the-format): "Prove three unknowns".
- **Issue**: None yet
- **Related ADRs**: None. Background: [Swift packages](../../docs/design.md#swift-packages),
  [why include migrations](../../docs/design.md#why-include-migrations), and
  [spec 001](../001-version-check/spec.md) for the rehearsal.

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-26 against each app's main branch.

| Surface | Current behavior | Source |
| --- | --- | --- |
| KafkadeKit | Doesn't exist. The rehearsal's `KafkadeRehearsal` module was a placeholder and has been removed | This repository |
| Bindings | brega, fond, kento, kora, ldgr and rook use UniFFI 0.33. toku uses a C interface, with a header generated from its Rust code, and wraps it in its own Swift package | Each app's lock file and `toku-ffi` |
| `rusqlite` | 0.44 in kento, kora, ldgr and rook; 0.43 in brega and fond; 0.41 in toku. The newest is 0.44 | Each app's lock file; crates.io |
| `refinery` | fond and toku use it for migrations. Its newest release allows `rusqlite` up to 0.43 | fond and toku lock files; crates.io |
| Build options | Each app chooses how its SQLite library is built, such as which encryption provider it uses | Each app's `Cargo.toml` |
| Release from one tag | `v0.0.1` and `v0.0.2` each released a Rust crate and a Swift package. All seven apps installed both from the same tag, and the version check confirmed both pointed to the same commit | [Spec 001](../001-version-check/spec.md), T064 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. No app data or saved format changes. The `rusqlite` proof runs each
  app's existing storage tests; it doesn't change any app's schema.
- **Encryption, keys, and secrets**: Unchanged. The proof carries made-up bytes in place of secrets, and checks that they
  never reach a log or failure description.
- **Interruption and recovery**: Not applicable. Nothing is saved; a stopped proof is run again.
- **Privacy**: No user data is involved. Results name apps only for neutral facts, such as a version number or a build
  result.

## Out of scope

- The real KafkadeKit modules, the shared store, and its migration runner.
- Merging anything from the proofs into an app.
- Moving any app to a new `rusqlite` version for real. That happens when each app adopts the shared store.
- Android, Windows and the web builds.
- pildora, while it is paused.

## Decisions

### D1: Where the proofs run

- **Options**:
  - **A: temporary branches in the real apps,** plus one in this repository for the prototype types. They use each
    app's real build and CI, and are never merged, like the rehearsal.
  - **B: small sample projects in this repository** that copy each binding style. Faster, and no app is touched. But a
    copy can miss what the rehearsal found: each app's build scripts, language modes and CI rules.
- **Recommendation**: **A**.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Temporary branches in the real apps, never merged**

### D2: Which UniFFI app

- **Options**:
  - **A: rook.** The simplest app and a Phase 1 pilot.
  - **B: kora.** A Phase 1 pilot with no vault yet.
  - **C: ldgr.** The pilot for the stricter key policy. Larger, with more to get in the way.
- **Recommendation**: **A**, rook. Like kora, it compiles in Swift 6 language mode, so it tests the stricter rules,
  and its Phase 1 pilot can build on the result.
- **Status**: Decided by the maintainer on 2026-12-26: **A. rook**

### D3: Which `rusqlite` version, and what counts for fond and toku

`refinery` stops fond and toku at 0.43. Every other app can reach 0.44.

- **Options**:
  - **A: 0.44.** Five apps prove it directly. For fond and toku, the result names `refinery` as the blocker and the
    shared store's migration runner as its removal, as the design already plans.
  - **B: 0.43.** Every app can reach it today. But four apps would go back a version, including the security library it
    bundles.
  - **C: 0.44, and replace `refinery` on fond's and toku's proof branches** with a small stand-in. A full proof now, but
    it means writing throwaway migration code in two apps.
- **Recommendation**: **A**. Going backwards on a security library is the wrong direction, and the planned runner
  already removes the blocker. If the runner slips, revisit C.
- **Status**: Decided by the maintainer on 2026-12-26: **A. 0.44; fond and toku are blocked by `refinery` until the shared store's migration runner**
- **Update, approved by the maintainer on 2026-12-26**: the runner exists
  ([spec 003](../003-store-migration-runner/spec.md), released in `v0.1.0`). toku adopted it and is on 0.44 with no
  `refinery` (toku#351), so toku isn't blocked. fond adopts it under spec 003 and is blocked only until that merges.
  The proof then reads fond's and toku's own main branches, like the four apps already on 0.44.

### D4: Whether the rehearsal proved "Rust and Swift release together from one tag"

- **Options**:
  - **A: yes.** Two releases each shipped a Rust crate and a Swift package from one tag, and all seven apps installed both.
  - **B: no,** until a release with several real modules.
- **Recommendation**: **A**. Adding modules doesn't change how a tag is released or installed. Publishing on crates.io
  is a separate step, already planned.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Yes, the rehearsal proved it**

### D5: What happens to the prototype types afterwards

- **Options**:
  - **A: discard them,** like the rehearsal's package. Phase 1 designs the real types with their own spec.
  - **B: keep them** as the start of KafkadeKit.
- **Recommendation**: **A**. They protect no data yet, and code here [earns its place](../../AGENTS.md) only when it
  does.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Discard them**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Spec | Accepted by the maintainer, with D1 to D5 as recorded above. Planning and implementation aren't authorized by this |
| 2026-12-26 | Change to the spec | D3's update approved by the maintainer: toku is on 0.44 with kafkade-core's runner, and fond is blocked only until its adoption merges |
