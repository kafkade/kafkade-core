# Implementation Plan: Keys in kafkade-crypt for Phase 1

**Branch**: `004-crypt-keys` (no Git branch; agents don't branch) | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

**Status**: Accepted, implemented on 2026-12-26, and released as `v0.2.0` on 2026-12-27 (GitHub release, immutable), with safe opening (spec D3).

## Summary

Build `kafkade-crypt`, the shared key code, covering what Phase 1 needs (spec D1): the format's single key
derivation, library ids and keys, the Protected key header with its password and recovery slots, the recovery code,
and the key check. It uses RustCrypto's reviewed crates and writes no algorithm of its own. A separate Python program
makes the test vectors from the [vault format](../../docs/vault-format.md), and the Rust tests must agree with every
case, refusals included. It isn't released alone: it ships with `kafkade-store`'s safe opening (spec D3), whose spec
comes next.

## Technical Context

**Language/Version**: Rust, edition 2024. Oldest supported Rust 1.91, as for the rest of the workspace. Python 3.13
for the second program only.

**Primary Dependencies**: `chacha20poly1305` 0.11, `hkdf` 0.13, `hmac` 0.13, `sha2` 0.11, `argon2` 0.6, `zeroize`
1.9, `subtle` 2.6, `getrandom` 0.4, `unicode-normalization` 0.1 ([research R1](research.md#r1-libraries-for-each-algorithm)).
`serde_json` for tests only. Python: PyNaCl 1.6.2 and argon2-cffi 25.1.0, pinned with hashes.

**Storage**: none. The package returns bytes; apps and the Keychain module store them.

**Testing**: `cargo test` against the shared vectors, plus property, timing and secrecy tests; the Python program in
CI; a web build check.

**Target Platform**: wherever the apps build (macOS, iOS, Linux, Windows) and the web (`wasm32-unknown-unknown`).

**Project Type**: a Rust library, the second member of this repository's workspace.

**Performance Goals**: one unlock at the lowest settings in under a second on CI; refusals before hashing at least 100
times faster (SC-003). Real devices are measured in ldgr's pilot (spec D2).

**Constraints**: no file, network, clock or platform access except the system's random source (P2); no `unsafe` (the
workspace forbids it); no app names; secrets wiped and never in errors. AGPL-3.0-only, not on crates.io yet.

**Scale/Scope**: about 1,200 lines of Rust plus tests, about 500 lines of Python, and one vector file of a few hundred
cases.

Q1, a gap in the format, is answered and the format updated. P1 to P4 are decided. Everything else is in [research.md](research.md).

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | The package makes and checks keys, headers and codes. When to ask for a password, screens, wording and storage stay in the app and the Keychain module | Pass |
| Code earns its place: two apps and protects data | Every app uses the key check and database key; every Protected app the header; every app the code | Pass |
| Rust decides, Swift carries | Rust only. No Swift, UniFFI or C | Pass |
| `kafkade-crypt` has no file, network or platform access | No files, network, clock or environment. The one exception is the system's random source, which the format requires (P2, decided) | Pass |
| Don't invent cryptography | Only the format's algorithms, from reviewed crates. No new combination | Pass |
| Never fall back to plaintext, or create, reset or replace a library | Nothing returns a key before every check. No result means "new library" | Pass |
| No telemetry; no secrets in logs or errors | No output at all. Errors carry no data (SC-005) | Pass |
| Saved formats need a spec and approval first | Only formats already in the approved vault format. Its one gap (Q1) was answered by the maintainer and written into the format | Pass |
| Test vectors, including ones that must be refused | Every in-scope refusal row has a vector, made and checked by two independent programs | Pass |
| No unfixed weakness written publicly | None involved | Pass |
| Test data is made up | Made-up app ids, passwords and keys | Pass |
| Checks | Extends the Rust job, adds Vectors and dependency jobs, and makes **CI Pass** need them. The name `CI Pass` stays | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: still passes.

## Project Structure

### Documentation (this feature)

```text
specs/004-crypt-keys/
├── spec.md
├── plan.md              # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── crypt.md         # the Rust interface and its errors
│   └── vectors.md       # the shared vector file
├── checklists/requirements.md
└── tasks.md             # made by /speckit-tasks after approval
```

### Source code

```text
Cargo.toml                         # adds the member, and opt-level 3 for argon2 and blake2 in tests (R5)
deny.toml                          # new: advisories, licences, bans, sources (P4)
crates/kafkade-crypt/
├── Cargo.toml                     # the dependencies in R1, default features off
├── allowed-dependencies.txt       # the allow-list for SC-006
├── src/
│   ├── lib.rs                     # the interface in contracts/crypt.md
│   ├── random.rs                  # the one source of random bytes; replaceable only under cfg(test) (R4)
│   ├── derive.rs                  # the format's derive function and labels
│   ├── app_id.rs
│   ├── keys.rs                    # LibraryId, DatabaseKey, VaultKey
│   ├── key_check.rs
│   ├── recovery_code.rs           # Crockford base32, check bits, typed and QR reading
│   ├── password.rs                # NFC, limits, hashing settings
│   ├── key_header.rs              # create, read, unlock, change, rollback checks
│   └── error.rs                   # CryptError, CodeError
└── tests/
    ├── vectors.rs                 # every case in vectors/crypt/v0.json
    ├── lifecycle.rs               # SC-008
    └── properties.rs              # SC-003, SC-004, SC-005
vectors/
├── requirements.txt               # PyNaCl and argon2-cffi, with hashes
└── crypt/
    ├── README.md                  # how the vectors are made and checked
    ├── make.py                    # the second program
    └── v0.json                    # the vectors
scripts/check-crypt-deps.sh        # SC-006
.github/workflows/ci.yml           # web build and dependency steps; Vectors and Dependencies jobs; CI Pass needs them
docs/conventions.md                # layout: kafkade-crypt and vectors/ exist
CHANGELOG.md                       # Unreleased: kafkade-crypt
```

**Structure Decision**: `kafkade-crypt` joins the one workspace beside `kafkade-store`. The vectors live at the top in
`vectors/`, where the [conventions](../../docs/conventions.md#layout) planned them, because Swift and later crates
will check the same files.

## Order of work

1. The crate's skeleton, errors, random source and derive function, with the dependency allow-list and `deny.toml`.
2. The Python program and the first vectors: derive, app id, database key, key check, recovery code.
3. Rust: app id, keys, key check, recovery code, until those vectors pass.
4. Python, then Rust: the key header, unlocking and its refusals.
5. Python, then Rust: header changes and rollback checks.
6. Property, timing, secrecy and end-to-end tests; the web build; CI jobs.
7. Documentation and the changelog. No release: that waits for safe opening (D3).

## Planning decisions

The spec's D1 to D3 are settled. These are smaller choices made while planning, each with a recommendation.

### P1: The second program

- **A (recommended)**: Python 3.13 with PyNaCl and argon2-cffi makes the vectors; Rust checks them. Same approach as
  fond's sync vectors, and Python is the maintainer's tool language.
- **B**: Go with `golang.org/x/crypto`. Equally independent, but a new toolchain to maintain.
- **Why a second program at all**: the vault format requires vectors "made by one program and checked by another
  that shares no code with it" ([records that must be refused](../../docs/vault-format.md#records-that-must-be-refused)).
  A program tested only against itself can be consistently wrong: if it misreads the format, say a byte order, a
  length prefix or which bytes a `mac` covers, its own tests still pass. A second program written separately from the
  format text catches that, and the vectors then hold the format still for every later implementation, including
  Swift and the apps' own tests. The cost is the Python program, about 500 lines, and one CI job.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Python makes the vectors, Rust checks them**

### P2: The system's random source

- **A (recommended)**: the package draws random bytes itself through `getrandom`, its only contact with the system.
  The format requires the operating system's generator, and one place doing it right protects every app.
- **B**: apps pass random bytes in. Keeps the package free of any system contact, but every app must then get
  randomness right.
- **Status**: Decided by the maintainer on 2026-12-26: **A. `getrandom`, the only system contact**

### P3: Default hashing settings

- **A (recommended)**: one default in the package, at the format's lowest limits (128 MiB, 3 passes, 1 lane), until
  ldgr's pilot measures real devices (D2). Apps may choose higher settings within the limits.
- **B**: no default; each Protected app chooses. Allows drift between ldgr and pildora.
- **Status**: Decided by the maintainer on 2026-12-26: **A. One default at the lowest limits**

### P4: Dependency checks for this repository

- **A (recommended)**: add `cargo deny` for advisories, licences, bans and sources to CI, plus the allow-list for
  `kafkade-crypt`. This is the first crate with cryptographic dependencies.
- **B**: the allow-list only, and the version check after release.
- **Status**: Decided by the maintainer on 2026-12-26: **A. `cargo deny` and the allow-list**

### Q1: `created_ms` in a changed header (a question about the format)

The [key header](../../docs/vault-format.md#protected-the-key-header) doesn't say what `created_ms` holds after a new
password or code. Changing the format needs the maintainer's approval, so this is asked, not assumed.

- **A (recommended)**: the time this revision was made. Each header then shows when it was written, and the first
  revision's time is still its own. Add one sentence to the vault format.
- **B**: the first header's time, unchanged by later revisions. Add one sentence to the vault format.
- **Status**: Decided by the maintainer on 2026-12-26: **A. The time each revision was made.** Added to the
  [key header](../../docs/vault-format.md#protected-the-key-header) the same day

## Complexity Tracking

No rule is broken, so nothing needs justifying. P2 is listed above because it interprets the "no platform access"
rule.

## Architecture decisions

- None in this repository. The formats are the vault format's, already approved. Q1 added one sentence to it.

## Data, security, and recovery design

- **Migrations and compatibility**: new formats only, all at version 0. No app writes them until it adopts the
  package. No real data exists, so nothing migrates and no older form is accepted.
- **Failure and interruption handling**: the package keeps no state. Each function either returns a whole result or
  an error, and a failed random draw stops it before anything is made.
- **Security boundaries**: keys enter and leave only as typed values that wipe themselves; `DatabaseKey::expose` and
  the code's `display` and `qr_text` are the deliberate exits. Comparisons of tags, hashes and key checks are constant
  time. The vault key is returned only after `mac` is checked. No error carries data.
- **Unchanged guarantees**: `kafkade-store` and its runner are unchanged. No app changes in this spec.

## Verification

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test -p kafkade-crypt --test vectors` (`derive` group, two app ids differ) | Passed | `derive_matches_every_vector`: 11 cases, including two app ids that give different keys, 2026-12-26 |
| FR-002 | `app_id` vectors; search of `crates/kafkade-crypt` for the eight app names | Passed | `app_id` vectors (8); no app names in `crates/kafkade-crypt` or `vectors/crypt` (case-insensitive search), 2026-12-26 |
| FR-003 | Unit test: a failing random source stops every function that draws | Passed | `a_failing_source_stops_the_draw`; every draw goes through `random::fill`, 2026-12-26 |
| FR-004 | Review: comparisons use `subtle` or `hmac` verification; secret types derive `ZeroizeOnDrop` | Passed | Review: `subtle::ConstantTimeEq` for hashes, key checks and code checks, `hmac` `verify_slice` for `mac`; secret types hold `Zeroizing`, aren't `Copy`; `zeroize` features on in `chacha20poly1305`, `hmac`, `sha2` and `argon2`, 2026-12-26 |
| FR-005 | `cargo test -p kafkade-crypt --test properties` (secrecy) | Passed | `nothing_secret_appears_in_errors_or_debug_text`; no error variant carries data, 2026-12-26 |
| FR-006 | Vectors: extra byte, wrong length, unknown flag for each format | Passed | Vectors: extra byte, one byte short, `present` 2, wrong marker, key check short and long, 2026-12-26 |
| FR-007 | Vectors: version 1 of `KHDR` and `KCHK` is unsupported; code versions 1 to 3 need a newer app | Passed | Vectors: `KHDR` version 1 (also short) and `KCHK` version 1 (also short) are `Unsupported`; code versions 1 to 3 need a newer app, 2026-12-26 |
| FR-008 | Review: random draws only in `random.rs`; its replacement exists only under `cfg(test)` | Passed | Review: random draws only in `random.rs`; `random::fixed` exists only under `#[cfg(test)]`, per thread, cleared even on panic, 2026-12-26 |
| FR-009 | `cargo check -p kafkade-crypt --target wasm32-unknown-unknown --features wasm-js`; `scripts/check-crypt-deps.sh`; search of `src` | Passed | `cargo check --locked -p kafkade-crypt --target wasm32-unknown-unknown --features wasm-js`; `scripts/check-crypt-deps.sh`; no `std::fs`, `std::net`, `std::env`, `std::process`, `std::time` or printing in `src`, 2026-12-26 |
| FR-010 | Unit tests: sizes of generated ids and keys | Passed | `LibraryId`, `DatabaseKey`, `VaultKey` and the code secret are fixed-size arrays; `vaults_are_created_byte_for_byte`, 2026-12-26 |
| FR-011 | `database_key` vectors | Passed | `database_key` vectors and every created vault's `database_key`, 2026-12-26 |
| FR-012 | `key_header` vectors, both forms | Passed | `vaults_are_created_byte_for_byte`; both forms in every `create_vault` case, 2026-12-26 |
| FR-013 | K1 vectors; timing test | Passed | K1 vectors; the timing test shows the refusal comes before any hashing, 2026-12-26 |
| FR-014 | K2 to K4 vectors give one error | Passed | K2, K3 and K4 vectors and a changed `mac` all give `UnlockFailed`, 2026-12-26 |
| FR-015 | Password vectors: NFC, 1,024 bytes, 12 characters | Passed | `passwords` vectors: 11 and 12 scalars, 1,024 and 1,025 bytes, each also through NFC, 2026-12-26 |
| FR-016 | `header_changes` vectors | Passed | `header_changes_are_made_byte_for_byte`; `header_changes` vectors, including `LimitReached`, 2026-12-26 |
| FR-017 | K5 and K9 vectors | Passed | K5 and K9 vectors, 2026-12-26 |
| FR-018 | K6 vector; recovery-only form equals the vector | Passed | K6 vector; every recovery-only form equals the vector; `read-cloud`, 2026-12-26 |
| FR-019 | Unit test: the limits equal the format's | Passed | `settings` vectors at each limit and just outside, 2026-12-26 |
| FR-020 | `recovery_code` vectors, C1 to C3 and C9 | Passed | `recovery_code` vectors: C1 to C3 and C9, typed variants and QR text, 2026-12-26 |
| FR-021 | `recovery_unlock` vectors, C4 and C8 | Passed | `recovery_unlock` vectors: C4, K4, changed `mac`; `header_changes/C8-old-code`, 2026-12-26 |
| FR-022 | `key_check` vectors | Passed | `key_check` vectors, and `changing_any_byte_is_refused` for the key check, 2026-12-26 |
| FR-023 | Review: every in-scope row in [contracts/vectors.md](contracts/vectors.md) has a case | Passed | Rows K1 to K6, K9, K10, C1 to C4, C8 and C9 each have at least one case (`covers` field in `v0.json`), 2026-12-26 |
| FR-024 | The Vectors CI job; `make.py --check`; the regenerated file equals the committed one | Passed | `make.py --check vectors/crypt/v0.json`: 147 of 147; regenerating gives identical bytes; pull request #18's Vectors job and **CI Pass** succeeded, 2026-12-27 |
| FR-025 | At the joint release with safe opening (D3): `npm run check:affected` and the changelog | Passed | `v0.2.0`: `security/affected.json` entry, `npm run check:affected` passed, changelog section `[0.2.0]`; released as `v0.2.0` on 2026-12-27 (GitHub release, immutable) |
| FR-026 | Review: nothing outside D1's scope in the crate | Passed | Review: no sealed records, age recovery, `KKEY`, device QR code or pointer in the crate, 2026-12-26 |
| SC-001 | Both programs pass on the same file | Passed | Python 147 of 147, and `every_vector_agrees` plus the byte-for-byte unit tests in Rust, 2026-12-26 |
| SC-002 | K2 to K4 vectors compare equal errors | Passed | K2, K3, K4 and changed-`mac` cases all expect `UnlockFailed` and pass, 2026-12-26 |
| SC-003 | Timing test in `properties.rs` | Passed | `cargo test --locked -p kafkade-crypt --test timing -- --ignored`; it fails if the slot-hash check is removed, 2026-12-26 |
| SC-004 | Typo test in `properties.rs` | Passed | `the_typo_check_catches_almost_every_real_mistake`: over 1,000,000 distinct mistakes, each tried once, fewer than 10 passed; passed 10 runs in a row after revision 18, 2026-12-27 |
| SC-005 | Secrecy test in `properties.rs` | Passed | `nothing_secret_appears_in_errors_or_debug_text`, 2026-12-26 |
| SC-006 | Web build and `scripts/check-crypt-deps.sh` | Passed | Web build and `scripts/check-crypt-deps.sh`, 2026-12-26 |
| SC-007 | The pull request's CI run, with **CI Pass** | Passed | Pull request #18: the Rust, Vectors and Dependencies jobs ran and **CI Pass** succeeded, 2026-12-27 |
| SC-008 | `cargo test -p kafkade-crypt --test lifecycle` | Passed | `a_protected_vault_lives_its_whole_life`, 2026-12-26 |

## Revisions

### Revisions after review (2026-12-26)

An independent review of this plan by Grok 4.7, a model from another family, before any code: 8 blocking and 9
important findings. Each was checked against the vault format and found to hold. All are accepted here, under the
maintainer's authorization to implement with that review.

1. **One error for each unlock call.** `unlock_with_password` returns `UnlockFailed` for a wrong password, a changed
   or foreign slot and a bad `mac` (K2 to K4). `unlock_with_code` returns `CodeDoesntOpen` for a wrong code, an older
   code, a changed or foreign recovery slot and a bad `mac` (C4, C8, K4). The two calls may differ from each other.
   K3 is refused before Argon2id, as the format orders, so it is faster than K2: the error is the same, the timing
   isn't, and no dummy hashing is added.
2. **Secrets go in and out only in wiping types.** `DatabaseKey::from_bytes` takes `&[u8; 32]` and copies into
   wiping memory; no secret type is `Copy`. A recovery code's text comes back as `Zeroizing<String>`. `argon2`'s
   `zeroize` feature is on, and every intermediate key is wiped on every path.
3. **Recovery-only headers.** A password unlock of a recovery-only header returns `NeedsCompleteHeader` before any
   hashing. `with_new_password` always returns the complete form.
4. **Encodings and draw order.** The slot data names header fields, and each keeps the width the header layout gives
   it: `version` and `policy` `u8`; `key_version`, `made_at`, `m_kib`, `t` and `p` `u32`; all big-endian (common
   rules). Where `derive` takes `key_version` as `extra`, it is `key_version u32`, as in the root key's derivations;
   "empty" is no bytes. This reads the format; it adds nothing. **Approved by the maintainer on 2026-12-27 and
   written into the [vault format](../../docs/vault-format.md#common-rules)**, with no byte changed. The order random bytes are drawn in is the crate's, not the
   format's, and is fixed in [contracts/vectors.md](contracts/vectors.md#random-draw-order) so both programs agree.
5. **Password limits apply after NFC**: at most 1,024 bytes of NFC UTF-8, and at least 12 scalar values of NFC.
   Vectors cover both boundaries, including strings that NFC shortens.
6. **Web build and dependency list.** A package feature `wasm-js = ["getrandom/wasm_js"]`, off by default, which CI
   turns on for the web check. The allow-list compares `cargo tree --target all`, so it is the same on every host.
7. **Typo test** counts only changes the reader must see: a substitution that changes the normalized symbols, or a
   swap of two different neighbours. Case changes and `O`, `I`, `L` aren't mistakes.
8. **Mutation test** changes only bytes the format must refuse: key headers, slots, `mac` and key checks.
9. **The recovery-only form** is the complete header with `present` 0 and the contents removed; `made_at` and `hash`
   stay, and `mac` is the same. A vector shows it.
10. **More refusals**: a Protected header with policy 1, a `present` byte other than 0 or 1, an extra byte after a
    header, passwords of 11 scalars and of 1,025 bytes, short and dashed QR text, and a vault key that doesn't match
    the header when changing it (`UnlockFailed`, no header made). Reading order for `KHDR` and `KCHK`: the marker
    first; then, if the version byte is there and newer, `Unsupported` whatever the length; otherwise `Unreadable`.
11. **Reading isn't trusting.** `read` returns `revision` and `commit` before any `mac` check, so the contract says
    they are untrusted until an unlock succeeds, and an app updates its remembered position only after one. Unlocking
    doesn't apply K5 or K9; the app calls `check_not_older` and `check_builds_on`. The lifecycle test shows both.
12. **Timing test** runs in its own test file, takes the median of three unlocks, and needs 100 times faster.
13. **Fixed randomness** is per thread, used only by the crate's own unit tests; byte-for-byte creation tests live in
    the crate.
14. **The Python calls** are named: PyNaCl's `crypto_aead_xchacha20poly1305_ietf_encrypt` with the nonce kept
    apart and output ciphertext ‖ tag, and argon2-cffi's `hash_secret_raw` with type ID, version 0x13, memory in
    KiB, `p` lanes and no secret or associated data.
15. **Order and CI time.** T005 follows T002. The Rust job's timeout rises to 30 minutes.
16. **Found while building** (2026-12-26): `VaultKey` needs `from_bytes` and `expose` like `DatabaseKey`, because a
    Protected app keeps the vault key in a device-only Keychain item. A new error, `LimitReached`, refuses a change at
    revision `u32::MAX`, since counters never wrap (common rules). `chacha20poly1305`, `hmac` and `sha2` have their
    `zeroize` features on, so cipher and MAC state is wiped too. A mistake in a recovery code's first character can
    read as a newer code, because the version is read before the check; the C1 vectors use examples the check is
    known to catch, as the format says. The timing test also covers K3, because a missing hash check still fails
    later, at decryption, and only the timing shows it.
17. **After the implementation review** (2026-12-26, same reviewer): an opened vault key goes straight into wiping
    memory, with no plain copy; the timing test is ignored in the ordinary run and runs alone in its own CI step;
    `zeroize`'s unused `derive` feature is off, which drops five build-time crates from the allow-list; `make.py`
    refuses a change at the last revision with `LimitReached`, and vectors cover that and a revision-1 header with a
    parent; the fixed random source is cleared even if a test panics.
18. **A flaky typo test** (2026-12-27). The first version drew a million random mistakes from 1,000 codes, so each
    possible swap was tried about 17 times, and one swap that happened to pass counted 17 times: the test failed now
    and then though the check is sound. It now tries every distinct mistake once, on fresh random codes. The second
    program measured the same rate independently: 3 passes in 1,395,000 substitutions, none in 42,106 swaps.
19. **CI refused the workflow** (2026-12-27, PR #18). This repository allows only `actions/checkout`, with every action
    pinned by commit, so `actions/setup-python` made GitHub reject the whole workflow before any job ran. The Vectors
    job now installs a pinned Python 3.13 build checked by SHA-256, as the Markdown job installs Node.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Plan | Accepted by the maintainer, with P2, P3, P4 and Q1 decided as recorded above. P1 is open. Tasks and implementation aren't authorized by this |
| 2026-12-26 | P1 | Decided by the maintainer: A, and tasks requested (`/speckit-tasks`). Implementation isn't authorized by this |
| 2026-12-26 | Tasks and implementation | Tasks accepted and implementation authorized by the maintainer, with an independent review (`/rubberduck`) |
