# Vault format

Status: **approved by the maintainer as the basis for work**, 2026-12-25. It isn't final: it
stays at version 0, for test data only, until Phase 4. Nothing here is built and no test
vectors exist yet. AI models have [reviewed it](#review-and-approval). No outside expert
has.

This is the shared format from [Phase 0](roadmap.md#phase-0-set-up-and-agree-the-format):
sealed records, both key policies, recovery, backup files, versions, and what a reader
must refuse. The [design](design.md) explains why it exists. Merge rules, app data and
screens stay in each app.

**Must** and **must not** are requirements. An implementation must not invent anything
this document leaves out.

- [Decisions](#decisions)
- [Common rules](#common-rules)
- [Quantum computers and AI](#quantum-computers-and-ai)
- [Keys](#keys)
- [Where a library lives](#where-a-library-lives)
- [Sealed record](#sealed-record)
- [Record contents](#record-contents)
- [Recovery](#recovery)
- [Backup file](#backup-file)
- [Local library](#local-library)
- [Versions](#versions)
- [Records that must be refused](#records-that-must-be-refused)
- [Limits of the protection](#limits-of-the-protection)
- [What changes in each app](#what-changes-in-each-app)
- [Review and approval](#review-and-approval)

## Decisions

The maintainer accepted all of these, and then the format as a whole. Each app's own
documents change only when the maintainer approves that there.

| | Choice | Status | Answer |
| --- | --- | --- | --- |
| D1 | How to run this work | Accepted 2026-12-25 | Spec Kit with the kafkade preset for the work, and this document as the lasting contract it points to |
| D2 | Recovery code | Accepted 2026-12-25 | 30 characters, 128 random bits, typo check |
| D3 | What opens an ldgr backup | Accepted 2026-12-25 | The passphrase typed for that backup |
| D4 | Inside the backup file | Accepted 2026-12-25 | A restricted tar archive |
| D5 | Changing the key in Protected apps | Accepted 2026-12-25 | Move to a new library |
| D6 | The base | Accepted 2026-12-25 | Two policies, XChaCha20-Poly1305, HKDF-SHA256, SHA-256 throughout, padding from 1 to 512 KiB, 256 MiB of memory for backup passwords. See [future attacks](#quantum-computers-and-ai) |
| D7 | Version number before the format is fixed | Accepted 2026-12-25 | `0`, so that the final format refuses test data |
| D8 | Strength of the post-quantum part of Standard recovery | Accepted 2026-12-25 | ML-KEM-768 with X25519, as age provides |
| D9 | How a Standard app's key reaches a second device | Accepted 2026-12-25 | **Not through iCloud Keychain by default.** The person scans or types the recovery code. iCloud Keychain is a choice they can turn on |
| D10 | Adding a device without the recovery code | Accepted 2026-12-25 | A [device QR code](#device-qr-code) shown by a device that is already set up |
| D11 | How the QR codes look | Accepted 2026-12-25 | [Ember eyes](#how-the-qr-codes-look), the same in every app |

### Why a short recovery code is enough (D2)

kora promises that any device can change the sync key without asking for the code
again. That needs a key pair: devices keep the public half, and the code is the private
half. The private half is only 32 random-looking bytes, so it can be **calculated from
a shorter secret**. The short code then does the same job as the long one.

- **128 bits can't be guessed in practice**, because the secret is random, not chosen by
  a person. brega already uses 128 bits for the same reason.
- It is less than the 256 bits in ldgr's proposed ADR-013, and changes that proposal. It is
  also the smallest secret in this format, though NIST accepts that strength.
- Giving every device a symmetric recovery key instead would be simpler, but a removed
  device could then open the next key too.

### Why one ldgr backup can't have two secrets (D3)

ldgr's R-12 promises that a backup opens with the master password *or* the recovery
key. The [age specification](https://c2sp.org/age) doesn't allow a passphrase and any
other key in the same file. The recommendation keeps one kind of backup for every app,
and changes R-12.

## Common rules

- **Numbers** are unsigned and big-endian: `u8`, `u16`, `u32`, `u64`.
- **`‖`** joins bytes. **`lp(x)`** is the length of `x` as a `u8`, then `x`.
- **Random** means the operating system's secure generator. If it fails, stop.
- **`app_id`** is 1 to 32 characters from `a-z`, `0-9` and `-`. The app supplies it.
  Shared code has no list of apps.
- **`library_id`** is 16 random bytes, made with the library and never reused.
- **Text labels** are ASCII, exactly as written.
- **Lists** sorted by id compare the ids as unsigned bytes. Each id appears once, and `seq`
  values start at 1.
- **Counters never wrap.** At any limit in this document, the writer refuses and offers to
  move to a new library.
- **Every byte must be accounted for.** A reader refuses extra bytes, unknown flags and
  lengths that don't add up.
- **Compare secrets and tags in constant time.** Wipe keys from memory after use.
- **Errors never contain** keys, codes, passphrases, names or content.

| Purpose | Choice |
| --- | --- |
| Encryption | XChaCha20-Poly1305: 24-byte random nonce, 16-byte tag |
| Deriving keys | HKDF-SHA256 (RFC 5869), 32 bytes out |
| Hash and MAC | SHA-256 and HMAC-SHA256 |
| Recovery, Standard only | [age](https://c2sp.org/age) with its post-quantum recipient (ML-KEM-768 with X25519) |
| Recovery, Protected only | XChaCha20-Poly1305 with a key derived from the code. No public-key cryptography |
| Backup | age with a passphrase (scrypt) |
| Password, Protected only | Argon2id, version 0x13 |

There is no field for choosing a cipher. A new cipher means a new format version.

Every key derivation uses one function:

```text
derive(key, salt, label, extra) =
    HKDF-SHA256(ikm = key, salt = salt, info = lp(label) ‖ lp(app_id) ‖ extra, length = 32)
```

`app_id` is always included, so two apps can never derive the same key. Where `extra` names a field, it
has the width its layout gives it; a bare `key_version` is `key_version u32`. "empty" means no bytes.

## Quantum computers and AI

Checked on 2026-12-25. This is a fast-moving subject, so check again at the format review
and before Phase 4.

### What changed

- **NIST** finished its transition plan,
  [IR 8547](https://csrc.nist.gov/pubs/ir/8547/final), in October 2026. RSA and
  elliptic curves are deprecated after 2030 and disallowed after 2035.
- **NSA, CISA and the White House cyber office** said on 2 December that AI companies had
  found weaknesses in "some cryptography currently in use"
  ([CISA](https://www.cisa.gov/news-events/news/joint-statement-recent-advances-cryptographic-and-cybersecurity-capabilities)).
  They see no immediate, widespread threat.
- **Anthropic and OpenAI** confirmed it
  ([statement](https://www.anthropic.com/news/joint-statement-cryptography)). They haven't
  named what is affected, and say NIST's post-quantum standards are not. Many experts
  suspect elliptic curves, but that is unconfirmed.
- **Separately**, a theoretical quantum attack was published on the mathematics behind
  ML-KEM. Independent reviewers call it far from practical. They advise moving to
  post-quantum standards anyway, using the highest strength an application can support,
  combining different kinds of mathematics, and being ready to replace an algorithm
  ([CIRG](https://cirg.org/statements/1/)).

### What it means here

The danger is to **public-key** cryptography. Ciphers and hashes with strong random keys
aren't affected in the same way. NIST expects even
[AES-128 to stay secure for decades](https://csrc.nist.gov/projects/post-quantum-cryptography/faqs).

| Part | Uses public keys? | Position |
| --- | --- | --- |
| Library on the device, records, files | No | 256-bit keys |
| Backup file | No | As strong as its passphrase |
| Protected password and recovery slots | No | As strong as the password, or 128 bits for the code |
| Standard recovery record `r` | **Yes** | Post-quantum and X25519 together: both must break. An outer layer also stops anyone who doesn't know the recipient, such as the sync service. A removed device does know it, so against that device only the inner part counts |
| Standard key in iCloud Keychain, only if turned on | **Yes, Apple's** | Apple's guide describes [elliptic-curve keys (P-384)](https://support.apple.com/guide/security/secure-keychain-syncing-sec0a319b35f/web). We found no statement that this is post-quantum yet |

**A Standard key stays out of iCloud Keychain unless the person turns that on (D9).** If those
elliptic-curve keys could be broken, and Apple has no other layer in the way, someone
holding a copy of that data could read the root key. By default there is nothing there
to read. Protected apps put only a password-wrapped key there.

**The recovery code sets a ceiling of 128 bits** on guessing, whatever ML-KEM size is used.

**This format doesn't meet NSA's CNSA 2.0**, which is for US national security systems. It
would need AES-256, SHA-384 or SHA-512, and ML-KEM-1024. The differences are deliberate:
XChaCha20-Poly1305 also has a 256-bit key and is safer with random nonces, NIST keeps
SHA-256, and NIST's default is ML-KEM-768.

### Rules

- **Nothing new may depend on RSA or elliptic curves alone.** Any future public-key use,
  including signatures and pairing, must be post-quantum, and combined with a classical
  one where a reviewed standard exists.
- **Use public keys only where a secret key can't do the job.** Today that is one place:
  changing a Standard key without asking for the code.
- **Don't write our own combination of algorithms.**

### If an algorithm breaks

1. **The recovery method, Standard:** publish a new version, then make a new code, a new root
   key and a new `r`. That protects what is written afterwards. If someone may already
   have the old key, move to a new library, because the old records still use it.
2. **The recovery or password slot, Protected:** publish a new version and replace the slot.
   If someone may already have the vault key, move to a new library.
3. **The cipher, or the way keys are derived:** publish a new version, then move each library
   to a new one with new keys.
4. **In every case**, copies someone already took stay as weak as they were. Nothing can fix
   that later, which is why the choice matters now.

## Keys

| Key | Standard | Protected |
| --- | --- | --- |
| **Vault key** | None | 32 random bytes. The password or the recovery code unlocks it |
| **Database key** | 32 random bytes, this device only | `derive(vault key, library_id, "kafkade/v1/database", key_version)` |
| **Root key**, for sync | 32 random bytes, made when sync is turned on | `derive(vault key, library_id, "kafkade/v1/root", key_version)` |
| **In iCloud Keychain** | Nothing by default. The root key, usable, if the person turns it on | The key header, which holds only wrapped keys |
| **On this device only** | The database key, and the root key by default | The vault key |
| **`key_version`** | Starts at 1 and goes up by 1 | Always 1 (D5) |

In a Standard library, the database key is never derived from the root key or stored
with it.

**Device-only Keychain items** are named, with `<library_id>` in lowercase hexadecimal:

| Item | Name | Policy |
| --- | --- | --- |
| Database key | `database.<library_id>` | Standard |
| Vault key | `vault.<library_id>` | Protected |
| The key header revision and commit a device remembers | `header-seen.<library_id>` | Protected |

They never sync, and are always in a "this device only" class.

From the root key:

```text
record key = derive(root, library_id, "kafkade/v1/record", kind u8 ‖ key_version u32)
key id     = first 16 bytes of derive(root, library_id, "kafkade/v1/key-id", key_version u32)
```

### Standard: the key item

The Keychain item is named `root.<library_id>.<key id>`, both in lowercase
hexadecimal. Its value is:

```text
"KKEY" ‖ version u8 ‖ policy u8 = 1 ‖ lp(app_id) ‖ library_id[16] ‖ key_version u32 ‖ root[32]
```

- The key id is part of the name, so two devices changing the key at the same moment
  can't overwrite each other's item.
- A device uses a key only after it opens the library's header. A key that arrives by
  itself never turns sync on.
- A missing key means "waiting for the key". It never means "new library".
- **By default the item stays on this device and isn't synced.** The header's `key_sharing`
  is then 2.
- Each new device gets the key from the [recovery code](#the-code) or a
  [device QR code](#device-qr-code). So does every other device after a key change.

**Turning iCloud Keychain on.** The app explains that anyone who takes over the Apple
account and its Keychain could then read synced data. It saves the synced item, then
replaces `h` with `key_sharing` set to 1, only if `h` hasn't changed.

**Turning it off again** is a [key change](#changing-the-key-or-the-code-standard) with
`key_sharing` set to 2. If there is no recovery code, one is made first. The other devices
get the new key by code or QR code. This protects only what is written afterwards. To
protect older records too, move to a new library.

**The current header decides what is in iCloud Keychain.** After either change, a crash or a
failed save, each device fetches `h`. If `key_sharing` is 1, the current key's synced item
must exist, and is never deleted. If it is 2, every synced `root.<library_id>.*` item is
deleted. An item for a key that isn't in the current header is deleted only when no
unfinished key change on this device needs it.

### Protected: the key header

```text
"KHDR" ‖ version u8 ‖ policy u8 = 2 ‖ lp(app_id) ‖ library_id[16] ‖ key_version u32
       ‖ revision u32 ‖ commit[16] ‖ parent[16] ‖ created_ms u64
       ‖ password slot ‖ recovery slot ‖ mac[32]

password slot = made_at u32 ‖ hash[32] ‖ present u8 ‖ contents, only if present = 1
contents      = m_kib u32 ‖ t u32 ‖ p u32 ‖ salt[32] ‖ nonce[24] ‖ wrapped[48]
recovery slot = made_at u32 ‖ nonce[24] ‖ wrapped[48]
```

- **`revision`** starts at 1 and goes up by 1 with each change. **`commit`** is random
  for each change, and `parent` is the previous one, or zeros at revision 1.
- **`created_ms`** is the time this revision was made. A new password or code sets it again.
- **`made_at`** is the revision that created the slot, so changing the password leaves
  the recovery slot alone.
- **`hash`** is SHA-256 of the slot's contents. If the contents are present, it must
  match.
- **There are two forms.** The *complete* form has `present = 1`. It stays on the device
  and in the synced Keychain item `header.<library_id>.<commit>`, both in lowercase
  hexadecimal. The *recovery-only*
  form has `present = 0` and is the only one sent to the cloud, as the record `k`.
  **The password slot's contents must never be sent there.**
- **`mac`** covers the recovery-only form without its last 32 bytes, so both forms have
  the same `mac`:

```text
mac = HMAC-SHA256(derive(vault key, library_id, "kafkade/v1/header-mac", key_version),
                  lp("kafkade/v1/key-header") ‖ those bytes)
```

The password slot:

```text
password key = Argon2id(password, salt, m_kib, t, p), 32 bytes
wrap key     = derive(password key, library_id, "kafkade/v1/password-wrap", key_version)
wrapped      = XChaCha20-Poly1305(wrap key, nonce, aad, vault key)
aad          = lp("kafkade/v1/password-slot") ‖ version ‖ policy ‖ lp(app_id) ‖ library_id
             ‖ key_version ‖ made_at ‖ m_kib ‖ t ‖ p ‖ salt
```

The recovery slot, where `secret` is the 128 random bits in the [code](#the-code):

```text
wrap key = derive(secret, library_id, "kafkade/v1/recovery-wrap", key_version)
wrapped  = XChaCha20-Poly1305(wrap key, nonce, aad, vault key)
aad      = lp("kafkade/v1/recovery-slot") ‖ version ‖ policy ‖ lp(app_id) ‖ library_id
         ‖ key_version ‖ made_at
```

In both slots' associated data, each field has its width from the header layout above: `version` and
`policy` are `u8`; `key_version`, `made_at`, `m_kib`, `t` and `p` are `u32`. `wrapped` is the 32-byte
ciphertext followed by the 16-byte tag.

A Protected library never changes its key in place, so it has no need for a public key
here. The code is needed only when it is made or used.

- The password is UTF-8 after Unicode NFC, at most 1,024 bytes. A new one needs at least 12
  Unicode scalar values, and an app may ask for more.
- **Limits, checked before any work:** `m_kib` from 131,072 to 262,144, `t` from 3 to
  10, `p` from 1 to 4. The lower limits are provisional until measured on the slowest
  supported iPhone.
- **To unlock:** check the version, policy, app, `key_version` and slot hash before running
  Argon2id. Then open a slot, check `mac`, and only then use the vault key. A wrong
  password, a changed slot and a bad `mac` all give the same error.

A device remembers the highest `revision` and its `commit`, in the database and in a
device-only Keychain item. It refuses anything older, and stops if the same revision
appears with a different commit. If a crash left the two copies different, the higher one
counts, and the other is repaired from it.

A device that joined with the code has only the recovery-only form. It works normally, but
can't unlock with a password. It switches to the complete form when the synced item with
the same `commit` arrives. Until then it may set a new password, but not a new code.

## Where a library lives

Each app has its own private iCloud container. Each library has its own zone there, named
`lib-<library_id>` in lowercase hexadecimal, holding all its records. A second zone,
`index`, has one record, `p`, that says which library is current:

```text
"KPTR" ‖ version u8 ‖ lp(app_id) ‖ library_id[16]
```

**`p` is a signpost, not proof.** Anyone who controls the account's data can change it. A
device that already belongs to a library treats a different or missing `p` as "this library
was replaced or removed": it pauses sync, keeps its data, and says so. It never follows `p`
by itself.

### Turning sync on for the first time

1. Look for `p`. If it exists, this is a [new device joining](#recovering), not a new library.
   If it doesn't, but this device remembers a library, stop and say it is missing.
2. Make whatever the library doesn't have yet: ids, keys and stream. **A Protected library
   already has its id, vault key, recovery code and key header, and keeps them**, including
   the header's revision. A Standard library makes its recovery code now and has the person
   type it back, unless it is allowed to use iCloud Keychain and the person doesn't want a
   code.
3. Save a *setup note* in the encrypted database. It holds all of that except the code, the
   library that `p` is expected to name (none, for a first setup), and the step reached. It
   records that step 6 is being tried *before* trying it.
   Every record is added to it, sealed, before it is uploaded.
4. Protected, or `key_sharing` 1: save the synced Keychain item.
5. Create the zone and upload the library's content as a snapshot, batches or both. Then save
   `h`, with checkpoints and snapshot that cover all of it, together with `r` (Standard, if
   there is a code) or `k` (Protected). `h` and `r` have generation 1. `h` is written only
   once here, so there is never a half-finished one.
6. Create `p`, only if it still doesn't exist. **This is the moment the library exists for
   other devices.** So they never see one that is half uploaded.

After a crash or an unclear answer, fetch `p` first:

| `p` | Do this |
| --- | --- |
| Names this new library | Done. Delete the setup note |
| Is as the note expected: missing, or still naming the library to be replaced | Continue from the step reached. In steps 4 and 5, save the same bytes again; a record already there with the same bytes is done. If its bytes differ, delete this new zone and start again |
| Is missing, though the note expected a library | Keep the note and both libraries, pause, and ask the person before going on |
| Names any other library, and step 6 was never tried or was clearly refused | Another device was first. Delete this new zone, note and synced item, and tell the person that a code just made is void. Then offer to join the other library |
| Names any other library, and step 6 may have worked | This library may have been current for a while. **Keep its zone, keys and code**, delete only the note, and treat it as a library that was replaced |
| Can't be fetched | Keep the note and wait |

A Protected library that loses this way stays on the device, unsynced. A zone that `p` doesn't
name is never joined.

A device that already has content of its own never merges it into another library by
itself. The app offers its own choice, such as making a backup first.

### Moving to a new library

This is used when a key may be known (D5). It follows the steps above, with new ids and keys
in step 2, and two differences:

- First fetch and apply everything from the old library. **If this device can't open it any
  more**, for example because it refused a key, it moves what it last accepted, plus its own
  unsent changes. The app says that anything newer in the old library won't be included.
- In step 6, replace `p` only if it still names the old one. Just before that, check the old
  zone again. If something new arrived that it can open, include it or ask.

Every device checks `p` before it uploads. When `p` names another library, a device pauses,
keeps what it has, and joins the new library like any new device. It then compares **all its
own changes, sent or not**, with the new library, using each change's identity. The app offers
the missing ones to the person. So a change sent at the last moment isn't lost.

The old zone is deleted only when the person asks.

### Syncing a restored backup

A restored library always gets new ids and keys. If there is no `p`, turn sync on as for the
first time. If there is one, the person chooses:

- **Join the library in iCloud**, and keep the restored one apart.
- **Replace it with the restored one.** The app says that changes made since the backup won't
  be in it. It then follows the steps above without fetching the old library's content, and
  replaces `p` in step 6 only if it still names the library the person agreed to replace. The
  old zone is kept until the person deletes it.

## Sealed record

Everything sent through a sync service is a sealed record, except the Protected record `k`
and the pointer `p` above. Each of those has its own layout and marker.

```text
prelude   = "KREC" ‖ version u8 ‖ kind u8 ‖ key_version u32 ‖ generation u32 ‖ nonce[24]
aad       = lp("kafkade/v1/record") ‖ prelude ‖ lp(app_id) ‖ library_id[16] ‖ lp(name)
plaintext = body_length u32 ‖ body ‖ zeros
record    = prelude ‖ XChaCha20-Poly1305(record key, nonce, aad, plaintext)
```

The prelude is 38 bytes. The record is therefore tied to its app, library, name, kind,
key version and generation. **The reader takes the app, library and name from what it
already trusts, never from the record.**

- **`generation`** counts replacements of a record with the same name, from 1. It lets
  a device notice an old copy. Records that are never replaced always have 1.
- **Padding:** the plaintext is the smallest of 1, 2, 4, 8, 16, 32, 64, 128, 256 or
  512 KiB that holds the length and body. A body is 1 to 524,284 bytes, so a record is
  always one of ten sizes: the padded size plus 54 bytes.
- **Nonce:** random for every seal. An interface that lets the caller choose it must
  exist only for test vectors, and must not be reachable from an app.
- **Retries** send the same saved bytes. They never seal again.

### Kinds and names

| Kind | What | Name | Replaced? |
| --- | --- | --- | --- |
| 1 | Header | `h` | Yes |
| 2 | Recovery, Standard only | `r` | Yes |
| 3 | Batch of changes | `name(3, stream ‖ seq u64)` | Never |
| 4 | Stream head | `name(4, stream)` | Yes, by its own stream |
| 5 | File chunk | `name(5, file_id ‖ index u32)` | Never |
| 6 to 127 | Reserved | | |
| 128 to 255 | The app's own | `name(kind, …)` | The app decides for each kind |

```text
name(kind, id) = base32(first 16 bytes of HMAC-SHA256(name key, kind u8 ‖ id))
```

Base32 is RFC 4648 in lowercase without padding, so a name has 26 characters. The name
key is random and stored in the header. It never changes, so names survive a key
change.

### Opening a record

Check in this order and stop at the first failure.

| Step | Check | If it fails |
| --- | --- | --- |
| 1 | The size is from 54 bytes to 1 MiB, before downloading more | Unreadable |
| 2 | It starts with `KREC` | Unreadable |
| 3 | The version is known. After Phase 4, version 0 is refused as a retired draft | Newer: **unsupported**. Retired: unreadable |
| 4 | The size is one of the ten allowed | Unreadable |
| 5 | The kind isn't 0 and is known. Kind 1 is named `h`, kind 2 is named `r`, and no other kind uses those names | Kinds 6 to 127, or an app kind this build doesn't know: **unsupported**. Otherwise unreadable |
| 6 | `key_version` and `generation` aren't 0. This device has that key, or the kind is 2, which opens with the recovery recipient instead | 0: unreadable. No such key: **waiting for the key** |
| 7 | The record decrypts and its tag is right | Unreadable |
| 8 | The body length fits, the padded size is the smallest possible, and all padding is zero | Invalid |
| 9 | The body follows its layout exactly, judged on its own. A newer `data_version` is **unsupported** | Invalid |
| 10 | The name matches the one calculated from the body. A record that is never replaced has generation 1 | Invalid |
| 11 | If a stream head or batch uses an older key than the header: the [old-key rules](#header-kind-1) | **Ignored** or **held** |
| 12 | It fits what this device already has: links, checkpoints, generations and old keys | Older or replaced: **rolled back**. Otherwise invalid |

For step 12, a header or recovery record must not have a lower `key_version` than one
already seen. A replaceable record must not have a lower `generation`, or the same
`generation` with different bytes. A record stopped at an earlier step never changes what
the device remembers. For a held batch, step 12 waits until it is no longer held.

| Result | What the device does |
| --- | --- |
| Unsupported | Keeps the record, pauses sync, and asks for an app update |
| Waiting for the key | Keeps the record and fetches `h` again. If the key really changed, asks for the code or a QR code |
| Unreadable | Skips and reports it. Nobody can tell who wrote it |
| Invalid | Pauses that stream. For `h`, pauses all sync |
| Held | Keeps the record without applying it, until the checkpoint is reached or it proves wrong |
| Ignored | Doesn't apply or remember it. It isn't a gap or a rollback. The app may report it |
| Rolled back | Pauses sync and says why |

**No failure ever deletes, overwrites or creates library content, keys or cloud records.**
The device may note why it paused and keep the records it couldn't use. Local data stays
usable.

## Record contents

The version in the prelude covers the body too, so bodies have no version of their own.

### Header, kind 1

```text
policy u8 ‖ lp(app_id) ‖ library_id[16] ‖ key_version u32 ‖ generation u32
‖ key_sharing u8 ‖ created_ms u64 ‖ name_key[32]
‖ recipient_length u16 ‖ recipient
‖ old_key_count u16 ‖ (key_version u32 ‖ root[32]) …
‖ checkpoint_count u16 ‖ (stream[16] ‖ seq u64 ‖ link[32]) …
‖ has_snapshot u8 ‖ file reference, only if 1
‖ app_data_length u32 ‖ app_data
```

- The policy, app, library, key version and generation must match what the reader
  expects. **A policy that differs from the app's own is refused.**
- `key_sharing` is 2 if the root key must stay out of iCloud Keychain, which is the default,
  1 if the person allowed it, and 0 in a Protected library. **Every device must follow
  it**, including one that joined with the code. A value of 2 needs a `recipient`.
- `recipient` is the public half of the recovery code: age's own text form, in lowercase
  (`age1pq1…`), with no spaces. It is empty if there is no code, and always empty in a
  Protected library, because its key never changes in place. **Record `r` exists exactly
  when `recipient` isn't empty.**
- **Old keys** are every earlier version from 1, in order, at most 999. A device with
  today's key can therefore read everything, including after recovery. **A device that
  already holds some of those keys refuses a header where any of them differs.**
- **Checkpoints** are sorted by stream, at most 4,096, and only for streams with at least one
  batch. Each names the last batch that the
  writer had applied and had seen in the cloud, along with everything it needs. A joining
  device isn't finished until it reaches each one and the link matches.

**Old-key rules.** They keep a removed device from adding changes with a key it still has.
They apply on every device:

- **A batch** sealed with an older key than the header's counts only at or below its
  stream's checkpoint. It is held, not applied, until the chain reaches the checkpoint and
  the link matches. If the link doesn't match, those batches are ignored, and the real ones
  are still missing. Above the checkpoint, or without one, it is ignored.
- **A stream head** sealed with an older key is always ignored. The header already vouches
  for that part of the stream.
- If a device finds an old-key record where its own next batch should go, it starts a new
  stream.

### Batches, kind 3

A **stream** is one installation's sequence of changes. It has a random 16-byte id. A
device starts a new one after it joins, restores or reinstalls, or can't prove where it
stopped.

```text
body = stream[16] ‖ seq u64 ‖ previous link[32]
     ‖ needs_count u16 ‖ (stream[16] ‖ seq u64) … ‖ data_version u32 ‖ data
link = SHA-256(lp("kafkade/v1/link") ‖ lp(app_id) ‖ library_id ‖ body)
```

- `seq` starts at 1 with no gaps. The first previous link is zeros.
- `needs` lists what must be applied first from *other* streams: one entry for each stream,
  with its highest `seq`, sorted by stream, at most 1,024. A device that would need more must refuse to seal, never shorten the list.
- `data` and `data_version` belong to the app. Each change inside needs its own identity,
  so that applying it twice does nothing.
- A link covers the body, not the encrypted bytes, so it survives a key change.
- Along a stream, `key_version` never goes down.

A gap is shown as "waiting", never skipped. A link that doesn't match, or a second
batch with the same `seq` and different content, stops the stream.

### Stream head, kind 4

```text
stream[16] ‖ seq u64 ‖ link[32]
```

Written after the batch it names. It shows other devices that something is missing. It
isn't what makes a batch count.

A newer head must point further along the same chain: `seq` never goes down, and once the
batches up to it are known, the link must match theirs. After a key change, each stream
writes its next head with the new key and the next generation.

### Files and snapshots, kind 5

Photos and other large content are split into chunks:

```text
body           = file_id[16] ‖ index u32 ‖ count u32 ‖ data
file reference = file_id[16] ‖ size u64 ‖ SHA-256 of the whole file[32]
```

- Every chunk except the last has exactly 512,000 bytes of data. The last has 1 to
  512,000. A file has 1 to 1,024 chunks, so at most 524,288,000 bytes.
- `index` runs from 0 to `count` − 1, and the file is the chunks in that order. `count` is
  `size` divided by 512,000, rounded up, and `size` is at least 1.
- The reference travels inside a batch or the header. The
  finished file must match its size and hash before it is used.
- Every upload uses a new random `file_id`. If the saved chunks are lost, start again
  with a new one.
- Upload all chunks before the batch or header that refers to them.

A **snapshot** is a file that lets a new device start without replaying everything:

```text
position_count u16 ‖ (stream[16] ‖ seq u64 ‖ link[32]) … ‖ data_version u32 ‖ data
```

Positions are sorted by stream, at most 4,096. Each stream continues after its position.

- **A new snapshot must include every stream in the one it replaces.** Each is at the same
  position with the same link, or later in the same chain. A device that knows the earlier
  positions checks that none goes back and that equal positions have equal links. It also
  checks the chain in between if those batches still exist. If they were deleted, it relies
  on the header, as a new device does.
- It never contains ignored or set-aside changes.
- Save the new header first, only if `h` hasn't changed. Only after that may the old
  snapshot, and batches at or below the new positions, be deleted. Their absence then
  isn't a gap, and `needs` that name them count as met.
- **A device that still needs a deleted batch** must take the snapshot first. It checks the
  snapshot, then installs its content and positions in one step, keeping its own unsent
  changes to publish afterwards. How they combine is the app's rule. An app may drop unsent
  changes older than a limit it documents, if it tells the person.
- A checkpoint below a stream's position counts as reached, because the header vouches
  for the snapshot. At the same position, the links must match.

## Recovery

### The code

30 characters in six groups, such as `7K3QF-9XWMB-2TRHC-V84ND-PA6EJ-5GZ1S` (an example
of the shape, not a valid code).

```text
150 bits = code_version (2 bits, = 0) ‖ secret (128 random bits) ‖ check (20 bits)
check    = first 20 bits of SHA-256(lp("kafkade/v1/recovery-check") ‖ code_version u8 ‖ secret)
```

- Letters and digits are Crockford base32, `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, highest
  bits first.
- When a person types it: ignore spaces and dashes, accept any case, read `O` as `0`, and `I` or
  `L` as `1`. Refuse anything else, including `U`.
- The check misses about one typo in a million. It isn't proof that the code is right:
  only opening the library is.

| Problem | Message |
| --- | --- |
| Wrong length or character | "Check the code" |
| Code version isn't 0 | "This code needs a newer version of the app" |
| The check fails | "There's a typing error" |
| It opens nothing | "This code doesn't open this library" |

### Recovery QR code

The same code, for scanning instead of typing. It contains exactly these 40 characters:

```text
KAFKADE:R:<the 30 characters, in capitals, without dashes>
```

- It uses QR's alphanumeric mode and highest error correction (level H), so a logo can sit
  in the middle. That makes a grid of 33 by 33.
- **The app draws it.** Dark squares on a light background, with a clear margin of 4
  squares. The logo is the app's own. Every design must be tested by scanning it.
- The app accepts only this exact form, with none of the leniency for typing, then checks
  the version and check characters.
- The written code is always shown beside it, for a device without a camera.
- **It can only be shown when the code is made**, because devices don't keep the code. The
  app offers to print or save it then. To get another one later, make a new code.
- The app warns that a photo or screenshot of it works like the code itself, and may be
  copied to a photo library in the cloud.
- People should scan it inside the app. Another scanner may offer to search the web for the
  text, which would give the code away.

### Device QR code

A quicker way to add a device while another one is at hand. The device that
is already set up shows its root key, and the new one scans it:

```text
KAFKADE:K:<Crockford base32 of the key item, without padding>
```

- It works after a key change too, so the recovery code can stay locked away.
- Nothing is sent, and no public-key cryptography is involved.
- It uses QR's alphanumeric mode and capitals, highest bits first. Unused bits at the end are
  zero, and the length must be exactly that of a key item.
- **Whoever sees it can read synced data**, if they can also reach the person's iCloud. So it
  appears only after Face ID, Touch ID or the passcode, and is never saved, printed or
  shared. It disappears after 60 seconds, when the app leaves the screen, or when the
  system reports that the screen is being recorded, mirrored or shared.
- Standard only. A Protected device always needs the password or the recovery code.

The scanning device checks, in this order, and saves nothing until all of it passes:

1. The marker, version, length, app, and policy 1.
2. The library. A new device needs `p` in this person's own iCloud to name it. A device that
   already belongs to a library needs the same `library_id`, and a `key_version` no lower
   than it has seen.
3. The key opens `h`, and `key_version` is the same in both. Compare
   `key_version` with the one at the start of `h` before trying to open it. If `h` is newer,
   the QR code is out of date: ask for a new one.
4. `key_sharing` in `h`, which decides how the key is stored.

So a QR code from someone else can't bring a person into a library that isn't in their own
iCloud.

- It uses error correction level H as well. Its grid is 49 by 49 for a four-letter app
  id, and at most 57 by 57.

### How the QR codes look

![Three recovery QR codes with rounded dark lines, a red dot in each corner square and an app icon in the middle](images/recovery-qr.png)

*Made-up code, shown for kora, fond and ldgr.*

Both QR codes use one design, so every app looks like part of the same family:

| Part | Rule |
| --- | --- |
| Background | Paper `#FFFCF0`, in dark mode too |
| Squares | Ink `#1C1B1A`. Neighbours in a row join into one line with round ends |
| Corner squares | A rounded ink ring with an ember dot, `#AF3029` |
| Middle | The app's own icon, in a clear space of 7 by 7 squares, or 9 by 9 in a device QR code |
| Margin | At least 4 squares of paper on every side |

The kafkade beetle isn't used, because it is never part of an app's mark. Shared code
supplies only the text. Each app draws the image.

The design scans in software when small, blurred, tilted or grey. It hasn't been tested
with real cameras or in print yet.

### From code to key, Standard

A Protected library uses its [recovery slot](#protected-the-key-header) instead.

```text
identity  = derive(secret, empty salt, "kafkade/v1/recovery-identity", empty)
recipient = the age post-quantum recipient for that 32-byte identity, as text
```

The age file that carries the key is encrypted to that recipient only, in age's binary
form. age adds an extra entry with a random name ending in `-grease`. Readers need exactly
one `mlkem768x25519` entry, refuse any `scrypt`, `X25519` or SSH entry, and ignore names
they don't know, as age requires. It contains:

```text
policy u8 ‖ lp(app_id) ‖ library_id[16] ‖ key_version u32 ‖ made_at u32 ‖ key[32]
```

`key` is the root key, `policy` is 1, and `made_at` is the record's generation. The body of
record `r` is the file and nothing else.

Record `r` can't use the root key, because the person recovering doesn't have it. It is
an ordinary sealed record with two differences:

- Its record key is `derive(recipient text, empty salt, "kafkade/v1/recovery-record", empty)`.
- `library_id` in its associated data is 16 zero bytes, since it isn't known yet. The
  real one is inside, and must then open the header.

The recipient is public in age's terms, but it is stored only inside encrypted data. The
cloud service therefore can't write a convincing `r`.

### Recovering

First read `p` to find the library's zone. If there is no `p`, there is nothing to recover.

With the code:

1. Check the code. Standard: calculate the identity and recipient.
2. Standard: open `r`, and check the app, policy and versions inside. Protected: check the
   app, policy and versions in `k`, then open its recovery slot and check `mac`.
3. The library inside must be the one the zone is named after. Open `h` with the key. The
   library and `key_version` must match there too.
4. Standard: if this device already belonged to the library and the key is new to it, ask
   [did you change the key?](#did-you-change-the-key) On a brand-new device, show the key check
   from that section, so the person can compare it if another device is at hand.
5. Only then save the key, start a new stream and join.

With the password, on a new Protected device:

1. Fetch `k` and read its `commit`.
2. Use only the synced Keychain header with that same `commit`. Its recovery-only form
   must equal `k`, byte for byte.
3. If it hasn't arrived, say so, and wait or offer the code. **Never try another
   header**, or say that a password matched an old one.
4. Unlock, check `mac` and `h`, then save the key and join.

If any step fails, stop. Never create a library or replace a key.

### Did you change the key?

A removed device knows the recovery recipient. If it can still write to the person's iCloud,
or works with the service, it could publish a false key change with a key of its own. A
device that then accepted the recovery code would seal new changes with that key.

So a device that already belongs to a library never accepts a new key from the code alone:

- It says that the key was changed, and asks whether the person did that.
- It shows the new key's *key check*: the first 15 Crockford characters of the key id, in
  three groups. The person compares it with the one shown on the device that made the
  change. Every set-up device can show it, and it isn't secret.
- **A device QR code needs no comparison**, because it comes straight from a device the
  person trusts. The app suggests it first.
- If no other device is at hand, the app warns, and the person may still go on.
- **If the person didn't change the key, or the key checks differ, the key is refused** and sync
  stays paused. The app says to remove the lost device from the Apple account, then
  [move to a new library](#moving-to-a-new-library) with a new recovery code.

When removing a device, the app also tells the person to remove it from their Apple
account. That takes away its access to iCloud.

### Changing the key or the code, Standard

1. Settle this device's own uploads. If the answer to one is unclear, fetch that record and
   compare. Then fetch and apply everything.
2. If there will be a new code, show it and have the person type it back.
3. Make the new root key. Prepare the new `h`, with the old keys, a checkpoint for every
   stream that has a batch, and both numbers raised. If there is a code, prepare `r` with the new
   `key_version` and its own next generation:
   - **Changing only the key:** use the saved recipient. The person isn't asked for the
     code.
   - **Making a new code:** use the *new* recipient in the header and in both layers of `r`.
     Never use the old one.
4. Save a *change note* in the encrypted database: the new root key and the exact new
   records. If `key_sharing` will be 1, save the synced Keychain item now.
5. Save `h` and `r` together, all or nothing, only if neither has changed since step 1. If
   there was no `r` before, it must still not exist. If there is no code, save only `h`.
   **This is the moment the change counts.**
6. Save the new key on the device and delete the older key items. Settle unsent changes as
   below, then delete the change note.

After a crash or an unclear answer, fetch `h`. Until it is known, upload nothing:

| `h` is | Do this |
| --- | --- |
| The new one | The change counted. Finish step 6 |
| Exactly the old one | Save the same bytes again, or cancel: delete the note |
| Another one with the old `key_version` | The change didn't count. Delete the note and start again at step 1 |
| One with the same `key_version` as the new one, which the new key opens | The change counted, and `h` was replaced again since. Finish step 6 |
| One with the same `key_version` as the new one, which the new key doesn't open | This device lost, and its change didn't count. Delete the note. If a code was just made, tell the person it is void. Then see below |
| One with a higher `key_version` | Not known yet. **Keep the note**, and tell the person to keep any code just made. Get the current key as below. The old keys in `h` then show whether this change counted. Either way, finish step 6 **with the current key and header**, never with the older key from the note. The code is valid if its recipient is the one in `h` |
| Missing or invalid | Keep everything, and pause |

A device that doesn't have the current key can't yet tell whether the other change was real.
It says that **a different key is in iCloud**, and that the person should accept it only if they
also changed the key on another device. It gets that key from iCloud Keychain if allowed,
otherwise by device QR code or code, with [the same question](#did-you-change-the-key).

#### Changes that weren't sent, or came too late

Once a device has the new header, it goes through its own batches above its stream's
checkpoint, in order. It records its progress, so that it can continue after a crash. For
each, it looks for a record with that name in the cloud:

| In the cloud | Do this |
| --- | --- |
| Nothing, and everything in `needs` is accepted | Seal it again with the new key. Its content and link don't change |
| Nothing, but something in `needs` isn't accepted | This batch and all later ones become unsent changes, for a new stream |
| The same content, with the new key | Done already |
| Sealed with an older key | It came too late. This batch and all later ones become unsent changes, for a new stream |
| Other content, with the new key | Two installations share a stream. Stop, and start a new one with these changes |
| No clear answer | Wait, and look again |

A device that has already applied a batch that turns out to be ignored rebuilds its library
from what is accepted, in one step. Its own changes stay, as unsent. Changes from other
devices are set aside, because a removed device might have written them. They are never
republished automatically or put in a snapshot.

Unsent changes are then published in the order they depend on each other, keeping each
change's own identity, with `needs` worked out again. **If one depends on a change that was
set aside, it waits.** It continues when the author republishes that change. Otherwise the
app shows both, and the person may keep the set-aside change as their own, or drop them.

Every device ends up with the accepted batches and its own unsent changes, and nothing else.

**Making a new code always changes the root key as well**, in case someone copied the
old code. A sync service that can't save two records together can't be used.

### Changing them, Protected

A new password or code replaces only its slot, with `revision` raised. The vault key stays
the same, so **older copies still open with the older password or code.** If the key
itself may be known, move to a new library (D5).

In a library that syncs, the change needs a connection and working iCloud Keychain. Offline, it
isn't available. A new code also needs the complete header with the same `commit` as `k`.

1. Fetch `k` and check it. Build the new header on it, with `parent` set to its `commit`.
2. Save the new header on the device as *pending*, then in the synced Keychain.
3. Replace `k` only if it is still the one fetched. **This is the moment the change
   counts.** If `k` has disappeared, stop. Never create it again here.
4. Make the pending header current, then raise the remembered revision. Delete the older
   Keychain item last.

After a crash or an unclear answer, fetch `k` and check it:

| `k` is | Do this |
| --- | --- |
| The pending header | Finish step 4 |
| Still the old one | Discard the pending header and its Keychain item |
| Another valid change | Discard the pending one, adopt that one, and tell the person |
| Missing or invalid | Keep both, keep using the current one, and pause changes |

In a library that has never been synced, there is no `k`. The change counts when the new
header replaces the old one on the device in one atomic step. Before that, the old one is
current; after it, the new one is. A leftover pending file is discarded, and the remembered
revision is raised to match the current header. That header is the one published when
[sync is first turned on](#turning-sync-on-for-the-first-time).

### What each event needs

| Event | Standard | Protected |
| --- | --- | --- |
| New device | Scan or type the code, or scan a device QR code (D10). With iCloud Keychain on, the key arrives by itself | The password with the synced header, or the code |
| All devices lost, sync on | Apple account and the code. With iCloud Keychain on, that can be enough | Apple account and the code, or the password with iCloud Keychain |
| All devices lost, sync off | A backup file and its passphrase | The same |
| Device removed | Change the key, and remove it from the Apple account. By default it can't read anything new from then on. With iCloud Keychain on, only once it has left that Keychain. The other devices then scan or type again | Move to a new library, and remove it from the Apple account |
| Code copied | New code and new key | Move to a new library. A new code alone isn't enough, because an old copy still opens with the old code |
| Everything lost | Nobody can recover it, and the app says so | The same |

## Backup file

A backup is an ordinary binary age file with the extension `.age`. Inside is a tar
archive. After `age -d`, ordinary tools can read it without the app.

### Outside

- Exactly one passphrase entry and no other recipient. No text ("armored") form.
- The passphrase is UTF-8 after Unicode NFC, at most 1,024 bytes. To make a backup it needs at
  least 12 Unicode scalar values.
- Writers set the scrypt work factor to exactly 18, which uses 256 MiB. They must not
  let the library choose, because a fast Mac could pick more than an iPhone can open.
- Readers refuse a factor above 18 before doing any work. They accept a lower one, since
  another tool may have written the file.
- **Before reading further**, readers refuse an age header over 4 KiB, or a file that is too
  large. The largest size in bytes is the app's content limit, plus 1,024 for each file the app
  allows, plus one hundredth of the content limit rounded down, plus 1,048,576. That covers tar and age's own overhead. After the last
  chunk, the file must end.

### Inside

The tar archive uses the plain POSIX `ustar` form, with regular files only.

1. `manifest.json` comes first, at most 16 MiB.
2. Then the files it lists, in the same order.
3. Then two empty blocks, and nothing else.

Names have at most 100 characters: one or more parts made of `a-z`, `0-9`, `.`, `_` and `-`,
separated by single `/`. No part is empty or starts with a dot, no name appears twice, and
`manifest.json` isn't listed.

In each tar header, the type is `0`, the prefix and link name are empty, and the checksum is
right. A size is plain octal, so a file is smaller than 8 GiB. Writers set mode 0600, and
zero for owner, group and time. Readers ignore those four.

```json
{
  "format": "kafkade-backup",
  "version": 0,
  "app": "example",
  "app_version": "1.2.0",
  "data_version": 4,
  "created": "2026-12-25T19:30:00Z",
  "counts": { "items": 120 },
  "files": [
    { "name": "data/items.json", "size": 48211, "sha256": "…" }
  ]
}
```

- All these keys are required, and no others are allowed. Repeated keys are refused.
- The manifest is UTF-8 JSON without a byte order mark, at most 4 levels deep. Spacing and key
  order don't matter. `version`, `data_version`, `size` and the values in `counts` are whole
  numbers from 0 to 2^53 − 1, written without a fraction or exponent. The rest are text.
- `sha256` is exactly 64 lowercase hexadecimal characters. `created` has exactly the form
  shown, in UTC.
- At most 100,000 files, or fewer if the app says so. Each app sets a maximum content size, which counts the manifest
  and the files but not tar's padding. The reader stops as soon as a file or the total goes
  over what was declared or allowed. A writer refuses to make a backup over the same
  limits.
- The app defines the files, and `counts` for the things a person would miss.
- **Everything comes from one moment.** Files, hashes and counts are read from a single
  consistent view of the library. An edit made meanwhile is either fully in or fully out.

**A backup must never contain** database, root or vault keys, a password slot, a recovery
code or recipient, or sync progress. App content that works like a password, such as a
private feed address, is content and stays in.

### Restoring

1. Check the limits, then decrypt into a new encrypted library beside the current one.
   Decrypted data never touches the disk unencrypted.
2. Read to the end. age only proves that a file is complete at its last chunk, so nothing
   counts before that.
3. Check every size, hash and count, then the app's own rules.
4. Ask for confirmation, then switch in one step. Until then the current library is
   untouched.

A restored library has new keys, no stream and **no link to sync**. A Protected library
asks for a new password and makes a new recovery code. If sync is turned on later, it
becomes a new library, so an old backup can't undo newer changes.

A wrong passphrase and a damaged file give the same message.

## Local library

The database is SQLCipher 4 with a raw 32-byte key. The [design](design.md#safe-opening)
has the rules for opening it safely.

Beside it is a small key check, to help tell a wrong key from a damaged file:

```text
"KCHK" ‖ version u8 ‖ salt[16] ‖ derive(database key, salt, "kafkade/v1/key-check", empty)
```

It is a file beside the database, named after the database's file with `.kchk` added, such
as `library.db.kchk`. The database's journal files are SQLite's own: `-journal`, `-wal` and
`-shm` added to the same name. These five are the **library's files**: if any of them is
there, a library is there.

While working, the store uses two temporary names, each followed by 16 random hexadecimal
digits: `.creating-` for a database being created, with its own `-journal`, and `.kchk.tmp-`
for a key check being written, such as `library.db.creating-0123456789abcdef`. Only these
exact names are **leftovers**, and they are never a library. Creating removes the first kind,
and writing a key check removes the second.

Beside them, `.lease` added to the database's name, such as `library.db.lease`, is the
**lease's file**: an empty file whose system lock lets one process on the device at a time
decide about the library. It is neither a library file nor a leftover. The store never reads a
library through it, and removes it only when it removes the library, last, and only while no one
else holds the lease.

**Names beside a library.** The store's names are exactly these: the five library files, the
two kinds of leftover, and the lease's file. Every other name in a library's folder is the
app's, so an app keeps its own files there, such as `library.db.khdr`. A new store name is a
change to this format, which checks it against the names apps use.

| Key check | Database | Result |
| --- | --- | --- |
| Matches | Opens | Open |
| Matches | Doesn't open | Probably damaged. Keep it, and offer a backup |
| Doesn't match | Opens | Open, and say the key check needs repair |
| Doesn't match | Doesn't open | Probably the wrong key |
| Missing or unreadable | Opens | Open, and say the key check needs repair |
| Missing or unreadable | Doesn't open | Unknown: wrong key or damage |

It is a hint. **No row allows creating, resetting or replacing a library.**

**Creating.** A new library is built and migrated under a temporary name, to the step the app
names, and only then appears at its path, in one step, followed by its key check. A library at
the path has always reached that step. If creating stops before then, only leftovers remain.
If it stops after, the library is there and opening says whether its key check needs repair.
An app creates at one path one at a time.

An app may give its first rows to creating: rows it needs before it can use the library, such
as the device's identity. Creating writes them in their own transaction after the migrations and
before the library appears, so a library at the path has them too. If writing them fails, or
changes the library's marks, temporary storage or key, nothing appears. Writing them can't
change the journal format: SQLite keeps it inside the transaction.

**Inspecting.** An app can ask what is at a library's path: which library files and leftovers
are there, the key check's state, whether a journal must be repaired, and the database's
`application_id`, `user_version` and journal format, rollback or write-ahead log. With no
connection to the library open in the app's own process, inspecting changes no file; with one,
SQLite may record a read mark in the log's index, and nothing else changes. Inspecting and
opening rely on the app serializing its launch: nothing else, in any process or connection,
writes to the library, checkpoints or recovers it, changes its journal format, or creates or
removes its journal files during the call. **An app serializes it by holding the library's
lease**: exclusively while it inspects, creates, repairs or removes the library, and shared
while it has the library open. Taking the lease needs no key, so a Protected app holds it
before unlocking. The lease holds between processes on one device, not across devices. Neither
inspecting nor opening opens the database file except through SQLite, so a connection the app
already holds keeps its locks.

**Removing.** An app removes a library while it holds the library's lease exclusively, after
closing its own connections and removing its own files. The store removes the database first, then
its journal files and key check, then the leftovers, and last the lease's file; if the app asks, it
then removes the folder, only if it is empty. A stop at any point leaves no library that opens;
while any library file remains, creating is refused, and removing again finishes. Removing needs no
key and never removes any other name.

**Opening after a rollback.** Opening reports the database's header, read together with the
key's proof and after any repair, so it is the header the repair restored. An app that
inspected a library whose rollback journal must be rolled back, and that can only tell whether
it accepts the library from that header, opens with repair allowed and decides then. If it
refuses, the rollback is the only change, and opening said it was made: the library reads as
its last commit, though its bytes differ. With a key check that doesn't match, nothing is
rolled back.

**Reusing a saved key.** An app may save a new key before creating, so that a library never
exists without it. If creating stops, the app may reuse that key for the next attempt
**exactly when inspecting, after the failed attempt, finds none of the library's files**;
leftovers don't count. Otherwise it opens or refuses, and never creates. Whether a saved key
could belong to a library somewhere else, such as one restored from a backup or synced, is
the app's rule.

SQLCipher doesn't encrypt SQLite's temporary storage, so every connection to a library keeps it in memory.

## Versions

| Format | Marker | Changes when |
| --- | --- | --- |
| Sealed record and its bodies | `KREC` | Any byte or rule changes |
| Key item | `KKEY` | The same |
| Key header | `KHDR` | The same |
| Key check | `KCHK` | The same |
| Pointer | `KPTR` | The same |
| Backup | `kafkade-backup` | The same. An age change counts too |
| Recovery code | First 2 bits | The code or its derivation changes |
| App data | `data_version` | The app decides |

- **Until Phase 4 the version is 0**, except in the recovery code, which always starts at
  0. Such data is for tests only. Drafts may change without a new number, so nothing
  written before then is promised to open. At the end of Phase 4 it becomes 1, the vectors
  are made again, and version 0 is refused (D7).
- `v1` in the labels is part of a fixed text, and doesn't follow this number.
- A newer version is **unsupported**: kept and left alone. It is never treated as damage. A
  retired draft is refused, and also left alone.
- After version 1, any change needs a new number, a migration, new vectors and the
  maintainer's approval.
- Renaming a crate or module never changes a label or marker.

## Records that must be refused

Each row becomes at least one test vector, with one thing wrong and the exact result
expected. Vectors must be made by one program and checked by another that shares no
code with it. Seals use fixed test nonces and made-up data.

There must also be valid vectors for every key, name, padded size, kind, key header form,
code and backup. They must include an `r` with an unknown `-grease` entry, and a backup with
thousands of small files.

### Sealed records

| Id | What is wrong | Result |
| --- | --- | --- |
| S1 | Shorter than 54 bytes, or over 1 MiB | Unreadable |
| S2 | Wrong marker, even with an unknown version | Unreadable |
| S3 | Unknown version, even with an unusual size | Unsupported |
| S4 | A size that isn't one of the ten | Unreadable |
| S5 | Kind 0; kind 1 not named `h`; kind 2 not named `r`; any other kind named `h` or `r` | Unreadable |
| S6 | A reserved kind | Unsupported |
| S7 | Key version 0 or generation 0 | Unreadable |
| S8 | A key version this device doesn't have yet, except in `r` | Waiting for the key |
| S9 | **A record from another app**, with the same root key and library id | Unreadable |
| S10 | A record from another library | Unreadable. An `r` from another library is refused as in C4 or C7 |
| S11 | Moved to another record's name | Unreadable |
| S12 | Kind, key version, generation, nonce, content or tag changed by one bit | Unreadable, unless an earlier step applies |
| S13 | Decrypts, but the body length is 0 or too large | Invalid |
| S14 | Decrypts, but uses a larger padded size than needed | Invalid |
| S15 | Decrypts, but the padding isn't zero | Invalid |
| S16 | Decrypts, but the body has extra or missing bytes | Invalid |
| S17 | Newer data version | Unsupported |
| S18 | Decrypts, but the name doesn't match the body | Invalid |
| S19 | An older generation, or the same one with different bytes | Rolled back |
| S20 | Generation 2 on a batch or file chunk | Invalid |
| S21 | Version 0, once version 1 is final | Unreadable |

### Headers, streams and files

| Id | What is wrong | Result |
| --- | --- | --- |
| H1 | Another policy, app, library, key version or generation inside | Invalid |
| H2 | Old keys missing, repeated or out of order, or different from one this device holds | Invalid |
| H3 | Checkpoints unsorted, repeated or too many | Invalid |
| H4 | A recovery recipient in a Protected header, or one in capitals or with spaces | Invalid |
| H5 | `key_sharing` 2 with no recipient, or a value the policy doesn't allow | Invalid |
| P1 | A pointer to another library, on a device that already has one | Sync pauses, nothing followed |
| P2 | A pointer to a zone whose `h` or `r` names another library | Refused, nothing saved |
| P3 | A pointer from another app, or a newer version | Refused, or unsupported |
| B1 | `seq` 0, or the first previous link isn't zeros | Invalid |
| B2 | The previous link doesn't match | Invalid |
| B3 | Same stream and `seq`, different content, both with the current key | Invalid |
| B4 | `needs` unsorted, repeated, too long or naming its own stream | Invalid |
| B5 | An old-key batch above its stream's checkpoint, or in a stream without one, even if its previous link is also wrong | Ignored and reported |
| B6 | An old-key batch below the checkpoint whose chain doesn't reach the right link | Held, then ignored, never applied |
| B7 | A new-key batch followed by an old-key one in the same stream | Ignored |
| B8 | Current-key batches that reach a checkpoint with a different link | Rolled back |
| B9 | A current-key head with a lower `seq` than one seen, or a link that differs from the chain at that `seq` | Rolled back |
| B10 | Any old-key head, even with a very high generation | Ignored, nothing remembered |
| F1 | A chunk's `count` doesn't match the reference, or `index` isn't below `count` | Invalid |
| F2 | A chunk other than the last isn't 512,000 bytes, or the last isn't the size left over | Invalid |
| F3 | The finished file has the wrong size or hash | Invalid |
| F4 | On a device that knows the earlier snapshot: one that leaves out a stream, goes back, or has another link at the same position | Rolled back |

### Keys and recovery

| Id | What is wrong | Result |
| --- | --- | --- |
| K1 | Argon2id settings outside the limits | Refused before any work |
| K2 | Wrong password, changed slot or changed `mac` | One shared error |
| K3 | Slot contents don't match their hash | The same error |
| K4 | A password or recovery slot from another library, or with a changed `made_at` | The same error |
| K5 | A header older than the one remembered, or the same revision with another commit | Rolled back |
| K6 | A header with password contents, found in the cloud | Refused and reported |
| K7 | A key item from another app or library, or with Protected's policy number | Refused |
| K8 | An older synced header and its old password, when `k` has a newer commit | Refused: wait or use the code |
| K9 | A second header change built on a commit that is no longer current | Refused, the first one stays |
| K10 | A newer `KKEY` or `KHDR` version | Unsupported |
| C1 | One wrong character, or two neighbours swapped | Typing error |
| C2 | Wrong length, or a `U` | Check the code |
| C3 | Code version 1, 2 or 3 | Newer app needed |
| C4 | A correct code from another app or library | Doesn't open this library |
| C5 | In `r`, an age file with a second `mlkem768x25519` entry, or any `scrypt`, `X25519` or SSH entry. | Refused |
| C6 | In `r`, the app, policy, library, key version or `made_at` inside doesn't match | Refused |
| C7 | An `r` that opens but whose key doesn't open `h` | Refused, nothing saved |
| C8 | The old code used on the current `r` or `k`, after a new code was made | Doesn't open this library |
| C9 | A QR code with another prefix, small letters, or extra characters | Refused: not a recovery code |
| C10 | A device QR code from another app or library, with the wrong length or unused bits set, or whose key doesn't open `h` | Refused, nothing saved |
| C11 | A device QR code made before the last key change | Refused: out of date |
| C12 | A new key from the code, on a device that already belongs to the library, when the person says no or the key checks differ | Refused, sync stays paused |

The C1 vectors use fixed examples that the check is known to catch.

### Backups

| Id | What is wrong | Result |
| --- | --- | --- |
| A1 | Work factor 19 | Refused before any work |
| A2 | Not a passphrase file, more than one entry, or the text form | Refused |
| A3 | Wrong passphrase, changed bytes, cut short, or extra bytes at the end | One shared error |
| A4 | Newer version | Unsupported |
| A5 | Another app's backup | Refused, naming neither app's content |
| A6 | The manifest is missing, not first, too large, too deep, or has repeated or unknown keys, or a wrong type | Refused |
| A7 | A link, folder or special file, an extended tar header, or a prefix that isn't empty | Refused |
| A8 | A name with an empty part, a part that starts with a dot, capitals, or used twice | Refused |
| A9 | A file missing, extra, out of order, or with the wrong size or hash | Refused |
| A10 | More data than declared or allowed | Stopped at the limit |
| A11 | Counts don't match what was restored | Refused, current library untouched |
| A12 | An age header over 4 KiB, or a file over the limit | Refused before any work |

### Local library

Each row is a test that builds the case from made-up data, and checks the exact result and
that no file changed unless the row says so. There are no committed library files: SQLCipher
salts every file at random.

| Id | What is wrong | Result |
| --- | --- | --- |
| L1 | The database code isn't SQLCipher, or this build can't give it a key | Unsafe database code, before any file is touched |
| L2 | SQLCipher older than the minimum | The same |
| L3 | A crypto provider other than the one the app names | The same |
| L4 | No database at the path, even with a key check or journal beside it | Not found, nothing created |
| L5 | An empty file | Not an encrypted library |
| L6 | An unencrypted SQLite database | Not an encrypted library |
| L7 | A wrong key, and a key check that doesn't match it | Probably the wrong key |
| L8 | Page 1 changed by one bit, and a key check that matches | Probably damaged |
| L9 | A database that doesn't open, and a key check that is missing, unreadable or newer | Wrong key or damage, unknown |
| L10 | A database that opens, and a key check that is missing, unreadable or doesn't match | Open, and say the key check needs repair |
| L11 | A database that opens, and a newer key check | Open, and leave the key check alone |
| L12 | A journal that must be rolled back or recovered before the database can be read | Needs repair |
| L13 | The same, with repair allowed and a key check that matches | Open, repaired |
| L14 | The same, with repair allowed and a key check that is missing or doesn't match | Needs repair, nothing repaired |
| L15 | Another connection holds the database | Busy |
| L16 | Creating where the database, a journal file or the key check exists | Refused |
| L17 | Repairing a newer key check | Refused, left alone |
| L18 | Repairing a key check that already matches | Refused |
| L19 | Database code whose temporary storage is always a file, or that doesn't report that it can be memory | Unsafe database code, before any file is touched |
| L20 | A connection that doesn't report temporary storage in memory after it was asked for it | Unsafe database code. Opening changes nothing, and creating leaves nothing |
| L21 | Inspecting any state, with no connection to the library open in the same process: no library, leftovers only, a library in either journal format with or without its log and index, a stray journal or log, each kind of leftover beside a library | Reported exactly; no file changed and none left behind |
| L22 | Inspecting a library whose journal must be rolled back, or whose log has no index | Needs repair, with the reason; no file changed |
| L23 | Creating, stopped before the library appears, at any step, including part way through the migrations | None of the library's files at the path; only leftovers, which the next creation removes |
| L24 | Creating, stopped after the library appears and before its key check is written | A library at the creation step that opens, and says its key check needs repair |
| L25 | Creating with a migration step that fails | The step is reported; nothing appears at the path |
| L26 | Creating with an invalid migration set, a step of 0, or a step past the set's last | Refused before any file is touched |
| L27 | Opening a library in write-ahead-log format with a stray rollback journal and no log | Its read-only check creates and changes nothing; a refusal it makes leaves every file as it was |
| L28 | Opening or inspecting a library that a connection in the same process holds | That connection keeps its locks: another process still finds the library busy |
| L29 | Opening with repair allowed and a matching key check, a library whose rollback journal must be rolled back and whose restored header is newer than the app's set, another set's, or unmarked | Open, repaired, with that header; the app refuses. The rollback is the only change, and the library reads as its last commit |
| L30 | Opening any library, with or without a repair | The header reported is the one read together with the key's proof, after any repair |
| L31 | Migrating, or asking how far a library has migrated, while another connection holds a lock past the wait | Busy, naming the step if one had started; no step applied |
| L32 | Taking a library's lease exclusively while another holder, in this process or another, has it either way | Busy once the app's wait runs out; nothing changes |
| L33 | Taking the lease shared while others hold it shared | Every one holds it |
| L34 | A process holding the lease is killed | The lease is free; nothing to clean up |
| L35 | The lease's file beside a library, or alone | Not a library file and not a leftover: inspecting doesn't report it, creating doesn't refuse it, and only removing the library removes it (L39) |
| L36 | Taking the lease where the library's folder doesn't exist | Refused; nothing is created |
| L37 | Sorting a library's folder that holds library files, leftovers, the lease's file, app files and look-alike names | Each name in exactly one group; only exact store names are the store's |
| L38 | Asking which library files are there without the key | The same answer inspecting gives; no file opened or changed |
| L39 | Removing a library under its lease held exclusively, with its library files, leftovers, the lease's file, app files and look-alike names beside it | Every store name is gone, the lease's file last; every other name is left as it was |
| L40 | Removing where none of the library's files is there, with or without leftovers and the lease's file | Reported as no library; the leftovers and the lease's file are gone |
| L41 | Removing, stopped after any step | Nothing opens as the library; creating is refused while any library file remains; removing again leaves no store name |
| L42 | Removing with the lease held shared | Refused before anything changes |
| L43 | Removing while another process waits for the lease, or takes it at any step | Never two holders of the lease on the path; the other process ends busy, refused because the folder is gone, or holding the lease on the file at the path, with no library there |
| L44 | Removing with the folder to go, when anything but the store's names is in it | The folder and every other name stay; reported kept |
| L45 | Removing where a store name is a link, or a folder | A link is removed as a link, and nothing it points to changes; a folder stops the removal there, reported, with nothing after it touched |
| L46 | Creating with first rows, stopped at any step, including while they are written | None of the library's files at the path and only leftovers; or the library with every first row |
| L47 | Creating with first rows whose writing fails | The app's failure, unchanged; nothing appears at the path |
| L48 | Creating with first rows whose writing ends the transaction, or changes the library's marks or temporary storage | Refused with what changed; nothing appears at the path |
| L49 | Creating with first rows whose writing changes the library's key | Refused; nothing appears at the path |
| L50 | Creating with first rows whose writing tries to change the journal format | The journal format stays as it was; the library appears with the rows |

L13 and L29 are the rows where a library's files change: that is the repair. L39 to L41 remove
them: that is the removal. Taking the lease may create the lease's file and nothing else.

On Windows, a library that another connection holds in exclusive locking mode is reported as
needing repair rather than busy (L15), and no file changes; with repair allowed, opening it for
writing reports busy. Such a holder keeps the log's index in memory, so the library looks like a
log without its index, and the read-only check refuses that before SQLite opens anything.

## Limits of the protection

**What a sync service can see:** that the account uses the app, record names, kinds, key
versions, generations, padded sizes, how many records there are and when they change. It sees
the library id, but not what is in it. A stream head keeps its name, so it can tell how
often each installation syncs. For Protected libraries it also sees the key header's app id,
revisions, commits, dates, encrypted recovery slot, and the hash of the encrypted password
slot. It never sees content, titles or exact sizes.

**What this can't prevent:**

- **A new device can't tell that it was given an old but complete copy.** It has seen
  nothing before. An existing device can.
- A service can hide the newest records from a device that never saw them, or delete
  everything. Backups are the answer to that.
- **Standard:** by default, someone who takes over the Apple account still needs the recovery
  code or one of the devices. If iCloud Keychain was turned on, they can read synced data.
- **By default, losing every device and the code loses the synced data.** A backup file is
  then the only way back.
- **Protected:** someone who has the synced key header can try passwords offline. Argon2id
  slows that down, but the password's strength matters.
- **A removed device keeps what it already had.** While it is still signed in to the Apple
  account, it can also delete or replace cloud records on its own. That can stop sync, but
  not reveal anything new.
- It also knows the recovery recipient, so it could offer a false key to someone using the
  code. A device that already belongs to the library [asks first](#did-you-change-the-key). A
  brand-new device has nothing to compare with, unless another device is at hand.
- **In a Protected library, a removed device keeps the vault key.** It can read and write
  until the person moves to a new library or removes it from the Apple account.
- All of a person's devices share one key, so a record doesn't prove which device wrote it.
- Someone who has a backup file can try passphrases on it forever.

## What changes in each app

Nothing changes until the maintainer approves it in that app.

| App | Kept | Changed |
| --- | --- | --- |
| kora | A device-only database key; versioned root key; a post-quantum recovery key; key changes without the code; refusing older keys; no key means no new library | Key not in iCloud Keychain by default, so a recovery code is needed for sync; shorter code; records also tied to app, library and generation; names calculated instead of random; no key derived for backups, and none before sync is on |
| ldgr | Password-wrapped key only; password slot never in the cloud; pinned headers; recovery without iCloud Keychain; no key change in place; streams in order | 128-bit code instead of 256, still with a secret-key slot; XChaCha20-Poly1305 instead of AES-GCM; what a batch needs is now hidden; the registry becomes a simple pointer; backups no longer include the key header, and open only with their own passphrase (R-12, and the backup part of R-17) |
| fond | The way records are framed, and stopping at the first failed check; linked batches; stream heads; detecting rollback; starting new streams | New devices no longer join by themselves by default; no cipher field, and new kinds; SHA-256 instead of BLAKE3; padding; photos in chunks without their own keys; key changes become possible; 30-character code instead of 90; age backups |
| rook | age backups with limits; restore beside the current library | Archive layout; fixed work factor |
| toku, brega, kento, pildora | | As listed in the [roadmap](roadmap.md#accepted-decisions-this-reopens) |

## Review and approval

Questions for the outside review in Phase 4:

1. In Standard, is it sound to derive age's 32-byte post-quantum identity with HKDF from
   128 random bits?
2. Is it sound to key record `r` from the recipient, and to use a zero library id there?
3. Can a record be moved, relabelled or replayed in a way these checks miss?
4. Does the checkpoint rule, with republished changes, really stop changes made with an
   old key, including when two devices change the key at once?
5. Can the order in "Changing the key" ever leave a code or device unable to open the
   library?
6. Is the [position on quantum computers and AI](#quantum-computers-and-ai) right, and is
   ML-KEM-768 enough inside the outer layer (D8)? Are the limits on the device
   QR code (D10) enough?
7. Is the answer to a [false key change](#did-you-change-the-key) good enough?
8. Is anything here more than the apps need?

Still to be measured or proved: how the iPhone and Mac cameras treat each QR design, Argon2id
and scrypt at 256 MiB on the slowest supported iPhone, and CloudKit saving two records all or
nothing on real devices.

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | D1 to D11 | Accepted by the maintainer |
| 2026-12-25 | First critique, by an AI reviewer | 9 issues found and corrected. A second pass confirmed those and found 7 more points, also corrected |
| 2026-12-25 | Second-model review | Two reviewers, each covering one half. GPT-6.3 Astra: completeness, consistency and crash recovery. It declined to assess the cryptography. Gemini 4 Neon: safety of the design. All blocking findings were corrected. Both ended with nothing blocking. It was a review by AI models, not an outside audit |
| 2026-12-25 | Format accepted as a whole | Approved by the maintainer, at version 0. Changes from here need the maintainer's approval |
| 2026-12-26 | Key header `created_ms` | Clarified as the time each revision was made, approved by the maintainer ([spec 004](../specs/004-crypt-keys/plan.md) Q1) |
| 2026-12-27 | Field widths | Clarified: fields in `derive`'s `extra` and in the slots' associated data keep their layout widths, `key_version` is `u32`, and "empty" is no bytes. Approved by the maintainer ([spec 004](../specs/004-crypt-keys/plan.md) revision 4). The format's bytes don't change |
