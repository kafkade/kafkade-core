# Shared code design

Status: proposal, revised 2026-12-25. Built so far: `kafkade-store`'s migration runner and safe
opening, `kafkade-crypt`'s Phase 1 keys, the `KafkadeKeychain` and `KafkadeProtection` Swift
modules, and `kafkade-testkit`'s plaintext scanner, interruption checks and shared checks
([spec 008](../specs/008-testkit-shared-checks/spec.md)). The rest is design.

## Why now

The kafkade apps each have their own vault code, or plan to. None of them holds real
data yet, so they can still move to **one common vault format, shared Rust crates
and shared Swift modules, before anyone relies on them.**

## The rule

**Share mechanisms and formats. Keep policy in the app.**

| Shared | Stays in each app |
| --- | --- |
| Opening an encrypted database, running migrations | The schema and the migrations themselves |
| Sealed records, recovery codes, backup files | What goes inside them |
| Creating, wrapping, rotating and checking keys | Which key policy applies |
| Joining a device, delivering records reliably | Merge and conflict rules |
| Keychain, iCloud and file protection code | Screens and wording |
| Deleting everything, on the device and in iCloud | When to offer it |
| Test vectors, plaintext scanner, shared checks | The app's own threat model |

## Two key policies

One format, two policies. Each app picks one in code; users never see the names.

| | Standard | Protected |
| --- | --- | --- |
| Apps | rook, fond, toku, kora, brega, kento | ldgr, pildora |
| Library at rest | Always encrypted | Always encrypted |
| Database key | Random, this device only | Derived from the vault key, which a password or recovery code unlocks |
| iCloud Keychain holds, if sync is on | Nothing by default. A usable sync key if the person turns that on | Only wrapped keys: one opens with the password, one with the recovery code |
| Second device | Scans or types the recovery code, or scans a QR code from the first device. Joins by itself only with iCloud Keychain on | Needs the password or recovery code |
| If someone takes over the Apple account and its Keychain | By default they still need the recovery code or a device. With iCloud Keychain on, they can read synced data | They must still guess the password, so its strength matters |

Asking for Face ID, how files are protected while the phone is locked, and
whether sync exists at all remain settings each app chooses.

## The common formats

