# Roadmap

Status: proposal, revised 2026-12-25. Phases have exit criteria, not dates.

## Settled

| Question | Decision |
| --- | --- |
| Real data | None in any app. No migrations |
| Apps | brega, fond, kento, kora, ldgr, rook, toku and umbel now; pildora when its work resumes |
| Repository | One public repository for Rust and Swift; see [conventions](conventions.md) |
| Distribution | GitHub release tags first. Rust also goes on crates.io, from 0.x |
| Licence | AGPL-3.0 everywhere, plus a names policy; see [licensing](licensing.md). Every app moves to it now, fond and toku first (decided 2026-12-26) |
| Encryption at rest | Always on in every app, with no way to turn it off |
| Unencrypted copies | Allowed when the user chooses to back up or share one |
| Backup format | age with a passphrase, in every app |
| Overlapping work | Paused, as listed below |
| Security fixes | As fast as possible |
| Android and Windows | Not now; keep a path open |
| Recovery code | 30 characters with typo detection |
| Standard sync key | Kept out of iCloud Keychain unless the person turns that on. New devices scan or type the recovery code, or scan a QR code from a device already set up |
| How work is run | Spec Kit with the kafkade preset |
| Inside a backup | A restricted tar archive. In ldgr too, only its passphrase opens it |
| Key change in ldgr and pildora | Move to a new library |
| Database migrations | Every app uses the store's own small runner, over SQLite's own version number. No `refinery` |

