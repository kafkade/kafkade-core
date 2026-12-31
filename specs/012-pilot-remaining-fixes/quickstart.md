# Quickstart: validating the pilots' remaining shared findings

How to show the feature works once it is built. The interface is in [contracts](contracts/), the values in the
[data model](data-model.md).

## 1. The format comes first

The wording in [contracts/format.md](contracts/format.md) is in `docs/vault-format.md`, approved by the maintainer,
before any code changes. `npm run lint:markdown`.

## 2. Rust

```sh
cargo test --locked
cargo test --locked --features sqlcipher-tests
cargo test --locked -p kafkade-store --features test-support,sqlcipher-tests
cargo tree -p kafkade-store -e features --edges normal --locked | grep -c 'rusqlite feature "cache"'   # expect 0
```

Expected, among the existing tests:

- `kafkade-crypt`: `verify` accepts the header its key made and refuses another key, another app and each changed
  byte; `password_settings` matches what the header was made with, `None` when recovery-only; recovery codes compare;
  `as_str` is the normalized text; the secrecy tests cover the new values.
- `kafkade-store`: L37 (the folder sort, with look-alikes) and L38 (`present` equals `inspect`'s `Present`, snapshot
  unchanged); the test-support constructors build values equal to real ones.
- `kafkade-testkit`: `secrets_from` finds a planted run secret and reports a failure; `child` starts, holds and ends
  a child, including when the test panics. The store's tests use `child` instead of their own helpers.

Then the rest: `cargo fmt --check`, both Clippy runs, `cargo +1.91 check --locked`, `cargo deny check`,
`scripts/check-crypt-deps.sh` (no new dependency), and the vectors.

## 3. Swift

```sh
swift build && swift test
xcodebuild test -scheme KafkadeKit-Package -destination 'platform=iOS Simulator,name=iPhone 17,OS=26.5'
xcodegen generate --spec swift/TestHost/project.yml
xcodebuild test -project swift/TestHost/KafkadeTestHost.xcodeproj -scheme KafkadeTestHost \
  -destination 'platform=iOS Simulator,name=iPhone 17,OS=26.5'
```

Expected: `FolderInspection` cases from a fake file system and in the hosted test; the cover window shows above a
presented sheet when its controller is told the scene isn't active, and hides when it is; `FaceID.notRequired`
everywhere.

## 4. Documentation

Each row of [research R13](research.md#r13-where-each-documentation-item-goes-fr-015) has its passage in the place it
names.