| Part | Recommendation | Why |
| --- | --- | --- |
| Sealed record | XChaCha20-Poly1305 with HKDF-SHA256, starting from fond's record layout | fond's is the most fully specified, with test vectors checked by a second program. fond, kora and kento chose this cipher; ldgr, toku, brega and pildora use AES-GCM |
| Padding | Powers of two from 1 KiB to 512 KiB; larger files in chunks | Used by kora and planned in ldgr. fond uses 256-byte steps for records and 64 KiB for photos |
| Backup file | [age](https://age-encryption.org) with a passphrase | A public format with independent tools, already used by rook |
| Recovery code | One code with typo detection | Several different formats today, up to 90 characters |
| Password hashing | Argon2id with set minimums and maximums | Protected policy only |

**No choice of cipher inside files.** A new cipher means a new format version.

### Checks the shared record must keep

Each record is tied to its app, library, name, kind, key version and generation.
The reader takes the library's identity from its own trusted state, never from the
record. It keeps fond's checks for size, padding, links between records and photo
references. Test vectors include records that must be refused, including one from
another app.

### Backups

age's passphrase mode uses scrypt. fond's ADR-024 asks for Argon2id, so choosing
age changes that decision. The gain is a public format, not better password
protection. The specification must also cover:

- limits on work and output size, so a hostile file can't exhaust the phone
  (rook already has these);
- restoring to a separate copy, checking it, then switching;
- restored libraries starting disconnected from sync, so an old backup can't undo
  newer changes;
- what each app must include and count;
- which secret opens a backup in ldgr, whose plan uses the recovery key instead.

### Encryption is always on

- No app has a setting to turn library encryption off, and none falls back to an
  unencrypted library if something fails.
- **A normal backup is always encrypted.** An unencrypted copy is a separate choice.

The user may still save or share an unencrypted copy. Each time, the app:

- says plainly that anyone with the file can read it, and asks to confirm;
- never does it automatically, on a schedule, or as the default;
- never includes keys or recovery codes;
- warns separately about anything that works like a password, such as kora's
  private feed addresses;
- removes its own temporary copy afterwards.

The shared code provides the confirmation rule, the temporary file handling and a
test for each point. Each app chooses the file's format, such as OPML, CSV or JSON.
ldgr's export already
works much like this, and rook plans the same.

### Recovery: three separate problems

| Problem | What a design can offer |
| --- | --- |
| **You lost your devices** | With sync on, the recovery code opens the copy in iCloud. Without it, a backup file and its passphrase are needed. A code alone restores nothing |
| **You removed a device** | Remove it from your Apple account. Standard: change the sync key. Protected: move to a new library. With iCloud Keychain on, the old device is excluded only after it also leaves that Keychain |
| **Someone copied your code** | Standard: make a new code *and* a new sync key. Protected: move to a new library. Changing the key under the same code doesn't lock them out |

None of these take back data someone has already read.

kora's accepted design lets any device change the sync key without asking for the
code again, but its code is long. The [vault format](vault-format.md#recovery) does the
same with a 30-character code.

## Rust packages

Released from GitHub first, then on crates.io. No Swift or Kotlin bindings inside them, because toku uses
a C interface and the others use UniFFI.

| Crate | Contents | Starts from |
| --- | --- | --- |
| `kafkade-crypt` | Keys, sealed records, recovery code, key policies. No files or network; builds for the web | fond, ldgr, kora |
| `kafkade-store` | Safe SQLCipher opening, and a small migration runner | The strictest behaviour of each app |
| `kafkade-backup` | Backup files, and restoring without risking the original | rook |
| `kafkade-sync` | Joining a device, outbox and inbox, retries, gap and rollback detection | fond, toku |
| `kafkade-testkit` | Vectors, plaintext scanner, crash and interruption tests | kora, fond |

### Safe opening

- Creating and opening are separate. Opening never creates.
- Refuse unless SQLCipher is active, keyed, recent enough and using the expected
  crypto provider.
- Apply the key through the C API, then read a page to prove it works.
- Check read-only first. If that fails, the main file and any journal are
  unchanged. Only then open for writing.
- Keep a small key check beside the database, as kora does, to help tell a wrong key
  from a damaged file. It is a hint, not proof. If it is missing or doubtful, say
  so, and **never create, reset or replace a library because of it**.
- If a journal must be repaired first, say so instead of repairing silently.
- Keep SQLite's temporary storage in memory on every connection, because SQLCipher doesn't
  encrypt it, and refuse database code that can't
  ([spec 009](../specs/009-store-temp-memory/spec.md)).
- Let an app inspect what is at a library's path without changing any file, and create a library
  only once it is migrated, so a blank library is never mistaken for one that lost its data. Never
  open the database file except through SQLite, so a connection the app holds keeps its locks; and
  rely on the app serializing its launch ([spec 010](../specs/010-store-inspect-create/spec.md)).
- Report the header opening read together with the key's proof, after any repair, so an app classifies a library
  behind a hot journal in one open; offer a lease on a library's path, exclusive or shared, that serializes processes
  on one device; report busy and a category for every SQLite failure, never SQLite's own error
  ([spec 011](../specs/011-pilot-fixes-store-keychain/spec.md)).
- Remove a library under its lease: the database first, so a stop never leaves one that opens, and the lease's file
  last, while no one else can hold it ([spec 013](../specs/013-store-remove-library/spec.md)).

Built as [spec 005](../specs/005-store-safe-opening/spec.md), released in 0.2.0. The key check's name
and the cases that must be refused are in the [vault format](vault-format.md#local-library).

### Why include migrations

`refinery`, the migration library fond and toku used, limited which `rusqlite` version
they could use, which can hold back a SQLCipher update. A small runner
over SQLite's own version number removes that dependency, and lets every app use
the same `rusqlite` version. Both apps moved to `kafkade-store`'s runner in 0.1.0. Only one copy of SQLite can be in an app, so this
matters.

**Decided by the maintainer on 2026-12-26:** every app migrates this way, and none uses
`refinery` or a similar library. A new `rusqlite` version, and the SQLite fixes it brings,
then never waits for another project.

## Swift packages

Swift packages can't go on crates.io. Swift Package Manager installs them straight
from a Git repository, using version tags
([Swift](https://docs.swift.org/latest/documentation/packagemanagerdocs/releasingpublishingapackage/)).

One package, `KafkadeKit`, with separate modules so an app takes only what it needs:

| Module | Contents | Starts from |
| --- | --- | --- |
| `KafkadeKeychain` | Device-only and synced keys, Face ID, clear errors, a test double | fond, brega |
| `KafkadeCloud` | iCloud account changes, create-only and conditional saves, change feed, deleting the zone | fond |
| `KafkadeProtection` | File protection, backup exclusion, hiding content in the app switcher, wiping the device | rook, fond |
| `KafkadeTestSupport` | A fake iCloud and Keychain, and the shared checks | fond, brega |

- **Plain Swift, no Rust inside.** The package defines its own small types for
  accounts, change tokens, records and save results. Each app adds a thin layer
  that converts them to its Rust types. That avoids shipping compiled binaries,
  and should work with both binding styles; Phase 0 proves it with toku and one
  UniFFI app.
- **iOS 17 and macOS 14 or later**, because rook and kora support those.
- **Swift only moves bytes and talks to Apple.** Every decision, such as whether a
  missing key means a new library, stays in Rust, where it can be tested once.

**Leave general interface code out.** Accessibility test helpers, export screens
and build scripts are also repeated between apps, and could be shared later from
a separate repository. This one should change rarely and be easy to review.

## One repository, one version number

Rust and Swift live together and share one version. Swift Package Manager needs
`Package.swift` at the top of the repository and reads versions from its tags, so
separate version numbers would conflict. It also means that a change to both sides
ships as one release. See [conventions](conventions.md) for the layout, names and how
an app uses a release.

## Getting security fixes out fast

The target is that every app has the fix ready to merge the same day.
**Dependabot alone can't do that.** GitHub reviews a published advisory first, may
take up to 72 hours, and doesn't promise an alert
([GitHub](https://docs.github.com/en/code-security/concepts/vulnerability-reporting-and-management/repository-security-advisories)).

It also can't see a Rust crate installed from GitHub:
[scanners match advisories only to crates.io](conventions.md#security-checks-cant-see-github-installs).

So the main route is our own [version check](../specs/001-version-check/spec.md), which runs and
reports in a private repository so that nothing public names an affected app:

1. **Find it.** A daily job reads the exact Rust and Swift versions each app ships
   and compares them with known advisories, plus this repository's own list.
2. **Fix it once** here, and release.
3. **Tell the maintainer at once.** The release itself lists the affected and fixed versions,
   so nothing waits for a public advisory. It starts the same job, which names
   every app still on an affected version until none is left.
4. **Update each app.** The maintainer runs one local script that updates the version and runs
   the app's checks. No agent or bot needs to commit.
5. **Ship it.** The maintainer merges, and each app gets a new build.

Also publish the advisory. It tells other users, and Dependabot becomes a second net
once the crates are on crates.io.

Limits:

- **A fix isn't on anyone's phone until they install the new build**, and App
  Store review takes its own time.
- **Dependabot may not see the Swift package.** Most apps list Swift packages in an
  XcodeGen file, which isn't a format it documents. The daily job must cover Swift.
- **Ordinary updates wait** three days by default, and seven in kora. Keep that
  protection, except for `kafkade-*` packages. Security updates don't wait.

## Keeping Android and Windows possible

No work now. Four rules keep the path open:

1. Nothing in a saved file or synced record depends on Apple.
2. A backup file and its passphrase are enough to start again without iCloud.
3. Sync talks to a replaceable transport. CloudKit is the first one.
4. Rust receives keys as bytes and never assumes the Apple Keychain.

A person could then move by restoring a backup on the new device. Live sync there
would need a different transport, chosen later.

## Risks

| Risk | Response |
| --- | --- |
| One bug reaches every app | Shared checks, a review before the format is fixed, and no real data until then |
| Every alpha waits on this | Only vault, backup and sync work waits; other features continue |
| The format tries to please everyone | Two policies and no options inside files |
| Reopening accepted decisions | Listed in the roadmap; each needs the maintainer's approval in that app |
| Shared code looks audited | Say it isn't, until it is |
| It stalls half finished | Adopt it app by app; each step is useful alone |

## Alternatives

- **Separate repositories for Rust and Swift.** Cleaner tags, but two releases for
  one security fix.
- **Swift adapters written in Rust.** Possible, but Apple's Keychain and CloudKit
  are easier to use and check from Swift.
- **One key policy for everyone.** Weakens ldgr and pildora, or burdens the rest.
