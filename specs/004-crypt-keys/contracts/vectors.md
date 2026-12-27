# Contract: the test vectors

One JSON file, `vectors/crypt/v0.json`, made by the Python program and checked by both programs. All data is made up.
Each case names the vault-format refusal row it covers, if any.

## Groups

| Group | Valid cases | Refusals |
| --- | --- | --- |
| `derive` | Each label in scope, with fixed keys, salts and app ids, including two app ids that must give different keys | |
| `app_id` | Shortest and longest allowed | Empty, 33 characters, a capital, a space |
| `database_key` | Protected derivation from a fixed vault key and library id | |
| `key_check` | Fixed key and salt, and the expected bytes | Another key (doesn't match), wrong marker, short, extra byte (unreadable), version 1 (unsupported) |
| `recovery_code` | Fixed secrets, their 30-character and QR forms, and typed variants: small letters, no dashes, spaces, `O`, `I`, `L` | C1: fixed one-character errors and swaps the check catches. C2: length, `U`. C3: versions 1 to 3. C9: other prefix, small letters, extra characters |
| `key_header` | Created from fixed vault key, library id, salts, nonces, commit, password, settings and time: the complete form, the recovery-only form, `mac` and the database key. Settings at the lowest limits and at `p` = 4. A password with letters that have two Unicode forms | K1: each setting just outside its limit. K2: wrong password. K3: slot changed but hash not. K4: slot from another library, changed `made_at`. K6: complete form from the cloud. K10: version 1. Another app's header. Changed `mac` |
| `recovery_unlock` | The code opens the recovery slot of each valid header | C4: a code from another library. C8: the old code on a header after a new code |
| `header_changes` | A chain: new password, then new code, with fixed randomness | K5: older revision; same revision, other commit. K9: built on a commit that isn't current. A new code from the recovery-only form |

## Shape of one case

```json
{
  "id": "key_header/K2-wrong-password",
  "covers": "K2",
  "input": { "app_id": "test-app", "header": "<hex>", "password": "made-up passphrase 2" },
  "expect": { "error": "UnlockFailed" }
}
```

- Bytes are lowercase hexadecimal. Text is UTF-8 in JSON.
- A valid case gives every output in `expect`, such as `{ "vault_key": "<hex>", "database_key": "<hex>" }`.
- A refusal gives one `error`, named as in [crypt.md](crypt.md), or one `result` for key checks and codes.
- Fixed randomness for creation is listed under `random`, in the order the format draws it.

## Rules

- The Python program writes the file. Run again, it must produce the same bytes; CI fails on any difference.
- Python, run with `--check`, re-reads the file and confirms every case with its own code.
- The Rust tests read the same file and must agree with every case, refusals included.
- App ids in vectors are made up, such as `test-app` and `other-app`. No real app's name appears.
