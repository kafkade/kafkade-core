# Quickstart: validating the pilots' shared cases M1 to M5

How to show the feature works, once it is built. The interface is in [contracts](contracts/), the values in the
[data model](data-model.md).

## Prerequisites

- Rust from `rust-toolchain.toml`, and Rust 1.91 for the oldest-Rust check.
- Xcode 26.6 and XcodeGen, for the Swift tests.
- Windows results come from CI's **Store on Windows** job.

## 1. The format comes first

The wording in [contracts/format.md](contracts/format.md) is in `docs/vault-format.md`, approved by the maintainer,
before any code changes.

```sh
npm run lint:markdown
```

## 2. The store, plain and on SQLCipher

```sh
cargo test --locked -p kafkade-store
cargo test --locked -p kafkade-store --features sqlcipher-tests
```

Expected, among the existing tests:

- `tests/refusals.rs`: L29 (a hot journal at each standing; the refused library's header and schema read through
  SQLite match its last commit; `repaired` is true), L30 (the header after a rollback is the restored one).
- `tests/runner.rs`: L31 (a second process holds the write lock; `migrate`, `migrate_to` and `progress` each return
  `StoreError::Busy`, naming the step only when one had started; nothing applied), and each `ErrorCategory` from a
  made-up failure.
- `tests/lease.rs`: L32 to L36, with a child process for each pair of modes and for a killed holder; waits end within
  their limit.
- `tests/secrecy.rs`: no made-up path, key, SQL text or content in any error's `Display` or `Debug`.

## 3. The rest of the Rust checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo +1.91 check --locked
cargo deny check
scripts/check-crypt-deps.sh
```

`cargo deny check` shows no new dependency: the lease uses the standard library.

## 4. Swift

```sh
swift build
swift test
xcodegen generate --spec swift/TestHost/project.yml
xcodebuild test -project swift/TestHost/KafkadeTestHost.xcodeproj -scheme KafkadeTestHost \
  -destination 'platform=iOS Simulator,name=iPhone 17,OS=26.5'
```

These are CI's **Swift** job's commands. Locally, use a simulator no other project's UI tests are using.

Expected: the double's and conformance tests for `exists` and `list` on macOS; in the hosted Simulator tests, an item
of each `FaceID` and `Availability` exists with no prompt, `list` returns exactly the saved names under its group and
none of another group's, and deleting each listed name empties the list.

## 5. What can't be checked here

- iOS on a device: a locked device during `list` and `exists`, and a shared lease held at suspension in an app group
  container, and the real Keychain on the Mac. Deferred to #57 (TD01), with #40.
- SC-006: each pilot removes its own locks, code mapping and Keychain queries when it adopts the release, in its own
  repository.
