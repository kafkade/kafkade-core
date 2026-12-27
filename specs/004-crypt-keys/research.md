# Research: Keys in kafkade-crypt for Phase 1

Checked on 2026-12-26. Versions are the newest stable releases on crates.io and PyPI that day.

## R1: Libraries for each algorithm

- **Decision**: RustCrypto's crates, with default features off and only what's needed turned on:

  | Purpose | Crate | Version | Oldest Rust |
  | --- | --- | --- | --- |
  | XChaCha20-Poly1305 | `chacha20poly1305` | 0.11.0 | 1.85 |
  | HKDF-SHA256 | `hkdf` | 0.13.0 | 1.85 |
  | HMAC-SHA256 | `hmac` | 0.13.0 | 1.85 |
  | SHA-256 | `sha2` | 0.11.3 | 1.88 |
  | Argon2id, version 0x13 | `argon2` | 0.6.0 | 1.85 |
  | Wiping keys | `zeroize` | 1.9.2 | 1.85 |
  | Constant-time comparison | `subtle` | 2.6.1 | none stated |
  | The system's random source | `getrandom` | 0.4.4 | 1.85 |
  | Unicode NFC for passwords | `unicode-normalization` | 0.1.26 | 1.36 |

- **Rationale**: These are the reviewed, widely used Rust implementations. kora's prototype already uses
  `chacha20poly1305` 0.11 and `hkdf` 0.13, and ldgr uses `argon2` 0.6 and `hkdf` 0.13, so the pilots already
  know them. All allow Rust 1.91, the oldest this repository supports. All are MIT or Apache-2.0, plus Unicode-3.0
  for the normalization tables, which suit AGPL-3.0-only. No algorithm is written here
  ([AGENTS.md](../../AGENTS.md): don't invent cryptography).
- **Alternatives considered**: `ring` or `aws-lc-rs` (no XChaCha20-Poly1305, and a C or assembly build that
  complicates the web build); libsodium bindings (a C library, and no Argon2id parallelism above 1, which the
  format allows up to 4).

## R2: Randomness and the "no platform access" rule

- **Decision**: Use `getrandom` for every random byte, and nothing else that touches the system. See P2.
- **Rationale**: The format says random bytes come from the operating system's secure generator, and that work stops
  if it fails ([common rules](../../docs/vault-format.md#common-rules)). `getrandom` is the smallest way to reach it:
  one function, no files opened by our code, no network. On the web it needs its `wasm_js` feature, which getrandom
  advises libraries not to turn on; the web app turns it on, and so does this repository's web build check.
- **Alternatives considered**: the app passes random bytes in (keeps the package pure, but every app must then get
  randomness right, and a mistake there weakens every key); `rand` (larger, and adds nothing here).

## R3: The second program for the test vectors

- **Decision**: A Python program makes the vectors, and the Rust tests check them. See P1.
- **Rationale**: The format requires vectors "made by one program and checked by another that shares no code with
  it" ([records that must be refused](../../docs/vault-format.md#records-that-must-be-refused)). fond already does
  this with Python and PyNaCl (fond's `test-vectors/sync-v1/README.md`), and the maintainer's own tools are Python.
  The Python side uses:
  - PyNaCl 1.6.2 (libsodium) for XChaCha20-Poly1305;
  - argon2-cffi 25.1.0 (the reference C Argon2) for Argon2id, because libsodium allows only parallelism 1 and the
    format allows 1 to 4;
  - the standard library for SHA-256, HMAC, HKDF (RFC 5869 in a few lines), Unicode NFC and Crockford base32.
  None of that shares code with RustCrypto. Python is pinned to 3.13 in CI, so NFC uses one Unicode version.
- **Alternatives considered**: Go with `golang.org/x/crypto` and `x/text` (also independent and well pinned, but a new
  toolchain for the maintainer); Rust making the vectors and Python checking them (then a Rust bug could define the
  expected answer).

## R4: Keeping the fixed-nonce path away from apps

- **Decision**: Every random draw goes through one private function. Only the crate's own unit tests
  (`#[cfg(test)]`) can replace it with fixed bytes, to reproduce the vectors byte for byte.
- **Rationale**: FR-008 says a way to choose a nonce or salt must not be reachable by an app. A Cargo feature would be
  reachable, because any app can turn a feature on. `#[cfg(test)]` code exists only when this crate tests itself.
- **Alternatives considered**: a `test-vectors` feature (reachable by apps); checking only the opening side in tests
  (then creation would never be compared byte for byte).

## R5: Argon2id speed in tests

- **Decision**: Build `argon2` and `blake2` with optimization even in test builds (`[profile.dev.package.*]
  opt-level = 3`), and keep password vectors few: about five unlocks at the lowest allowed settings.
- **Rationale**: At the format's lowest settings (128 MiB, 3 passes) an unoptimized Argon2id takes many seconds;
  optimized, well under one second on CI. SC-003 compares refusing bad settings with one real unlock.
- **Alternatives considered**: settings below the limits for tests (would bypass the rule being tested).

## R6: Building for the web

- **Decision**: CI runs `cargo check -p kafkade-crypt --target wasm32-unknown-unknown --features wasm-js`, a package feature that turns on
  `getrandom/wasm_js` (plan revision 6).
- **Rationale**: The design says `kafkade-crypt` builds for the web ([design](../../docs/design.md#rust-packages)), and
  ldgr has a web client. No `std::time` call is made, since it fails on that target: the app passes the time in.
- **Alternatives considered**: a full `wasm-pack` test run (slower, needs a browser; deferred until an app uses it on
  the web).

## R7: Proving "no file, network or platform access" (SC-006)

- **Decision**: A short script lists the crate's normal dependencies with `cargo tree -e normal` and compares them with
  an allow-list kept beside the crate. CI fails on anything new. A search of `src/` for `std::fs`, `std::net`,
  `std::env`, `std::process`, `std::time` and `println!` must find nothing.
- **Rationale**: Each allowed dependency was checked by hand for system access; only `getrandom` has it (R2). A new
  dependency then needs a deliberate change to the list, which review sees.
- **Alternatives considered**: relying on review alone.

## R8: Open question in the format: `created_ms` in a changed header

The [key header](../../docs/vault-format.md#protected-the-key-header) has `created_ms`, but the format doesn't say
whether a new password or code keeps the first header's time or records the new revision's. An implementation must not
invent what the format leaves out. The maintainer decided on 2026-12-26: the time each revision was made (plan Q1),
now written in the format.

## R9: Advisory and licence checks for this repository

- **Decision**: Add `cargo deny` to CI for advisories, licences, bans and sources. See P4.
- **Rationale**: This is the first crate with cryptographic dependencies. The version check watches apps; `cargo deny`
  also stops a known-vulnerable or wrongly licensed crate from entering this repository's own lockfile.
- **Alternatives considered**: only the version check (finds problems after release, not before merge).
