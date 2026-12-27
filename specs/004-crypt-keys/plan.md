# Implementation Plan: Keys in kafkade-crypt for Phase 1

**Branch**: `004-crypt-keys` (no Git branch; agents don't branch) | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

**Status**: Accepted. Nothing here works yet.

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
| FR-001 | `cargo test -p kafkade-crypt --test vectors` (`derive` group, two app ids differ) | Pending | |
| FR-002 | `app_id` vectors; search of `crates/kafkade-crypt` for the eight app names | Pending | |
| FR-003 | Unit test: a failing random source stops every function that draws | Pending | |
| FR-004 | Review: comparisons use `subtle` or `hmac` verification; secret types derive `ZeroizeOnDrop` | Pending | |
| FR-005 | `cargo test -p kafkade-crypt --test properties` (secrecy) | Pending | |
| FR-006 | Vectors: extra byte, wrong length, unknown flag for each format | Pending | |
| FR-007 | Vectors: version 1 of `KHDR` and `KCHK` is unsupported; code versions 1 to 3 need a newer app | Pending | |
| FR-008 | Review: random draws only in `random.rs`; its replacement exists only under `cfg(test)` | Pending | |
| FR-009 | `cargo check -p kafkade-crypt --target wasm32-unknown-unknown --features getrandom/wasm_js`; `scripts/check-crypt-deps.sh`; search of `src` | Pending | |
| FR-010 | Unit tests: sizes of generated ids and keys | Pending | |
| FR-011 | `database_key` vectors | Pending | |
| FR-012 | `key_header` vectors, both forms | Pending | |
| FR-013 | K1 vectors; timing test | Pending | |
| FR-014 | K2 to K4 vectors give one error | Pending | |
| FR-015 | Password vectors: NFC, 1,024 bytes, 12 characters | Pending | |
| FR-016 | `header_changes` vectors | Pending | |
| FR-017 | K5 and K9 vectors | Pending | |
| FR-018 | K6 vector; recovery-only form equals the vector | Pending | |
| FR-019 | Unit test: the limits equal the format's | Pending | |
| FR-020 | `recovery_code` vectors, C1 to C3 and C9 | Pending | |
| FR-021 | `recovery_unlock` vectors, C4 and C8 | Pending | |
| FR-022 | `key_check` vectors | Pending | |
| FR-023 | Review: every in-scope row in [contracts/vectors.md](contracts/vectors.md) has a case | Pending | |
| FR-024 | The Vectors CI job; `make.py --check`; the regenerated file equals the committed one | Pending | |
| FR-025 | At the joint release with safe opening (D3): `npm run check:affected` and the changelog | Pending | |
| FR-026 | Review: nothing outside D1's scope in the crate | Pending | |
| SC-001 | Both programs pass on the same file | Pending | |
| SC-002 | K2 to K4 vectors compare equal errors | Pending | |
| SC-003 | Timing test in `properties.rs` | Pending | |
| SC-004 | Typo test in `properties.rs` | Pending | |
| SC-005 | Secrecy test in `properties.rs` | Pending | |
| SC-006 | Web build and `scripts/check-crypt-deps.sh` | Pending | |
| SC-007 | The pull request's CI run, with **CI Pass** | Pending | |
| SC-008 | `cargo test -p kafkade-crypt --test lifecycle` | Pending | |

## Revisions

None yet.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Plan | Accepted by the maintainer, with P2, P3, P4 and Q1 decided as recorded above. P1 is open. Tasks and implementation aren't authorized by this |
| 2026-12-26 | P1 | Decided by the maintainer: A, and tasks requested (`/speckit-tasks`). Implementation isn't authorized by this |
