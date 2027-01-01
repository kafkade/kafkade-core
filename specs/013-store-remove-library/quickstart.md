# Quickstart: check the library removal

Everything runs from the repository root with made-up data in temporary folders. What each check proves is in the
[plan's Verification](plan.md#verification); the interface is in [contracts/store.md](contracts/store.md).

## 1. The format comes first

- [contracts/format.md](contracts/format.md)'s text and rows L39 to L45 are in `docs/vault-format.md`, approved by the
  maintainer, before any code.
- `npm run lint:markdown` passes.

## 2. Rust, on macOS or Linux

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo test --locked
cargo test --locked --features sqlcipher-tests
cargo +1.91 check --locked
```

Expected: all pass. In the SQLCipher build, `tests/remove.rs` runs rows L39 to L45 with real libraries made by
`create`; the plain build runs the rows that need no encrypted library (L40, L42, L44, L45), and the unit tests in
`src/remove.rs` run the kill test (a stop after each step) and the injected failures.

Only the removal's tests:

```bash
cargo test --locked -p kafkade-store --features sqlcipher-tests --test remove
cargo test --locked -p kafkade-store --features sqlcipher-tests --lib remove
```

## 3. Windows

CI's **Store on Windows** job runs `cargo test --locked --no-fail-fast -p kafkade-store --features sqlcipher-tests`,
which includes `tests/remove.rs`. Expected: the same results, with the lease's file reported kept when the test's
other process opens it between the store letting go and removing it (R2).

## 4. By hand, once

- Read `cargo doc -p kafkade-store --no-deps --open`'s page for `remove`: the order, the lease, the folder, and what a
  stop leaves are all there, with no "never remove the lease's file" left in `Lease`'s documentation.
- Read `docs/conventions.md`, "Using a release": how an app removes a library (FR-014).

## 5. In the pilots, after the release

rook, kora and ldgr replace their own removal with `remove`, and say so in their pilot reports (SC-005).
