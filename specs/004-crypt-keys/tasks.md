# Tasks: Keys in kafkade-crypt for Phase 1

**Input**: Design documents from `/specs/004-crypt-keys/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Accepted by the maintainer on 2026-12-26, and implementation authorized the same day ("accept tasks and go
ahead with implementation"), with an independent review by a model from another family.

**Tests**: Included. The spec's success criteria and FR-023 to FR-024 depend on them: the shared vectors, and the
property, timing, secrecy and end-to-end tests in [quickstart.md](quickstart.md). In each story, the Python cases come
first, then the Rust tests that read them, which must fail before the code is written.

**Organization**: By user story, in the order the code needs them. User Story 3 (keys and the key check) comes first,
because every other story uses its types. User Story 2 (the recovery code) comes before User Story 1, because creating
a Protected vault makes a code. User Story 4 builds on User Story 1. User Story 5 closes the proof.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, push, branch, tag, pull
  request and release is one of these.

## Path Conventions

- Paths are in this repository: `crates/kafkade-crypt/`, `vectors/`, `scripts/`, `.github/`.
- **The byte layouts are in the [vault format](../../docs/vault-format.md).** Tasks cite its sections and
  [data-model.md](data-model.md); they don't repeat the layouts.
- **Test data is made up.** App ids such as `test-app` and `other-app`, passwords such as `made-up passphrase 1`.
  Never a real app's name, key or library.
- **Python writes `vectors/crypt/v0.json`; Rust never writes it.** When a story adds cases, the Python program gains
  them first and the file is regenerated.

---

## Phase 1: Setup

**Purpose**: The crate, the second program and the checks exist, empty.

- [X] T001 Add `crates/kafkade-crypt` to the workspace members in `Cargo.toml`, and add `[profile.dev.package.argon2]` and `[profile.dev.package.blake2]` with `opt-level = 3` (research R5) (verified: workspace builds; `kafkade-crypt` is a member; argon2 and blake2 built with opt-level 3 in tests)
- [X] T002 Create `crates/kafkade-crypt/Cargo.toml` taking every package field from the workspace, with the dependencies and versions in [research R1](research.md#r1-libraries-for-each-algorithm), default features off and only the needed features on; `getrandom` without `wasm_js`, plus a package feature `wasm-js = ["getrandom/wasm_js"]` that is off by default (R6, plan revision 6). Dev-dependencies: `serde_json` only. Add an empty `crates/kafkade-crypt/src/lib.rs` with `#![forbid(unsafe_code)]`, then update `Cargo.lock` with `cargo update -p kafkade-crypt` (verified: `cargo +1.91 check --locked` passes; `Cargo.lock` gained only new crates, no existing version moved)
- [X] T003 [P] Create `vectors/requirements.txt` pinning PyNaCl 1.6.2 and argon2-cffi 25.1.0 with hashes (`pip-compile --generate-hashes` or `pip hash`), and `vectors/crypt/README.md` saying how the vectors are made and checked, and that all data is made up (research R3) (verified: `uv pip compile --generate-hashes` for Python 3.13; `pip install --require-hashes` works)
- [X] T004 [P] Create `deny.toml` at the repository root for advisories, licences (MIT, Apache-2.0, BSD-3-Clause, Unicode-3.0 and `AGPL-3.0-only`), bans and sources (crates.io only), and confirm `cargo deny check` passes on the current workspace (plan P4) (verified: `cargo deny check` passes with 0.19.9 and with CI's 0.22.3; `Zlib` allowed for `foldhash`, and `blessing` and `WTFPL` only for `sqlcipher-src`)
- [X] T005 Create `crates/kafkade-crypt/allowed-dependencies.txt` listing the normal dependencies from T002 and their own dependencies, and `scripts/check-crypt-deps.sh` comparing it with the dependency names from `cargo tree -p kafkade-crypt -e normal --target all --prefix none`, so the list is the same on every host, and failing on any difference (research R7, SC-006, plan revision 6) (verified: `scripts/check-crypt-deps.sh` passes; the list uses `--target all`, so it is the same on every host)

---

## Phase 2: Foundational

**Purpose**: The pieces every story uses. No story can start before these.

- [X] T006 [P] Define `CryptError` and `CodeError` in `crates/kafkade-crypt/src/error.rs` exactly as in [contracts/crypt.md](contracts/crypt.md#errors): no variant carries data, `Display` is a short fixed sentence, `#[non_exhaustive]` on `CryptError` (FR-005) (verified: no variant carries data; adds `LimitReached` (plan revision 16))
- [X] T007 [P] Implement the one random source in `crates/kafkade-crypt/src/random.rs`: `fill(&mut [u8]) -> Result<(), CryptError>` through `getrandom`, returning `RandomUnavailable` on failure. Under `#[cfg(test)]` only, a way to replace it with fixed bytes in draw order (research R4, FR-003, FR-008). Unit test: a failing source stops the draw (verified: unit tests `a_failing_source_stops_the_draw` and `the_system_source_fills_the_buffer`; the fixed source is per thread)
- [X] T008 [P] Implement `AppId` in `crates/kafkade-crypt/src/app_id.rs`, following `data-model.md` Values › App id, with `InvalidAppId` on refusal (verified: `app_id` vectors pass)
- [X] T009 Implement the format's `derive` function and its labels in `crates/kafkade-crypt/src/derive.rs` ([common rules](../../docs/vault-format.md#common-rules)): HKDF-SHA256 with `info = lp(label) ‖ lp(app_id) ‖ extra`, 32 bytes out, crate-private (FR-001) (verified: `derive_matches_every_vector`)
- [X] T010 Write the Python program's skeleton in `vectors/crypt/make.py`: its own `lp`, `derive` (HKDF from RFC 5869 over `hmac`/`hashlib`), Crockford base32 and JSON output in the shape of [contracts/vectors.md](contracts/vectors.md#shape-of-one-case); `--check FILE` re-reads and confirms every case. Add the `derive` and `app_id` groups (two app ids that must give different keys; the app id refusals) (verified: `make.py --check vectors/crypt/v0.json`: 144 of 144 cases confirmed)
- [X] T011 Generate `vectors/crypt/v0.json` with `make.py`. Write `crates/kafkade-crypt/tests/vectors.rs` with a loader for the file and the `app_id` checks through the public `AppId::new`. Because `derive` is crate-private, check the `derive` group from a `#[cfg(test)]` unit test in `crates/kafkade-crypt/src/derive.rs` that reads the same file (verified: `every_vector_agrees` and `derive_matches_every_vector` pass)
- [X] T012 Re-export the public interface from [contracts/crypt.md](contracts/crypt.md) in `crates/kafkade-crypt/src/lib.rs`, with the types not yet built returning `todo!()`, and crate documentation saying what the package does, that it has no file, network or clock access, and that its random source is the system's (verified: `cargo doc`-style crate docs; the public interface matches contracts/crypt.md, with `VaultKey::from_bytes`, `VaultKey::expose` and `LimitReached` added (plan revision 16))

**Checkpoint**: `cargo build --locked`, `cargo clippy --locked --all-targets -- -D warnings` and
`make.py --check vectors/crypt/v0.json` pass, and the `derive` and `app_id` vectors pass in Rust.

---

## Phase 3: User Story 3 - Any app checks its database key (Priority: P1) 🎯 MVP

**Goal**: Standard and Protected apps get a database key and a key check that tells "matches", "doesn't match",
"unreadable" and "unsupported" apart, with no result meaning "new library".

**Independent Test**: The `database_key` and `key_check` vectors pass in both programs.

### Tests for User Story 3

- [X] T013 [P] [US3] Add the `database_key` and `key_check` groups to `vectors/crypt/make.py` (valid cases and every refusal listed in [contracts/vectors.md](contracts/vectors.md#groups)), regenerate `vectors/crypt/v0.json`, and add their checks to `crates/kafkade-crypt/tests/vectors.rs`. They must fail (verified: the groups failed before T014 and T015 existed)

### Implementation for User Story 3

- [X] T014 [US3] Implement `LibraryId`, `DatabaseKey` and `VaultKey` in `crates/kafkade-crypt/src/keys.rs`, following `data-model.md` Values › Library id, Database key and Vault key: random generation through `random.rs`, wiping on drop, `Debug` printing `[redacted]`, `DatabaseKey::expose`, and `VaultKey::database_key` with `key_version` 1 (FR-010, FR-011) (verified: `database_key` vectors pass; secret types aren't `Copy`, wipe on drop and print `[redacted]`)
- [X] T015 [US3] Implement `KeyCheck` and `KeyCheckResult` in `crates/kafkade-crypt/src/key_check.rs`, following `data-model.md` Values › Key check and its results table ([local library](../../docs/vault-format.md#local-library)): new random salt, constant-time comparison, `Unreadable` for a wrong marker, then `Unsupported` for a newer version byte even if the rest is short, then `Unreadable` for any other malformed key check (FR-022, plan revision 10) (verified: every `key_check` vector, including version 1 when short)
- [X] T016 [US3] Add a unit test in `crates/kafkade-crypt/src/key_check.rs` that reproduces the valid `key_check` vectors byte for byte with the `#[cfg(test)]` fixed random source (verified: `key_checks_are_made_byte_for_byte`)

**Checkpoint**: User Story 3's vectors pass. kora and rook have everything this spec gives them.

---

## Phase 4: User Story 2 - A person types or scans a recovery code (Priority: P1)

**Goal**: Codes are made, shown, typed back with the format's leniency, read from QR text exactly, and each of the
four results is reported.

**Independent Test**: The `recovery_code` vectors pass in both programs, and the typo test passes.

### Tests for User Story 2

- [X] T017 [P] [US2] Add the `recovery_code` group to `vectors/crypt/make.py`: fixed secrets, their display and QR forms, the typed variants, and C1 (fixed one-character errors and swaps that the check catches), C2, C3 and C9; regenerate `vectors/crypt/v0.json` and add the checks to `crates/kafkade-crypt/tests/vectors.rs`. They must fail (verified: C1 to C3 and C9 cases; C1 uses examples the check catches, not first-character mistakes (plan revision 16))
- [X] T018 [P] [US2] Write the typo test in `crates/kafkade-crypt/tests/properties.rs`: over at least 1,000,000 distinct mistakes, each tried once (every substitution that changes a symbol and every swap of two different neighbours, on fresh random codes), fewer than 10 pass the check (SC-004, plan revisions 7 and 18) (verified: `the_typo_check_catches_almost_every_real_mistake`, 1,000,000 mistakes)

### Implementation for User Story 2

- [X] T019 [US2] Implement `RecoveryCode` and its reading in `crates/kafkade-crypt/src/recovery_code.rs`, following `data-model.md` Values › Recovery code and [the code](../../docs/vault-format.md#the-code) and [recovery QR code](../../docs/vault-format.md#recovery-qr-code): Crockford base32 highest bits first, the 20-bit check, six groups of five, typed reading (ignore spaces and dashes, any case, `O`→`0`, `I`/`L`→`1`, refuse `U`), exact QR reading, and the results in the order the format's table gives them (FR-020). The secret wipes on drop and `Debug` prints `[redacted]` (verified: every `recovery_code` vector)
- [X] T020 [US2] Add a unit test in `crates/kafkade-crypt/src/recovery_code.rs` reproducing the generated codes in the vectors with the fixed random source (verified: `recovery_codes_are_made_byte_for_byte`)

**Checkpoint**: User Story 2's vectors and the typo test pass.

---

## Phase 5: User Story 1 - A Protected app creates a vault and unlocks it with a password (Priority: P1)

**Goal**: A Protected app creates a vault with its key header, and unlocks it with the password or the code only
after every check passes.

**Independent Test**: The `key_header` and `recovery_unlock` vectors pass in both programs.

### Tests for User Story 1

- [X] T021 [P] [US1] Add the `key_header` and `recovery_unlock` groups to `vectors/crypt/make.py`: headers created from fixed inputs (lowest settings, `p` = 4, a password with two Unicode forms), both forms, `mac`, the database key, and the refusals K1 to K4, K6, K10, another app's header, a changed `mac`, C4 and C8, using argon2-cffi's `hash_secret_raw` for Argon2id and PyNaCl for XChaCha20-Poly1305; regenerate `vectors/crypt/v0.json` and add the checks to `crates/kafkade-crypt/tests/vectors.rs`. They must fail (verified: 5 created headers, 19 password unlocks and 9 code unlocks, both programs)
- [X] T022 [P] [US1] Write the timing test in its own file, `crates/kafkade-crypt/tests/timing.rs`: refusing settings just outside each limit is at least 100 times faster than the median of three unlocks at the lowest settings (SC-003, plan revision 12) (verified: `bad_settings_and_changed_slots_are_refused_before_any_hashing`, also K3 (plan revision 16); fails if the hash check is removed)

### Implementation for User Story 1

- [X] T023 [US1] Implement `Password`, `NewPassword` and `HashingSettings` in `crates/kafkade-crypt/src/password.rs`, following `data-model.md` Values › Password and Hashing settings: NFC then UTF-8, the length rules, the limits checked before any work, and `HashingSettings::DEFAULT` at the lowest limits (plan P3; FR-015, FR-019) (verified: `passwords` and `settings` vectors, including NFC boundaries)
- [X] T024 [US1] Implement reading a key header in `crates/kafkade-crypt/src/key_header.rs`: `KeyHeader::read` and `read_from_cloud`, in the order of `data-model.md` "Reading a key header" steps 1 to 5, with `Unreadable`, `Unsupported`, `NotThisApp` and `PasswordInCloudForm` (FR-006, FR-007, FR-018) (verified: every `read` vector, including K6, K10 when short, policy 1 and `present` 2)
- [X] T025 [US1] Implement unlocking in `crates/kafkade-crypt/src/key_header.rs`: `unlock_with_password` and `unlock_with_code`, following `data-model.md` "Reading a key header" step 5a (`NeedsCompleteHeader` for a recovery-only header, before any hashing), steps 6 to 9 and [the key header](../../docs/vault-format.md#protected-the-key-header): limits and slot hash before Argon2id, the slot's associated data, `mac` checked before the vault key is returned, and one `UnlockFailed` for every password failure (FR-012 to FR-014, FR-021) (verified: K1 to K4, recovery-only and `mac` vectors; removing the `mac` check fails the tests)
- [X] T026 [US1] Implement `create_vault` and `NewVault` in `crates/kafkade-crypt/src/key_header.rs`: new vault key, library id, recovery code, both slots made at revision 1, random commit, zero parent, `created_ms` from the caller, the complete form, and `recovery_only` with the same `mac` (FR-012, FR-018) (verified: `vaults_are_created_byte_for_byte`)
- [X] T027 [US1] Add a unit test in `crates/kafkade-crypt/src/key_header.rs` reproducing the created headers in the vectors byte for byte with the fixed random source (verified: `vaults_are_created_byte_for_byte`)

**Checkpoint**: User Story 1's vectors and the timing test pass. ldgr has everything this spec gives it, apart from
changes.

---

## Phase 6: User Story 4 - A Protected app changes the password or the code (Priority: P2)

**Goal**: A new password or code replaces only its slot, with the revision rules, and old or stale headers are
refused.

**Independent Test**: The `header_changes` vectors pass in both programs.

### Tests for User Story 4

- [X] T028 [P] [US4] Add the `header_changes` group to `vectors/crypt/make.py`: a chain with a new password then a new code from fixed randomness, K5 (older revision; same revision, another commit), K9, and a new code from the recovery-only form; regenerate `vectors/crypt/v0.json` and add the checks to `crates/kafkade-crypt/tests/vectors.rs`. They must fail (verified: `header_changes` vectors)

### Implementation for User Story 4

- [X] T029 [US4] Implement `with_new_password` and `with_new_code` in `crates/kafkade-crypt/src/key_header.rs`, following `data-model.md` "How a key header changes" and [changing them, Protected](../../docs/vault-format.md#changing-them-protected): check the vault key against `mac` first, raise the revision, new commit, parent set to the old commit, `made_at` for the new slot only, `created_ms` from `changed_ms` (plan Q1), and `NeedsCompleteHeader` for a new code from the recovery-only form (FR-016) (verified: `header_changes_are_made_byte_for_byte`; a wrong vault key gives `UnlockFailed` and draws nothing)
- [X] T030 [US4] Implement `Remembered`, `check_not_older` and `check_builds_on` in `crates/kafkade-crypt/src/key_header.rs`, following `data-model.md` Values › Remembered position, with `RolledBack` and `NotCurrent` (FR-017) (verified: K5 and K9 vectors)

**Checkpoint**: User Story 4's vectors pass.

---

## Phase 7: User Story 5 - The vectors prove the format (Priority: P1)

**Goal**: Every in-scope refusal row has a case, both programs agree on all of them, and CI requires it.

**Independent Test**: The Vectors CI job passes, and a one-byte change to any case fails both programs.

- [X] T031 [US5] Review `vectors/crypt/v0.json` against [contracts/vectors.md](contracts/vectors.md#groups) and the format's [refusal tables](../../docs/vault-format.md#records-that-must-be-refused) rows K1 to K6, K9, K10, C1 to C4, C8 and C9, and add any missing case to `vectors/crypt/make.py` (FR-023) (verified: rows K1 to K6, K9, K10, C1 to C4, C8 and C9 each have a case (`covers` in v0.json))
- [X] T032 [US5] Add a test in `crates/kafkade-crypt/tests/vectors.rs` that changes, in turn, each byte of every valid key header (both forms) and key check and expects a refusal or, for a key check, "doesn't match", so a broken check can't pass silently (quickstart step 5, plan revision 8) (verified: `changing_any_byte_is_refused`, over 10 headers and the key check)
- [X] T033 [US5] Add a `vectors` job to `.github/workflows/ci.yml`: set up Python 3.13, `pip install --require-hashes -r vectors/requirements.txt`, regenerate the file and fail on any difference, then `make.py --check vectors/crypt/v0.json`; add it to **CI Pass**'s `needs` without renaming that job (FR-024) (verified: `actionlint` passes; the job regenerates, diffs and checks. Python 3.13 comes as a pinned build checked by SHA-256, because this repository allows only `actions/checkout`; the first version used `actions/setup-python` and GitHub refused the workflow, plan revision 19)

**Checkpoint**: Both programs agree on every case, in CI.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: The whole package's guarantees, the checks, and the documentation.

- [X] T034 [P] Write the secrecy test in `crates/kafkade-crypt/tests/properties.rs`: for every error any test can produce, and the `Debug` output of every secret type, no text contains any byte (as hex or text) of the key, password or code used (SC-005, FR-005) (verified: `nothing_secret_appears_in_errors_or_debug_text`)
- [X] T035 [P] Write the end-to-end test in `crates/kafkade-crypt/tests/lifecycle.rs`: create a vault, unlock with the password, unlock with the code, change the password, change the code, then check the database key against a new key check, with made-up data (SC-008) (verified: `a_protected_vault_lives_its_whole_life`)
- [X] T036 Add to the Rust job in `.github/workflows/ci.yml`: `rustup target add wasm32-unknown-unknown` and `cargo check --locked -p kafkade-crypt --target wasm32-unknown-unknown --features wasm-js` (research R6, plan revision 6), and raise the job's timeout to 30 minutes (plan revision 15), `scripts/check-crypt-deps.sh` (R7), and a search of `crates/kafkade-crypt/src` for `std::fs`, `std::net`, `std::env`, `std::process`, `std::time` and `println!` that fails on any match (FR-009, SC-006) (verified: `actionlint` passes; each step passes locally)
- [X] T037 Add a `dependencies` job to `.github/workflows/ci.yml` running a pinned `cargo deny check`, and add it to **CI Pass**'s `needs` (plan P4) (verified: pinned 0.22.3 by SHA-256, like Node; `cargo deny check` passes with it locally)
- [X] T038 Review `crates/kafkade-crypt` for FR-002, FR-004, FR-008 and FR-026: no app names (search for the eight, case-insensitive), constant-time comparisons through `subtle` or `hmac` verification, every secret type wiping on drop, the fixed random source only under `#[cfg(test)]`, and nothing outside spec D1's scope. Record the result in [plan.md](plan.md#verification) (verified: no app names in the crate or vectors; comparisons use `subtle` or `hmac`'s `verify_slice`; the fixed source only under `cfg(test)`; nothing outside D1)
- [X] T039 [P] Update `docs/conventions.md` (layout: `crates/kafkade-crypt/` and `vectors/` now exist), `README.md` if it lists the crates, and `AGENTS.md`'s Checks section with the new Python and dependency checks (verified: README, AGENTS.md and docs/conventions.md updated; markdown lint passes)
- [X] T040 [P] Add an Unreleased "Added" entry to `CHANGELOG.md` for `kafkade-crypt`'s keys: what it does, that it isn't released alone (spec D3), and that its formats are version 0, for test data only (verified: two Unreleased Added entries)
- [X] T041 Run every command in [quickstart.md](quickstart.md), plus `cargo test --locked --features sqlcipher-tests`, `cargo +1.91 check --locked`, `npm run lint:markdown` and `npm run check:affected`, and fill each FR and SC row of the plan's [Verification](plan.md#verification) table with the command, result and evidence. FR-025 stays Pending until the joint release (verified: every row filled; FR-025 and SC-007 wait for the joint release and the pull request's CI run)
- [x] T042 Maintainer: review, commit and open the pull request; confirm the Rust, Vectors and Dependencies jobs ran and **CI Pass** waited for them (SC-007). No release: `kafkade-crypt` ships with `kafkade-store`'s safe opening (spec D3) (verified: #18 merged with **CI Pass** succeeding; released in `v0.2.0` with safe opening, 2026-12-27)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: no dependencies.
- **Foundational (Phase 2)**: needs Setup. Blocks every story.
- **User Story 3 (Phase 3)**: needs Foundational. Gives the key types every later story uses.
- **User Story 2 (Phase 4)**: needs Foundational. Can run beside User Story 3, except T014's types if it uses them.
- **User Story 1 (Phase 5)**: needs User Stories 3 and 2 (keys and the recovery code).
- **User Story 4 (Phase 6)**: needs User Story 1.
- **User Story 5 (Phase 7)**: needs every story's vector group.
- **Polish (Phase 8)**: needs the stories it tests. T034 and T035 need User Story 4; T036 and T037 need only Setup.

### Within Each Story

- Python cases and the Rust checks first; they must fail.
- Types before the functions that use them.
- The byte-for-byte reproduction test last, once the fixed random source can drive the code.

## Parallel Example: after Foundational

```text
T013 [US3] key_check and database_key vectors   (vectors/crypt/make.py, tests/vectors.rs)
T018 [US2] typo test                            (tests/properties.rs)
T036       web build and dependency checks      (.github/workflows/ci.yml)
```

`vectors/crypt/make.py`, `vectors/crypt/v0.json` and `tests/vectors.rs` are shared by every story's test task, so
those tasks run one after another, never together.

## Implementation Strategy

### MVP: User Story 3

Setup, Foundational and User Story 3 give every Standard app its database key and key check, proven by vectors from
two programs. That alone is everything kora and rook need from this spec.

### Then, in order

1. User Story 2: the recovery code.
2. User Story 1: the Protected key header, for ldgr.
3. User Story 4: changing the password or the code.
4. User Story 5 and the polish: the full proof, the CI jobs and the documentation.

Each step ends with all tests passing and the plan's verification rows filled for what it delivered.
