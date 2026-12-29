# Quickstart: validating temporary storage in memory

Run from the repository root. Every library in these tests is made up, in a temporary folder.

## The two builds

```sh
cargo test --locked -p kafkade-store                            # plain SQLite: still refused as L1, rows L19 and L20 by their decision functions
cargo test --locked -p kafkade-store --features sqlcipher-tests # SQLCipher: every library keeps temporary storage in memory
```

Expected: both pass. The plain build's L1 tests are unchanged: its SQLite reports `TEMP_STORE=1`, but L1 refuses
first.

## The new rows

```sh
cargo test --locked -p kafkade-store --lib engine
```

Expected: tests named for L19 and L20 pass, covering every value in [research R2 to R4](research.md) and the
[refusal rows](contracts/refusal-rows.md).

## What a library's connection reports

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals temporary_storage
```

Expected: for a library from `create`, from `open`, from `open` with a repair, and after `into_connection`,
`PRAGMA temp_store` is 2 and `PRAGMA compile_options` has `TEMP_STORE=2` (SC-001).

## The rest of the checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo +1.91 check --locked
npm run lint:markdown
```

Expected: all pass, and the shared checks in `tests/shared_checks.rs` still pass in the SQLCipher run (SC-004).
