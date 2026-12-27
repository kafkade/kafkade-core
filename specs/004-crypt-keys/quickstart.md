# Quickstart: proving the keys work

How to check the finished feature. Nothing here works yet. The interface is in
[contracts/crypt.md](contracts/crypt.md), and the vectors in [contracts/vectors.md](contracts/vectors.md).

## 1. Rust tests

From the repository root:

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -p kafkade-crypt
```

Expect every acceptance scenario in the spec's User Stories 1 to 5 to pass, including:

- every case in `vectors/crypt/v0.json`, valid and refused;
- one end-to-end test (SC-008): create a vault, unlock with the password, unlock with the code, change the password,
  change the code, then check the database key against a new key check;
- the typo test (SC-004): over 1,000,000 random single-character mistakes and neighbour swaps, fewer than 10 pass;
- the timing test (SC-003): refusing settings outside the limits, or a slot that doesn't match its hash, is at least
  100 times faster than an unlock at the lowest settings. It runs alone, not in the ordinary run:
  `cargo test --locked -p kafkade-crypt --test timing -- --ignored`;
- the secrecy test (SC-005): no error's text or debug output contains any byte of the key, password or code used.

The rest of the workspace still passes: `cargo test --locked` and `cargo test --locked --features sqlcipher-tests`.

## 2. The second program

```bash
python3.13 -m venv .venv
.venv/bin/pip install --require-hashes -r vectors/requirements.txt
.venv/bin/python vectors/crypt/make.py > /tmp/v0.json && diff /tmp/v0.json vectors/crypt/v0.json
.venv/bin/python vectors/crypt/make.py --check vectors/crypt/v0.json
```

Expect no difference, and every case confirmed.

## 3. Boundaries

```bash
rustup target add wasm32-unknown-unknown
cargo check --locked -p kafkade-crypt --target wasm32-unknown-unknown --features wasm-js
scripts/check-crypt-deps.sh
cargo +1.91 check --locked
cargo deny check
```

Expect the web build to pass, the dependency list to match the allow-list, Rust 1.91 to build, and no advisory,
licence or source problem. A search of `crates/kafkade-crypt/src` for `std::fs`, `std::net`, `std::env`,
`std::process`, `std::time` and `println!` finds nothing.

## 4. CI

Open the pull request. Expect the Rust job (with the web build and dependency check), the new Vectors job and the
dependency check job to run, and **CI Pass** to wait for all of them.

## 5. A mistake is caught

Change one byte of any case in `vectors/crypt/v0.json`. Expect both programs to fail on it. Put it back.
