# Quickstart: validating safe opening

Run from the repository root. Every library in these tests is made up, in a temporary folder.

## The two builds

```sh
cargo test --locked -p kafkade-store                            # plain SQLite: every create and open is refused
cargo test --locked -p kafkade-store --features sqlcipher-tests # SQLCipher: every refusal row and scenario
```

Expected: both pass. The plain run includes the check that the folder stays empty (SC-004).

## The refusal rows

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals
```

Expected: one test per row L1 to L18 in [contracts/refusal-rows.md](contracts/refusal-rows.md), each comparing the
exact result and every file's hash before and after (SC-001, SC-002).

## Interrupted creation

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create::interrupted
```

Expected: stopped after each step, the path opens as `NotFound` or as `Opened` with `NeedsRepair`, never as damaged
(SC-005).

## The whole life of a library

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --test lifecycle
```

Expected: SC-007's sequence, from a key made by `kafkade-crypt` to a repaired key check.

## Secrets and the rest of the checks

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --test secrecy
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo +1.91 check --locked
scripts/check-crypt-deps.sh
cargo deny check
npm run lint:markdown
```

Expected: all pass. `secrecy` searches every result's text and debug output for the key in raw, hexadecimal and
Base64 form, and for the path (SC-006).
