# Quickstart: validating kafkade-testkit

Run from the repository root. All data is made up.

## Every check, as CI runs them

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo test --locked
cargo test --locked --features sqlcipher-tests
cargo test --locked -p kafkade-testkit --test large -- --ignored   # SC-008, run alone
cargo +1.91 check --locked
scripts/check-crypt-deps.sh
cargo deny check
npm run lint:markdown
```

## What each proves

| Scenario | Command | Expected |
| --- | --- | --- |
| The scanner finds every form, and nothing in clean folders (SC-001) | `cargo test --locked -p kafkade-testkit --test scan` | Passes |
| An unencrypted library is found; an encrypted one is clean (SC-002) | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test shared_checks` | Passes |
| A scan can't pass by mistake (SC-003) | `cargo test --locked -p kafkade-testkit --test fails_closed` | Passes |
| Nothing the crate prints holds a marker or secret (SC-004) | `cargo test --locked -p kafkade-testkit --test secrecy` | Passes |
| A broken operation is caught; the store passes every stop (SC-005) | `cargo test --locked -p kafkade-testkit --test interrupt` and the `shared_checks` command above | Passes |
| A failure repeats from its number (SC-006) | `cargo test --locked -p kafkade-testkit --test interrupt repeat` | Passes |
| Vectors run through the helper (SC-007) | `cargo test --locked -p kafkade-crypt` | Passes, 147 cases accounted for |
| 1 GiB in under a minute (SC-008) | the `large` command above | Passes, with the time printed |
| An app-shaped example runs every shared check (SC-009) | `cargo test --locked -p kafkade-testkit --features sqlcipher-tests --test example_app` | Passes |

## The command on a folder

```bash
cargo run --locked -p kafkade-testkit --bin kafkade-scan -- --markers markers.txt <folder>
echo $?   # 0 passed, 1 found something or failed, 2 bad input
```

## Repeating a failed stop

```bash
KAFKADE_TESTKIT_STOP=tick:1834 cargo test --locked -p kafkade-store --features sqlcipher-tests --test shared_checks <test name>
```
