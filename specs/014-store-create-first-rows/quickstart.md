# Quickstart: check creating with first rows

Everything runs from the repository root with made-up keys and data in temporary folders. What each check proves is in
the [plan's Verification](plan.md#verification); the interface is in [contracts/store.md](contracts/store.md).

## 1. The format comes first

- [contracts/format.md](contracts/format.md)'s text and rows L46 to L50 are in `docs/vault-format.md`, approved by the
  maintainer, before any code. `npm run lint:markdown` passes.

## 2. Rust, on macOS or Linux

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo test --locked
cargo test --locked --features sqlcipher-tests
cargo +1.91 check --locked
```

Expected: all pass. In the SQLCipher build, `tests/create.rs` runs rows L46 to L50, and `src/create.rs`'s unit tests
run the kill test for the new call (a stop at each point) and the injected failures. `create`'s own kill test keeps its
list of points.

## 3. Windows

CI's **Store on Windows** job runs the store's tests, including these.

## 4. By hand, once

Read `cargo doc -p kafkade-store --no-deps --open` for `create_with`, and `docs/conventions.md`, "Using a release": how
an app creates a library with its first rows (FR-011).

## 5. In brega and ldgr, after the release

Each moves its first rows into `create_with` and drops what it kept for the gap, and says so in its report (SC-005).
