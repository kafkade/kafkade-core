# Feature Specification: Keys in kafkade-crypt for Phase 1

**Feature Branch**: `004-crypt-keys` (a name only; the maintainer creates branches)

**Created**: 2026-12-26

**Status**: Released in `v0.2.0` on 2026-12-27

**Input**: User description: "After (1) is done start with Phase 1's first spec, kafkade-crypt."

Nothing here is built. A requirement that rests on a decision names it, such as (D1). The
[vault format](../../docs/vault-format.md) is the contract: this spec links to it and doesn't
restate its byte layouts. Where the two disagree, the vault format wins and this spec is wrong.

Words used here:

- **`kafkade-crypt`**: the shared Rust package for keys and encryption. It has no file, network or
  platform access ([design](../../docs/design.md#rust-packages)).
- **Standard** and **Protected**: the two [key policies](../../docs/design.md#two-key-policies).
  Standard apps (kora, rook, fond, toku, brega, kento) keep a random key on the device. Protected
  apps (ldgr, and pildora later) unlock with a password or the recovery code.
- **Vault key**: Protected only. The secret that the password or the recovery code unlocks, and
  that every other key in the library comes from.
- **Database key**: the key that encrypts the library on the device.
- **Key header**: Protected only. The small record that holds the vault key, wrapped once for the
  password and once for the recovery code ([key header](../../docs/vault-format.md#protected-the-key-header)).
- **Recovery code**: 30 characters with a typo check ([the code](../../docs/vault-format.md#the-code)).
- **Key check**: a small hint saved beside the database, to tell a wrong key from a damaged file
  ([local library](../../docs/vault-format.md#local-library)).
- **Test vector**: a fixed input with the exact output or refusal expected, which every
  implementation must agree on.

## User Scenarios & Testing *(mandatory)*

The "people" here are the apps that call the package, and through them the person using the app.

### User Story 1 - A Protected app creates a vault and unlocks it with a password (Priority: P1)

ldgr makes a new library. `kafkade-crypt` makes the vault key, the library id, the recovery code
and the key header with both slots. Later the person types the password, and the package checks
everything before handing back the keys.

**Why this priority**: ldgr is the pilot for the Protected policy, and Phase 1 can't encrypt it
through shared code without this. ldgr creates its recovery key together with the vault
([roadmap](../../docs/roadmap.md#phase-1-storage-and-keys)).

**Independent Test**: With made-up passwords, create a header, unlock it, and compare every byte
with the test vectors.

**Acceptance Scenarios**:

1. **Given** a new password that meets the rules, **When** an app creates a vault, **Then** it gets
   a new vault key, library id, recovery code and complete key header, and the database key derived
   from the vault key.
2. **Given** that header and the right password, **When** the app unlocks, **Then** it gets the
   same vault key and database key back.
3. **Given** a wrong password, a changed slot, or a changed `mac`, **When** the app unlocks,
   **Then** each gives the same single error, and no key is returned (K2, K3).
4. **Given** password-hashing settings outside the limits, **When** the app unlocks, **Then** it is
   refused before any hashing starts (K1).
5. **Given** a slot from another library, or with a changed `made_at`, **When** the app unlocks,
   **Then** it gets the same single error (K4).
6. **Given** a header with a newer `KHDR` version, **When** the app reads it, **Then** it is
   reported as unsupported, never as damaged (K10).
7. **Given** a new password shorter than 12 characters, **When** the app creates a vault or sets a
   new password, **Then** it is refused before anything is made.

---

### User Story 2 - A person types or scans a recovery code (Priority: P1)

The package makes recovery codes and reads them back, forgiving the typing mistakes the format
allows and catching most others. In a Protected library, the code opens the recovery slot.

**Why this priority**: Every app uses one code format. A Protected library is lost without it, and
ldgr needs it from the first day.

**Independent Test**: Run the code vectors, including fixed typing errors, through both
implementations.

**Acceptance Scenarios**:

1. **Given** a new code, **When** it is shown, **Then** it has 30 characters in six groups, from the
   allowed alphabet.
2. **Given** that code typed in small letters, with or without spaces and dashes, and with `O`, `I`
   or `L` in place of `0` or `1`, **When** it is read, **Then** it is accepted.
3. **Given** one wrong character, or two neighbours swapped, **When** it is read, **Then** the
   result is "typing error" (C1).
4. **Given** the wrong length or a `U`, **When** it is read, **Then** the result is "check the
   code" (C2).
5. **Given** a code with version 1, 2 or 3, **When** it is read, **Then** the result is "needs a
   newer version of the app" (C3).
6. **Given** a correct code from another app or library, or an older code after a new one was
   made, **When** it is used on a Protected header, **Then** the result is "doesn't open this
   library", and no key is returned (C4, C8).
7. **Given** the text of a recovery QR code, **When** it is read, **Then** only the exact
   `KAFKADE:R:` form is accepted, with none of the leniency for typing (C9).

---

### User Story 3 - Any app checks its database key (Priority: P1)

Every app, Standard or Protected, gets a database key and a key check. When a library doesn't open,
the key check helps the app say whether the key is probably wrong or the file is probably damaged.

**Why this priority**: All three pilots (kora, rook and ldgr) need a database key, and the key check
is the shared safeguard against replacing a library because of a misleading failure.

**Independent Test**: Make a key check from a made-up key, then compare it with the right key, a
wrong key and damaged bytes.

**Acceptance Scenarios**:

1. **Given** a Standard app, **When** it asks for a new database key, **Then** it gets 32 bytes from
   the system's secure random source.
2. **Given** a database key, **When** the app makes a key check, **Then** it gets the exact bytes the
   format describes, with a new random salt.
3. **Given** a key check and the same key, **When** they are compared, **Then** the result is
   "matches". With any other key it is "doesn't match". With bytes that aren't a key check, it is
   "unreadable".
4. **Given** any result, **When** the app reads it, **Then** nothing in the package suggests
   creating, resetting or replacing a library.

---

### User Story 4 - A Protected app changes the password or the code (Priority: P2)

A person sets a new password or makes a new recovery code. The package builds the new header with
only that slot replaced, and refuses headers that are older than one the device has already seen.

**Why this priority**: People need to change a password that may have leaked. It can follow the
first release, because nobody holds real data yet.

**Independent Test**: Build a chain of headers from vectors, and check every rule about revisions
and commits.

**Acceptance Scenarios**:

1. **Given** a current header, **When** the password changes, **Then** the new header has the
   revision raised by one, a new random commit, the old commit as parent, a new password slot, and
   the same recovery slot and vault key.
2. **Given** a current header, **When** a new code is made, **Then** only the recovery slot changes,
   and the old code no longer opens the new header (C8).
3. **Given** the highest revision and commit this device remembers, **When** it reads an older
   header, or the same revision with another commit, **Then** it is refused as rolled back (K5).
4. **Given** a change built on a commit that is no longer current, **When** it is checked against
   the current header, **Then** it is refused, and the current one stays (K9).
5. **Given** a complete header, **When** the app asks for the form that may go to the cloud,
   **Then** it gets the recovery-only form, which has the same `mac` and never the password slot's
   contents. A recovery-only form that carries those contents is refused (K6).

---

### User Story 5 - The vectors prove the format (Priority: P1)

The package's output is checked against test vectors made by one program and checked by another
that shares no code with it.

**Why this priority**: The format promises it ([records that must be refused](../../docs/vault-format.md#records-that-must-be-refused)),
and it is how a mistake in shared code is caught before it reaches seven apps.

**Independent Test**: Run the second program against the vectors in CI.

**Acceptance Scenarios**:

1. **Given** the vectors, **When** both programs run, **Then** they agree on every valid vector and
   every refusal.
2. **Given** a vector that is changed by one byte, **When** both programs run, **Then** both report
   the expected refusal, or the vector fails.

### Edge Cases

- **The system's random source fails.** Everything stops with an error. Nothing is made with weaker
  randomness.
- **A password with letters that have more than one Unicode form.** It is normalized first, so the
  same password typed on another device unlocks the same header.
- **A password over 1,024 bytes.** Refused before any work.
- **A header from another app, or with Standard's policy number.** Refused before any password
  hashing.
- **Very slow hashing settings inside the limits.** Allowed. The upper limits keep a hostile header
  from exhausting the phone.
- **A key held in memory after use.** Wiped as soon as the package no longer needs it.
- **A device that joined with the code.** It has only the recovery-only header, can't unlock with a
  password, and may set a new password but not a new code (User Story 4 builds on this).

## Requirements *(mandatory)*

### Functional Requirements

#### Shared rules

- **FR-001**: Every key derivation MUST use the format's single
  [`derive` function](../../docs/vault-format.md#common-rules), always including the app's id.
- **FR-002**: The package MUST take the app's id from the app and check its form. It MUST contain no
  list of apps, no app names and no app policy.
- **FR-003**: All randomness MUST come from the system's secure source. If it fails, the operation
  MUST stop.
- **FR-004**: Secrets and tags MUST be compared in constant time. Keys MUST be wiped from memory
  after use.
- **FR-005**: No error, debug output or log MUST contain a key, password, code, slot contents or
  library content.
- **FR-006**: Every reader MUST account for every byte: it refuses extra bytes, unknown flags and
  lengths that don't add up.
- **FR-007**: A newer version of any format MUST be reported as unsupported, never as damage. Until
  [Phase 4](../../docs/roadmap.md#phase-4-fix-the-format-then-real-data), the version written is 0.
- **FR-008**: Any way to choose a nonce or a salt MUST exist only for making test vectors, and MUST
  NOT be reachable by an app.
- **FR-009**: The package MUST have no file, network or platform access, and MUST also build for the
  web ([design](../../docs/design.md#rust-packages)).

#### Keys and the key header

- **FR-010**: The package MUST make library ids, Standard database keys and Protected vault keys
  from random bytes of the format's sizes.
- **FR-011**: In a Protected library, the package MUST derive the database key from the vault key as
  the format describes ([keys](../../docs/vault-format.md#keys)).
- **FR-012**: The package MUST create, read and unlock the Protected key header with its password and
  recovery slots, exactly as the format describes.
- **FR-013**: Before any password hashing, it MUST check the version, policy, app, `key_version`,
  slot hash and the hashing limits (K1).
- **FR-014**: A wrong password, a changed slot, a changed hash and a bad `mac` MUST give one error
  that can't be told apart (K2 to K4). The vault key MUST NOT be returned until `mac` is checked.
- **FR-015**: Passwords MUST be normalized as the format says, refused over 1,024 bytes, and, when
  new, refused under 12 characters. An app may ask for more.
- **FR-016**: The package MUST build a new header for a new password or a new code, replacing only
  that slot, with the revision, commit and parent rules of the format
  ([changing them](../../docs/vault-format.md#changing-them-protected)).
- **FR-017**: Given the revision and commit a device remembers, the package MUST refuse an older
  header, the same revision with another commit, and a change built on a commit that isn't current
  (K5, K9). Saving what the device remembers is the app's job.
- **FR-018**: The package MUST produce the recovery-only form of a header, and refuse one that
  carries the password slot's contents (K6).
- **FR-019**: The password-hashing limits MUST be those in the format. Their lower limits stay
  provisional until measured, as decided in D2.

#### Recovery code

- **FR-020**: The package MUST make recovery codes, and read typed codes and recovery QR text, as the
  format describes, with each of its four results ([the code](../../docs/vault-format.md#the-code)).
- **FR-021**: In a Protected library, the recovery code MUST open the recovery slot, and an older
  code MUST NOT open a header made after it (C4, C8).

#### Key check

- **FR-022**: The package MUST make a key check and compare it with a key, with the results
  "matches", "doesn't match" and "unreadable". It MUST NOT offer any result that means creating,
  resetting or replacing a library.

#### Proof and release

- **FR-023**: Every key, header form, code and key check in scope MUST have valid test vectors, and
  every in-scope refusal row (K1 to K6, K9, K10 for the key header, C1 to C4, C8 and C9) at least
  one vector with the exact result expected.
- **FR-024**: The vectors MUST be made by one program and checked by a second one that shares no code
  with it. Both MUST run in CI, and **CI Pass** MUST require them.
- **FR-025**: The package MUST be released as decided in D3, with an entry in
  [`security/affected.json`](../../security/affected.json) and in the changelog.
- **FR-026**: The scope MUST be as decided in D1. Anything outside it in the format MUST NOT be
  half built.

### Key Entities

- **Library id**: 16 random bytes that name a library for its whole life.
- **Vault key**: Protected only. 32 random bytes, unlocked by the password or the code.
- **Database key**: 32 bytes. Random in Standard; derived from the vault key in Protected.
- **Key header**: Protected only. Its version, policy, app, library, revision and commits, the two
  slots and a `mac`. It comes in a complete form and a recovery-only form.
- **Recovery code**: a version, 128 random bits and a 20-bit check, shown as 30 characters.
- **Key check**: a marker, version, random salt and a value derived from the database key.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Both programs agree on 100% of the vectors, and every in-scope refusal row has at least
  one.
- **SC-002**: For a wrong password, a changed slot, a changed hash and a bad `mac`, the error the app
  receives is identical in every case.
- **SC-003**: Hashing settings outside the limits are refused before any hashing starts, measured as
  at least 100 times faster than an unlock at the lowest allowed settings.
- **SC-004**: Over at least 1,000,000 randomly chosen single-character mistakes and neighbour swaps,
  fewer than 1 in 100,000 pass the typo check, and every fixed C1 vector is caught.
- **SC-005**: No error or debug text from any test contains any byte of the key, password or code
  used in it, checked automatically.
- **SC-006**: The package builds for the web, and its full dependency list contains nothing that
  reads files, opens connections or calls platform services.
- **SC-007**: All acceptance scenarios in User Stories 1 to 5 pass in CI, under **CI Pass**.
- **SC-008**: One end-to-end test, with made-up data, creates a Protected vault, unlocks it with the
  password, recovers it with the code, changes the password and then the code, and checks the
  database key against its key check, using only this package.

## Assumptions

- No app holds real data ([roadmap](../../docs/roadmap.md)), and the format stays at version 0 for
  test data only until Phase 4.
- The safe opening of an encrypted database belongs to `kafkade-store`, in its own spec. It takes
  the database key from this package as bytes.
- Saving keys and headers in the Keychain, Face ID, and what the app remembers belong to the
  `KafkadeKeychain` Swift module and the apps.
- The package uses reviewed, widely used implementations of each algorithm. It invents no
  cryptography and no combination of algorithms.
- ldgr's adoption waits for the maintainer to approve ldgr's reopened decisions in ldgr. rook's does
  too. kora approved its own on 2026-12-26.
- The package follows the repository's Rust checks, including the oldest supported Rust version.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys) ("Build `kafkade-crypt`"), whose exit is
  that all seven active apps encrypt by default through the shared code and pass the shared checks.
- **Issue**: None yet
- **Related ADRs**: None in this repository. The format's decisions
  [D2, D5, D6 and D7](../../docs/vault-format.md#decisions); [design](../../docs/design.md); kora
  ADR-016, fond ADR-027, toku ADR-020 and kento ADR-036, each adopting the shared format.

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-26 against each app's main branch.

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-crypt | Doesn't exist. The only Rust package is `kafkade-store`, with its migration runner | `Cargo.toml`, `crates/` |
| ldgr | Has its own keys, password hashing (Argon2id), key wrapping (AES-GCM, HKDF) and recovery kit, under its proposed ADR-013 | ldgr `crates/ldgr-core/src/crypto/` |
| kora | A prototype of its own record and key design (XChaCha20-Poly1305, HKDF, age), now replaced by the shared format in kora ADR-016 | kora `crates/kora-trust-lab/` |
| rook | A random database key on the device | rook `crates/rook-db`, its Swift app |
| Vectors | None exist yet for the shared format | [Vault format](../../docs/vault-format.md#review-and-approval) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: New formats from the vault format, all at version 0: the key
  header (`KHDR`), the key check (`KCHK`) and the recovery code. No app writes them until it adopts
  the package. No real data exists, so nothing migrates.
- **Encryption, keys, and secrets**: This package is the encryption and key code. It never falls back
  to plaintext, never returns a key before every check passes, and wipes keys after use. It stores
  nothing itself.
- **Interruption and recovery**: The package saves nothing, so an interruption leaves nothing half
  done. The order of saving a new header is the app's and the Keychain module's, following the
  format.
- **Privacy**: No telemetry. Errors name what went wrong, never keys, passwords, codes or content.

## Out of scope

As decided in D1:

- Sealed records and their bodies: header, batch, stream head, file chunk and snapshot. They belong to
  sync in Phase 3.
- Standard recovery: the age post-quantum identity and recipient, record `r`, and changing a Standard
  key. Also Phase 3, because a Standard code is made when sync is turned on.
- The Standard key item (`KKEY`), the device QR code and the pointer (`KPTR`).
- Backups (Phase 2) and deletion.
- Safe opening of the database (`kafkade-store`), the Keychain, Face ID and all Swift code.
- Drawing QR codes, and any screen or wording.
- Adopting the package in any app.

## Decisions

### D1: What this first spec covers

- **Options**:
  - **A: what Phase 1 needs.** Derivation, keys, the Protected key header, the recovery code and the
    key check. Sealed records and Standard recovery wait for sync in Phase 3.
  - **B: all of `kafkade-crypt` at once.** Also sealed records and their bodies, the Standard key
    item, Standard recovery with age, key changes and the device QR code. One spec, but about three
    times the work and review, and much of it unused until Phase 3.
  - **C: A, plus the sealed record itself** (sealing and opening, without the sync bodies), so its
    vectors exist early.
- **Recommendation**: **A**. Phase 1 can ship sooner, and each part is built when an app first needs
  it, with that phase's review. Nothing in A blocks B later, because the format is already fixed for
  both.
- **Status**: Decided by the maintainer on 2026-12-26: **A. Cover Phase 1 for now**

### D2: The provisional password-hashing limits

The format's lower limits for Argon2id are provisional until measured on the slowest supported
iPhone.

- **Options**:
  - **A: measure in this spec.** Needs that iPhone and a test app; the spec can't finish without it.
  - **B: build with the provisional limits, and measure during ldgr's pilot**, before Phase 1's
    "stop and check". A change then is a format change, with your approval.
- **Recommendation**: **B**. The measurement needs an app on a device, which the pilot provides, and
  no real data exists until Phase 4.
- **Status**: Decided by the maintainer on 2026-12-26: **B. Provisional limits now, measured during ldgr's
  pilot**

### D3: When it is released

- **Options**:
  - **A: alone, as soon as it is done**, as the next middle number.
  - **B: together with `kafkade-store`'s safe opening**, as one release that lets a pilot app
    encrypt through shared code.
- **Recommendation**: **B**. Apps need both to adopt the shared storage, and one release means one
  update in each app and one entry in the version check.
- **Status**: Decided by the maintainer on 2026-12-26: **B. Released together with `kafkade-store`'s safe
  opening**, which needs its own spec before that release

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-26 | Decisions | D1 to D3 decided by the maintainer, as recorded above |
| 2026-12-26 | Spec | Accepted by the maintainer, with D1 to D3 as recorded above. Planning and implementation aren't authorized by this |
