# Data model: Keys in kafkade-crypt for Phase 1

The byte layouts are in the [vault format](../../docs/vault-format.md); this file doesn't repeat them. It lists what
the package handles, the rules it checks, and how a key header changes over time.

## Values

| Value | What it holds | Rules | Format section |
| --- | --- | --- | --- |
| App id | Text the app supplies | 1 to 32 characters from `a-z`, `0-9` and `-`. The package has no list of apps | [Common rules](../../docs/vault-format.md#common-rules) |
| Library id | 16 random bytes | Made once with the library, never reused | [Common rules](../../docs/vault-format.md#common-rules) |
| Database key | 32 bytes | Standard: random, this device only. Protected: derived from the vault key with `key_version` 1. Wiped after use | [Keys](../../docs/vault-format.md#keys) |
| Vault key | 32 random bytes | Protected only. Never leaves the device unwrapped. Wiped after use | [Keys](../../docs/vault-format.md#keys) |
| Password | Text the person types | NFC first, then both limits on the result: at most 1,024 bytes of UTF-8, and for a new one at least 12 Unicode scalar values. Never kept | [Protected: the key header](../../docs/vault-format.md#protected-the-key-header) |
| Hashing settings | `m_kib`, `t`, `p` for Argon2id | `m_kib` 131,072 to 262,144, `t` 3 to 10, `p` 1 to 4. Checked before any work. Lower limits provisional (spec D2) | [Protected: the key header](../../docs/vault-format.md#protected-the-key-header) |
| Recovery code | Code version, 128 random bits, 20-bit check | Shown as 30 Crockford characters in six groups. Typed input and QR text are read by different rules | [The code](../../docs/vault-format.md#the-code), [Recovery QR code](../../docs/vault-format.md#recovery-qr-code) |
| Key check | `KCHK`, version, salt, derived value | Compared in constant time. A hint only | [Local library](../../docs/vault-format.md#local-library) |
| Key header | `KHDR`, the library's identity, revision, commit, parent, time, two slots, `mac` | Complete form on the device; recovery-only form for the cloud. Both have the same `mac` | [Protected: the key header](../../docs/vault-format.md#protected-the-key-header) |
| Remembered position | The highest `revision` and its `commit` a device has seen | Kept by the app, in the database and a device-only Keychain item. The package only compares | [Protected: the key header](../../docs/vault-format.md#protected-the-key-header) |

Every format here is written at version 0 until [Phase 4](../../docs/roadmap.md#phase-4-fix-the-format-then-real-data)
([versions](../../docs/vault-format.md#versions)). A newer version is reported as unsupported.

## Reading a key header

Checks run in this order, and stop at the first failure.

| Step | Check | Result if it fails |
| --- | --- | --- |
| 1 | It starts with `KHDR` | Unreadable |
| 2 | The version byte is there and isn't newer | There and newer: unsupported (K10), whatever follows. Missing: unreadable |
| 2a | The lengths add up, `present` is 0 or 1, and nothing follows `mac` | Unreadable |
| 3 | Policy is 2, and the app id is this app's | Not this app's header |
| 4 | `key_version` is 1 | Unreadable |
| 5 | From the cloud, `present` is 0 | Refused: password contents in the cloud (K6) |
| 5a | Unlocking with a password: the password slot's contents are present | Needs the complete header |
| 6 | Unlocking with a password: hashing settings within the limits | Refused before any work (K1) |
| 7 | Unlocking with a password: the slot's hash matches its contents | Unlock failed (K3) |
| 8 | The slot opens: password through Argon2id, or code through HKDF | Password: unlock failed (K2, K4). Code: doesn't open this library (C4, C8, K4) |
| 9 | `mac` is right for the opened vault key | The same error as step 8 for that call |

The vault key is returned only after step 9. Each unlock call has one error for steps 7 to 9, with no detail. K3
is refused before hashing, as the format orders, so it is quicker than K2; the error is the same.

## How a key header changes

```text
create        revision 1, random commit, parent = zeros, both slots made at 1
new password  revision n+1, new commit, parent = commit n, new password slot (made_at n+1), recovery slot kept
new code      revision n+1, new commit, parent = commit n, new recovery slot (made_at n+1), password slot kept
```

- The vault key never changes in place (D5). Changing it means a new library, which is the app's flow.
- A new code needs the complete form. A device with only the recovery-only form may set a new password, but not a new
  code.
- Before using a header, the app passes its remembered position. The package refuses an older revision, or the same
  revision with another commit (K5).
- Before saving a change, the app passes the header that is current now. The package refuses a change whose parent
  isn't that header's commit, or whose revision isn't one higher (K9).
- `created_ms` is the time each revision was made, passed in by the app (plan Q1).

## Key check results

| Comparison | Result |
| --- | --- |
| The value matches this key | Matches |
| A well-formed key check, another value | Doesn't match |
| Wrong marker, wrong length or extra bytes | Unreadable |
| The marker, then a version byte that is newer, even if the rest is short | Unsupported |

No result means "make a new library". The app combines the result with whether the database opened, as the format's
table says.
