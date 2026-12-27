# Research: Shared Swift types and one SQLite library

Checked on 2026-12-26 against each app's main branch, crates.io and the `refinery` repository. The `rusqlite` trial ran
on a temporary copy of brega, since deleted. No app was changed.

## R1. Where `rusqlite` stands in each app

- **Finding**: kento, kora, ldgr and rook already use 0.44, the newest. brega and fond use 0.43, and toku 0.41.
- **brega**: moves to 0.44 by changing two version lines, `rusqlite` and the low-level SQLite library its storage crate
  also names. With both changed, `brega-uniffi` built and `brega-storage`'s tests passed: 94, 2, 23 and 20 tests in its
  four test groups. Changing only `rusqlite` fails, because two copies of the SQLite library can't be linked.
- **fond and toku**: `refinery`, their migration library, allows `rusqlite` only up to 0.43. That holds for its newest
  release and its unreleased main branch. Upstream has added each new `rusqlite` version within a few weeks: 0.40 in
  September, 0.41 in October, 0.43 on 8 December. 0.44 came out on 10 December, and no change for it is open yet.
- **Decision**: per D3, fond's and toku's result names `refinery` as the blocker, and the shared store's migration
  runner as its removal. If `refinery` adds 0.44 before the proof ends, both apps are tried on it too.
- **Decision**: kento, kora, ldgr and rook pass on their main branch's own CI, with no proof branch needed (P3).
- **Update, 2026-12-26**: `refinery` no longer matters. toku moved to kafkade-core's runner and `rusqlite` 0.44.0
  (toku#351; its `Cargo.lock` has no `refinery`). fond does the same under
  [spec 003](../003-store-migration-runner/spec.md). Both then count like the four apps above, on their main branch's
  own CI (D3's update, approved by the maintainer on 2026-12-26).

## R2. How rook's UniFFI binding passes values

- **Finding**: rook uses UniFFI 0.33 with Rust attributes: records, enums and one error type with a message per case.
  Bytes cross as Swift `Data` and Rust `Vec<u8>`. RookKit wraps the generated code and has its own test target.
- **Decision**: the proof adds Rust records and a typed failure for the prototype types, and a Swift adapter in RookKit
  that converts between them and KafkadeKit's types.
- **Consequence**: this changes rook's UniFFI surface on a branch that is never merged. rook's rules require a spec for
  such a change before it merges; this spec covers the proof.

## R3. How toku's C interface passes values

- **Finding**: toku's functions return a status code, and a thread-local function gives the last error's message.
  Inputs are caller-owned and copied by Rust. Bytes come in as a pointer and length. Bytes going out are written into a
  buffer the caller provides. Every function catches Rust panics and returns a status instead. A header is generated
  from the Rust code. TokuKit wraps it in Swift and has its own tests, including tests that secrets don't leak.
- **Decision**: the proof follows these same rules. It adds a status for a typed failure, and a function that reports
  the failure's kind and details. Rust never hands Swift memory that Swift has to free, and the reverse.

## R4. Swift language modes

- **Finding**: rook compiles in Swift 6 language mode, and toku in Swift 5 mode.
- **Decision**: the prototype package compiles in Swift 6 mode, so its types must be safe to share between threads. A
  Swift 5 app can use a Swift 6 package, so toku tests the other direction (P1).

## R5. How the apps get the prototype package

- **Decision**: the apps' proof branches use the prototype from a branch of this repository (P2).
- **Rationale**: tags here are permanent, so a tag for throwaway code is wrong. A local path works on the Mac but not in
  CI.
- **Alternatives**: a release tag such as `v0.0.3`, which would be permanent and would need an entry in the list of
  affected versions.

## R6. Measuring copies

- **Decision**: count how many times bytes are copied at the boundary by reading each binding's generated or hand-written
  code. Then check it with a 1 MiB payload in the tests, recording the time each round trip takes.
- **Rationale**: a precise count matters only if it is large. The design moves records, not files.

## R7. Keeping secret bytes out of logs

- **Decision**: the tests put a fixed, made-up marker in the bytes, then check that it never appears in any description,
  debug output or failure message, in Swift or in Rust. toku's existing leak tests are the model.