The [vault format](vault-format.md#decisions) has the details.

## Paused

Since 2026-12-25, these apps have paused **building** the parts that would be
replaced:

| App | Issues |
| --- | --- |
| ldgr | #373 backup, #376 sync envelope, #378 checkpoint, #379 iCloud transport, #380 enrollment |
| toku | #274 transport, #275 iCloud sync, #276 encryption |
| kora | #82 vault, #83 sync, #84 backup, and the shared part of #85 deletion |
| kento | #259 sync |
| fond | #240, signing off the current backup format |

fond and toku paused other development on 2026-12-26 until they adopted `kafkade-store`'s
migration runner ([spec 003](../specs/003-store-migration-runner/spec.md)). Both moved to the
common licence and adopted it from `v0.1.0`, and both pauses were lifted on 2026-12-26.

**Keep going**, because the shared design needs the answers:

- Merge and conflict rules: ldgr#377, fond#195.
- Experiments and evidence: kora#81, kento#258, fond#218.
- Everything that doesn't touch storage, keys, backup or sync.

ldgr#357 stays open: its decisions feed the Protected policy, but its record
format should wait for the shared one.

**Rule until Phase 4 is done:** use only test data you can afford to lose.

## Phase 0: set up and agree the format

- Create this repository, with CI, a security policy, a names policy and protected
  release tags.
- Let the apps use release tags from this repository (rook, kora and brega blocked
  every Git dependency).
- **Build the version check before any app uses a release.** Run it daily across all
  apps, and rehearse a security release with a harmless test package and no public
  advisory. **Done:** see the [version check](../specs/001-version-check/spec.md). The
  rehearsal passed on 2026-12-26.
- Write the format down: sealed record, both key policies, recovery, backup file,
  versions, and the records that must be refused. **Done:** see
  the [vault format](vault-format.md), approved on 2026-12-25.
- Prove three unknowns: `KafkadeKit` types work with both UniFFI and toku's C
  interface; Rust and Swift release together from one tag; every app can use one
  `rusqlite` version. **All three are done**, on 2026-12-26
  ([spec 002](../specs/002-binding-sqlite-proofs/plan.md#results)): the prototype types crossed
  both bindings unchanged, the rehearsal released Rust and Swift from one tag, and all seven
  apps pass on `rusqlite` 0.44. The maintainer kept KafkadeKit's planned shape and chose 0.44
  for the store.
- Get a second-model review of the format. **Done** on 2026-12-25.

**Exit:** the maintainer accepts the format and the changed decisions below, and the rehearsal
reached every active app the same day. **Done** on 2026-12-26: every active app approved its changed
decisions that day. pildora approves its own when its work resumes.

## Phase 1: storage and keys

Storage can't ship without keys: ldgr creates its recovery key together with the
vault, and brega's vault, backup and sync share key material. So this phase covers
the whole life of a key: create, unlock, recover, change and delete.

- Build `kafkade-crypt`, `kafkade-store`, `kafkade-testkit`, `KafkadeKeychain` and
  `KafkadeProtection`. Release them on GitHub: `v0.2.0` carries `kafkade-crypt` and safe opening, and `v0.2.1`
  adds `KafkadeKeychain`, `KafkadeProtection` and `kafkade-testkit`. `v0.2.2` keeps SQLite's temporary storage in
  memory. `v0.3.0` adds inspecting a library, and creates one that appears only once it is migrated. `v0.4.0`
  carries the fixes the three pilot apps needed, `v0.4.1` removes a library under its lease, and `v0.4.2` creates a library with an
  app's first rows.
- Relicense each app before it ships a shared package.
- **Pilot three apps:** kora, which has no vault yet; rook, the simplest; and ldgr,
  to prove the Protected policy.
- **Stop and check.** If any needed special cases, fix the shared design first.
- Then toku, kento, fond, brega and umbel.

An app may keep its own backup or sync code for now, behind a clearly temporary
adapter that a later phase removes.

**Exit:** all eight active apps encrypt by default through the shared code and pass
the shared checks.

## Phase 2: backups and deletion

- Build `kafkade-backup`, and "delete everything on this device".
- Adopt in every active app, and remove the old backup code.

**Exit:** each app can back up, restore on a clean device and wipe itself, and
saves an unencrypted copy only after a warning.

## Phase 3: sync

- Build `kafkade-sync` and `KafkadeCloud`, starting from fond's.
- Prove it in **fond** with two real devices, then toku, kora, kento, brega, ldgr
  and umbel. rook's sync comes later in its own plan.
- Add deletion of the iCloud copy.

**Needs:** Apple Developer enrolment, for real devices and iCloud. kento also
needs its two-device experiment (kento#258). Its signed device list goes, decided on
2026-12-26 (kento ADR-036 D-06), as do brega's device signatures (brega ADR-025 D-09).

**Exit:** seven apps sync through the shared code, each with its own merge rules, and
no temporary adapters remain.

## Phase 4: fix the format, then real data

- Commission an outside review of the shared code and format, and resolve what it
  finds.
- Repeat the security release rehearsal with a real package.
- Fix the format at version 1. From here, changes need a migration.

- Publish the Rust crates on crates.io, if that hasn't happened earlier.
- Check that each app has no known vulnerability in what it ships.

**Exit:** the alphas can hold real data.

## Accepted decisions this reopens

Each needs the maintainer's approval in that app. Every app also changes its licence.

| App | What changes | Approved |
| --- | --- | --- |
| kora | ADR-011 and ADR-012: record format, backup and recovery key, all accepted today. PRODUCT.md and AGENTS.md: OPML is the only plaintext exception | 2026-12-26, kora ADR-016 |
| fond | ADR-025: record layout, padding, hashing, key changes, photo chunks and recovery kit. ADR-024 D-12: backup format and its password hashing | 2026-12-26, fond ADR-027 |
| toku | ADR-016, ADR-017 and ADR-019: opt-in encryption, recovery kit, key check. ADR-012: backups are unencrypted unless a key is set | 2026-12-26, toku ADR-020 |
| brega | ADR-018, ADR-022 and ADR-024: backup format, database key, recovery code, iCloud record layout | 2026-12-26, brega ADR-025 |
| kento | ADR-034: no encryption at rest in the alpha. Spec 001 D1: backups are unencrypted by default | 2026-12-26, kento ADR-036 |
| ldgr | ADR-013, still a proposal: record format, cipher and backup. Its password-wrapped key stays. R-12 and R-17: a backup no longer includes the key header, and only its own passphrase opens it. The registry becomes a simple pointer. ADR-006: licence | 2026-12-26, ldgr ADR-016 |
| rook | Small: Apple's crypto instead of OpenSSL, and an optional Face ID lock | 2026-12-26, rook ADR 0017 |
| pildora | Later: storage moves from Swift to Rust | When its work resumes |

**All the Standard apps that sync** (kora, fond, toku, brega and kento) also change how a
second device joins: today their decisions put a usable key in iCloud Keychain.

## Effect on the alphas

Storage, backup and sync milestones now depend on this work. Other features don't.
The gain is that eight apps get each piece once instead of building it eight
times.
