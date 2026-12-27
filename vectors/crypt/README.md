# Test vectors for kafkade-crypt

`v0.json` holds the cases every implementation of the [vault format](../../docs/vault-format.md)'s keys must agree
on: key derivation, app ids, database keys, key checks, recovery codes and the Protected key header. Format version 0,
for test data only. All data is made up.

## Two programs

The format requires vectors "made by one program and checked by another that shares no code with it":

- **`make.py`** writes `v0.json`. It is Python, using PyNaCl (libsodium) for XChaCha20-Poly1305, argon2-cffi (the
  reference Argon2) for Argon2id, and the standard library for SHA-256, HMAC, HKDF, Unicode NFC and Crockford base32.
- **The Rust tests** in `crates/kafkade-crypt` read the same file and must agree with every case, refusals included.

The shape of the file, the order random bytes are drawn in, and the encodings are in
[spec 004's vector contract](../../specs/004-crypt-keys/contracts/vectors.md).

## Making and checking

```bash
python3.13 -m venv .venv
.venv/bin/pip install --require-hashes -r vectors/requirements.txt
.venv/bin/python vectors/crypt/make.py > vectors/crypt/v0.json   # write
.venv/bin/python vectors/crypt/make.py --check vectors/crypt/v0.json   # confirm every case
cargo test --locked -p kafkade-crypt   # the Rust side
```

Running `make.py` again must produce the same bytes; CI fails on any difference.
