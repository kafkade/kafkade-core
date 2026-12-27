#!/usr/bin/env python3
"""Makes and checks the kafkade-crypt test vectors (vectors/crypt/v0.json).

This is the second program the vault format asks for: it is written from docs/vault-format.md alone and
shares no code with the Rust crate. Primitives come from PyNaCl (XChaCha20-Poly1305), argon2-cffi
(Argon2id) and the standard library (SHA-256, HMAC, HKDF, NFC). All data is made up.

    make.py            print the vectors as JSON
    make.py --check F  recompute every case in F and fail on any difference
"""

import hashlib
import hmac
import json
import sys
import unicodedata

import argon2.low_level as argon2
import nacl.bindings as sodium
import nacl.exceptions

FORMAT_VERSION = 0
KEY_VERSION = 1
POLICY_PROTECTED = 2
LIMITS = {"m_kib": (131072, 262144), "t": (3, 10), "p": (1, 4)}
DEFAULT_SETTINGS = (131072, 3, 1)
CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"


class Refused(Exception):
    """A refusal, named as in specs/004-crypt-keys/contracts/crypt.md."""

    def __init__(self, name):
        super().__init__(name)
        self.name = name


# --- Encoding --------------------------------------------------------------------------------------------

def u8(n):
    return n.to_bytes(1, "big")


def u32(n):
    return n.to_bytes(4, "big")


def u64(n):
    return n.to_bytes(8, "big")


def lp(x):
    assert len(x) <= 255
    return u8(len(x)) + x


def hkdf_sha256(ikm, salt, info, length=32):
    prk = hmac.new(salt if salt else b"\x00" * 32, ikm, hashlib.sha256).digest()
    out, block, counter = b"", b"", 1
    while len(out) < length:
        block = hmac.new(prk, block + info + u8(counter), hashlib.sha256).digest()
        out += block
        counter += 1
    return out[:length]


def derive(key, salt, label, app_id, extra):
    return hkdf_sha256(key, salt, lp(label.encode()) + lp(app_id.encode()) + extra)


def xchacha_seal(key, nonce, aad, plaintext):
    return sodium.crypto_aead_xchacha20poly1305_ietf_encrypt(plaintext, aad, nonce, key)


def xchacha_open(key, nonce, aad, sealed):
    try:
        return sodium.crypto_aead_xchacha20poly1305_ietf_decrypt(sealed, aad, nonce, key)
    except nacl.exceptions.CryptoError:
        return None


def argon2id(password, salt, m_kib, t, p):
    return argon2.hash_secret_raw(
        secret=password, salt=salt, time_cost=t, memory_cost=m_kib, parallelism=p,
        hash_len=32, type=argon2.Type.ID, version=0x13,
    )


class Draws:
    """Fixed random bytes, taken in the order contracts/vectors.md lists."""

    def __init__(self, data):
        self.data, self.used = data, 0

    def take(self, n):
        out = self.data[self.used:self.used + n]
        assert len(out) == n, "the fixed random bytes ran out"
        self.used += n
        return out

    def done(self):
        assert self.used == len(self.data), "fixed random bytes were left over"


def made_up(label, n):
    """Deterministic made-up bytes, so the file is the same every run."""
    out, i = b"", 0
    while len(out) < n:
        out += hashlib.sha256(f"kafkade-crypt test vectors/{label}/{i}".encode()).digest()
        i += 1
    return out[:n]


# --- App ids ---------------------------------------------------------------------------------------------

def check_app_id(app_id):
    ok = 1 <= len(app_id) <= 32 and all(c in "abcdefghijklmnopqrstuvwxyz0123456789-" for c in app_id)
    if not ok:
        raise Refused("InvalidAppId")


# --- Passwords and settings ------------------------------------------------------------------------------

def password_bytes(text, new):
    nfc = unicodedata.normalize("NFC", text)
    data = nfc.encode("utf-8")
    if len(data) > 1024:
        raise Refused("PasswordTooLong")
    if new and len(nfc) < 12:
        raise Refused("PasswordTooShort")
    return data


def check_settings(m_kib, t, p):
    for name, value in (("m_kib", m_kib), ("t", t), ("p", p)):
        low, high = LIMITS[name]
        if not low <= value <= high:
            raise Refused("SettingsOutOfLimits")


# --- Keys and key check ----------------------------------------------------------------------------------

def database_key(app_id, library_id, vault_key):
    return derive(vault_key, library_id, "kafkade/v1/database", app_id, u32(KEY_VERSION))


def key_check_make(app_id, key, draws):
    salt = draws.take(16)
    return b"KCHK" + u8(FORMAT_VERSION) + salt + derive(key, salt, "kafkade/v1/key-check", app_id, b"")


def key_check_compare(app_id, key, data):
    if len(data) < 4 or data[:4] != b"KCHK":
        return "Unreadable"
    if len(data) >= 5 and data[4] > FORMAT_VERSION:
        return "Unsupported"
    if len(data) != 4 + 1 + 16 + 32 or data[4] != FORMAT_VERSION:
        return "Unreadable"
    salt, value = data[5:21], data[21:]
    expected = derive(key, salt, "kafkade/v1/key-check", app_id, b"")
    return "Matches" if hmac.compare_digest(expected, value) else "DoesntMatch"


# --- Recovery code ---------------------------------------------------------------------------------------

def code_check_bits(version, secret):
    digest = hashlib.sha256(lp(b"kafkade/v1/recovery-check") + u8(version) + secret).digest()
    return int.from_bytes(digest[:3], "big") >> 4


def code_symbols(version, secret):
    value = (version << 148) | (int.from_bytes(secret, "big") << 20) | code_check_bits(version, secret)
    return "".join(CROCKFORD[(value >> (5 * (29 - i))) & 31] for i in range(30))


def code_display(secret):
    s = code_symbols(0, secret)
    return "-".join(s[i:i + 5] for i in range(0, 30, 5))


def code_qr(secret):
    return "KAFKADE:R:" + code_symbols(0, secret)


def code_from_symbols(symbols):
    value = 0
    for c in symbols:
        value = (value << 5) | CROCKFORD.index(c)
    version = value >> 148
    secret = ((value >> 20) & ((1 << 128) - 1)).to_bytes(16, "big")
    check = value & 0xFFFFF
    if version != 0:
        raise Refused("NewerAppNeeded")
    if check != code_check_bits(version, secret):
        raise Refused("TypingError")
    return secret


def code_read_typed(text):
    symbols = []
    for c in text:
        if c in " -":
            continue
        c = c.upper()
        c = {"O": "0", "I": "1", "L": "1"}.get(c, c)
        if c not in CROCKFORD:
            raise Refused("CheckTheCode")
        symbols.append(c)
    if len(symbols) != 30:
        raise Refused("CheckTheCode")
    return code_from_symbols(symbols)


def code_read_qr(text):
    body = text[10:]
    if len(text) != 40 or text[:10] != "KAFKADE:R:" or any(c not in CROCKFORD for c in body):
        raise Refused("NotARecoveryCode")
    return code_from_symbols(body)


# --- Key header ------------------------------------------------------------------------------------------

def password_aad(app_id, library_id, made_at, m_kib, t, p, salt):
    return (lp(b"kafkade/v1/password-slot") + u8(FORMAT_VERSION) + u8(POLICY_PROTECTED) + lp(app_id.encode())
            + library_id + u32(KEY_VERSION) + u32(made_at) + u32(m_kib) + u32(t) + u32(p) + salt)


def recovery_aad(app_id, library_id, made_at):
    return (lp(b"kafkade/v1/recovery-slot") + u8(FORMAT_VERSION) + u8(POLICY_PROTECTED) + lp(app_id.encode())
            + library_id + u32(KEY_VERSION) + u32(made_at))


def password_contents(app_id, library_id, made_at, vault_key, password, m_kib, t, p, salt, nonce):
    pkey = argon2id(password, salt, m_kib, t, p)
    wrap = derive(pkey, library_id, "kafkade/v1/password-wrap", app_id, u32(KEY_VERSION))
    aad = password_aad(app_id, library_id, made_at, m_kib, t, p, salt)
    return u32(m_kib) + u32(t) + u32(p) + salt + nonce + xchacha_seal(wrap, nonce, aad, vault_key)


def recovery_slot(app_id, library_id, made_at, vault_key, secret, nonce):
    wrap = derive(secret, library_id, "kafkade/v1/recovery-wrap", app_id, u32(KEY_VERSION))
    return u32(made_at) + nonce + xchacha_seal(wrap, nonce, recovery_aad(app_id, library_id, made_at), vault_key)


def header_body(h, complete):
    """The header without `mac`. `h` holds the parsed or built fields."""
    contents = h["contents"] if (complete and h["contents"] is not None) else None
    pslot = u32(h["pw_made_at"]) + h["hash"] + (u8(1) + contents if contents is not None else u8(0))
    return (b"KHDR" + u8(FORMAT_VERSION) + u8(POLICY_PROTECTED) + lp(h["app_id"].encode()) + h["library_id"]
            + u32(KEY_VERSION) + u32(h["revision"]) + h["commit"] + h["parent"] + u64(h["created_ms"])
            + pslot + h["recovery_slot"])


def header_mac(h, vault_key):
    key = derive(vault_key, h["library_id"], "kafkade/v1/header-mac", h["app_id"], u32(KEY_VERSION))
    return hmac.new(key, lp(b"kafkade/v1/key-header") + header_body(h, complete=False), hashlib.sha256).digest()


def header_bytes(h, complete=True):
    return header_body(h, complete) + h["mac"]


def read_header(data, app_id, cloud=False):
    if len(data) < 4 or data[:4] != b"KHDR":
        raise Refused("Unreadable")
    if len(data) >= 5 and data[4] > FORMAT_VERSION:
        raise Refused("Unsupported")
    pos = 4

    def take(n):
        nonlocal pos
        if pos + n > len(data):
            raise Refused("Unreadable")
        out = data[pos:pos + n]
        pos += n
        return out

    version, policy = take(1)[0], take(1)[0]
    app = take(take(1)[0])
    h = {"library_id": take(16)}
    key_version = int.from_bytes(take(4), "big")
    h["revision"] = int.from_bytes(take(4), "big")
    h["commit"], h["parent"] = take(16), take(16)
    h["created_ms"] = int.from_bytes(take(8), "big")
    h["pw_made_at"] = int.from_bytes(take(4), "big")
    h["hash"] = take(32)
    present = take(1)[0]
    if present not in (0, 1):
        raise Refused("Unreadable")
    h["contents"] = take(4 + 4 + 4 + 32 + 24 + 48) if present == 1 else None
    h["recovery_slot"] = take(4 + 24 + 48)
    h["mac"] = take(32)
    if pos != len(data) or version != FORMAT_VERSION:
        raise Refused("Unreadable")
    if policy != POLICY_PROTECTED or app != app_id.encode():
        raise Refused("NotThisApp")
    if key_version != KEY_VERSION or h["revision"] == 0:
        raise Refused("Unreadable")
    if h["revision"] == 1 and h["parent"] != b"\x00" * 16:
        raise Refused("Unreadable")
    if cloud and present == 1:
        raise Refused("PasswordInCloudForm")
    h["app_id"] = app_id
    return h


def unlock_password(data, app_id, password_text):
    h = read_header(data, app_id)
    password = password_bytes(password_text, new=False)
    if h["contents"] is None:
        raise Refused("NeedsCompleteHeader")
    c = h["contents"]
    m_kib, t, p = (int.from_bytes(c[i:i + 4], "big") for i in (0, 4, 8))
    check_settings(m_kib, t, p)
    if not hmac.compare_digest(hashlib.sha256(c).digest(), h["hash"]):
        raise Refused("UnlockFailed")
    salt, nonce, wrapped = c[12:44], c[44:68], c[68:116]
    pkey = argon2id(password, salt, m_kib, t, p)
    wrap = derive(pkey, h["library_id"], "kafkade/v1/password-wrap", app_id, u32(KEY_VERSION))
    vault_key = xchacha_open(wrap, nonce, password_aad(app_id, h["library_id"], h["pw_made_at"], m_kib, t, p, salt),
                             wrapped)
    if vault_key is None or not hmac.compare_digest(header_mac(h, vault_key), h["mac"]):
        raise Refused("UnlockFailed")
    return vault_key


def unlock_code(data, app_id, code_text):
    h = read_header(data, app_id)
    secret = code_read_typed(code_text)
    slot = h["recovery_slot"]
    made_at, nonce, wrapped = int.from_bytes(slot[:4], "big"), slot[4:28], slot[28:]
    wrap = derive(secret, h["library_id"], "kafkade/v1/recovery-wrap", app_id, u32(KEY_VERSION))
    vault_key = xchacha_open(wrap, nonce, recovery_aad(app_id, h["library_id"], made_at), wrapped)
    if vault_key is None or not hmac.compare_digest(header_mac(h, vault_key), h["mac"]):
        raise Refused("CodeDoesntOpen")
    return vault_key


def create_vault(app_id, password_text, settings, created_ms, draws):
    password = password_bytes(password_text, new=True)
    check_settings(*settings)
    library_id, vault_key, secret, commit = draws.take(16), draws.take(32), draws.take(16), draws.take(16)
    salt, pw_nonce, rc_nonce = draws.take(32), draws.take(24), draws.take(24)
    contents = password_contents(app_id, library_id, 1, vault_key, password, *settings, salt, pw_nonce)
    h = {"app_id": app_id, "library_id": library_id, "revision": 1, "commit": commit, "parent": b"\x00" * 16,
         "created_ms": created_ms, "pw_made_at": 1, "hash": hashlib.sha256(contents).digest(),
         "contents": contents, "recovery_slot": recovery_slot(app_id, library_id, 1, vault_key, secret, rc_nonce)}
    h["mac"] = header_mac(h, vault_key)
    return h, vault_key, secret


def next_revision(h):
    # Counters never wrap: at the limit the writer refuses (common rules).
    if h["revision"] == 0xFFFFFFFF:
        raise Refused("LimitReached")
    return h["revision"] + 1


def check_vault_key(h, vault_key):
    if not hmac.compare_digest(header_mac(h, vault_key), h["mac"]):
        raise Refused("UnlockFailed")


def with_new_password(data, app_id, vault_key, password_text, settings, changed_ms, draws):
    h = read_header(data, app_id)
    password = password_bytes(password_text, new=True)
    check_settings(*settings)
    check_vault_key(h, vault_key)
    revision = next_revision(h)
    commit, salt, nonce = draws.take(16), draws.take(32), draws.take(24)
    contents = password_contents(app_id, h["library_id"], revision, vault_key, password, *settings, salt, nonce)
    n = dict(h, revision=revision, commit=commit, parent=h["commit"], created_ms=changed_ms, pw_made_at=revision,
             hash=hashlib.sha256(contents).digest(), contents=contents)
    n["mac"] = header_mac(n, vault_key)
    return n


def with_new_code(data, app_id, vault_key, changed_ms, draws):
    h = read_header(data, app_id)
    if h["contents"] is None:
        raise Refused("NeedsCompleteHeader")
    check_vault_key(h, vault_key)
    revision = next_revision(h)
    secret, commit, nonce = draws.take(16), draws.take(16), draws.take(24)
    n = dict(h, revision=revision, commit=commit, parent=h["commit"], created_ms=changed_ms,
             recovery_slot=recovery_slot(app_id, h["library_id"], revision, vault_key, secret, nonce))
    n["mac"] = header_mac(n, vault_key)
    return n, secret


def check_not_older(h, revision, commit):
    if h["revision"] < revision or (h["revision"] == revision and h["commit"] != commit):
        raise Refused("RolledBack")


def check_builds_on(h, current):
    if (h["library_id"] != current["library_id"] or h["parent"] != current["commit"]
            or h["revision"] != current["revision"] + 1):
        raise Refused("NotCurrent")


# --- Running one case ------------------------------------------------------------------------------------

def run(case):
    """Recomputes a case's `expect` from its `op`, `input` and `random`."""
    op, i = case["op"], case["input"]
    draws = Draws(bytes.fromhex(case.get("random", "")))
    b = bytes.fromhex
    try:
        if op == "derive":
            out = {"out": derive(b(i["key"]), b(i["salt"]), i["label"], i["app_id"], b(i["extra"])).hex()}
        elif op == "app_id":
            check_app_id(i["app_id"])
            out = {"ok": True}
        elif op == "new_password":
            password_bytes(i["password"], new=True)
            out = {"ok": True}
        elif op == "password":
            password_bytes(i["password"], new=False)
            out = {"ok": True}
        elif op == "settings":
            check_settings(i["m_kib"], i["t"], i["p"])
            out = {"ok": True}
        elif op == "database_key":
            out = {"database_key": database_key(i["app_id"], b(i["library_id"]), b(i["vault_key"])).hex()}
        elif op == "key_check_make":
            out = {"key_check": key_check_make(i["app_id"], b(i["key"]), draws).hex()}
        elif op == "key_check_compare":
            out = {"result": key_check_compare(i["app_id"], b(i["key"]), b(i["key_check"]))}
        elif op == "code_generate":
            secret = draws.take(16)
            out = {"display": code_display(secret), "qr": code_qr(secret)}
        elif op == "code_read_typed":
            out = {"secret": code_read_typed(i["text"]).hex()}
        elif op == "code_read_qr":
            out = {"secret": code_read_qr(i["text"]).hex()}
        elif op == "create_vault":
            h, vault_key, secret = create_vault(i["app_id"], i["password"], (i["m_kib"], i["t"], i["p"]),
                                                i["created_ms"], draws)
            out = {"library_id": h["library_id"].hex(), "vault_key": vault_key.hex(), "code": code_display(secret),
                   "complete": header_bytes(h).hex(), "recovery_only": header_bytes(h, complete=False).hex(),
                   "database_key": database_key(i["app_id"], h["library_id"], vault_key).hex()}
        elif op == "read":
            h = read_header(b(i["header"]), i["app_id"], cloud=i.get("cloud", False))
            out = {"library_id": h["library_id"].hex(), "revision": h["revision"], "commit": h["commit"].hex(),
                   "complete": h["contents"] is not None}
        elif op == "unlock_password":
            out = {"vault_key": unlock_password(b(i["header"]), i["app_id"], i["password"]).hex()}
        elif op == "unlock_code":
            out = {"vault_key": unlock_code(b(i["header"]), i["app_id"], i["code"]).hex()}
        elif op == "with_new_password":
            n = with_new_password(b(i["header"]), i["app_id"], b(i["vault_key"]), i["password"],
                                  (i["m_kib"], i["t"], i["p"]), i["changed_ms"], draws)
            out = {"header": header_bytes(n).hex()}
        elif op == "with_new_code":
            n, secret = with_new_code(b(i["header"]), i["app_id"], b(i["vault_key"]), i["changed_ms"], draws)
            out = {"header": header_bytes(n).hex(), "code": code_display(secret)}
        elif op == "check_not_older":
            check_not_older(read_header(b(i["header"]), i["app_id"]), i["revision"], b(i["commit"]))
            out = {"ok": True}
        elif op == "check_builds_on":
            check_builds_on(read_header(b(i["header"]), i["app_id"]), read_header(b(i["current"]), i["app_id"]))
            out = {"ok": True}
        else:
            raise AssertionError(f"unknown op {op}")
    except Refused as refused:
        return {"error": refused.name}
    draws.done()
    return out


# --- The cases -------------------------------------------------------------------------------------------

APP, OTHER_APP = "test-app", "other-app"
PW1, PW2 = "made-up passphrase 1", "made-up passphrase 2"


def case(cases, group, cid, op, inputs, random=b"", covers=None):
    c = {"id": f"{group}/{cid}", "op": op}
    if covers:
        c["covers"] = covers
    c["input"] = inputs
    if random:
        c["random"] = random.hex()
    c["expect"] = run(c)
    cases.append(c)
    return c


def flip(hex_bytes, index):
    data = bytearray(bytes.fromhex(hex_bytes))
    data[index] ^= 0x01
    return data.hex()


def make():
    cases = []
    key = made_up("key", 32)

    # derive
    for label in ("kafkade/v1/database", "kafkade/v1/key-check", "kafkade/v1/header-mac",
                  "kafkade/v1/password-wrap", "kafkade/v1/recovery-wrap"):
        for app in (APP, OTHER_APP):
            case(cases, "derive", f"{label.split('/')[-1]}-{app}", "derive",
                 {"key": key.hex(), "salt": made_up("salt", 16).hex(), "label": label, "app_id": app,
                  "extra": u32(1).hex()})
    case(cases, "derive", "empty-salt-and-extra", "derive",
         {"key": key.hex(), "salt": "", "label": "kafkade/v1/key-check", "app_id": APP, "extra": ""})

    # app ids
    for cid, app in (("shortest", "a"), ("longest", "a" * 32), ("digits-and-dash", "app-2"), ("empty", ""),
                     ("too-long", "a" * 33), ("capital", "Test-app"), ("space", "test app"),
                     ("underscore", "test_app")):
        case(cases, "app_id", cid, "app_id", {"app_id": app})

    # database key
    lib = made_up("library", 16)
    case(cases, "database_key", "protected", "database_key",
         {"app_id": APP, "library_id": lib.hex(), "vault_key": made_up("vault", 32).hex()})
    case(cases, "database_key", "protected-other-app", "database_key",
         {"app_id": OTHER_APP, "library_id": lib.hex(), "vault_key": made_up("vault", 32).hex()})

    # key check
    dbk = made_up("database key", 32)
    kc = case(cases, "key_check", "make", "key_check_make", {"app_id": APP, "key": dbk.hex()},
              random=made_up("kc salt", 16))["expect"]["key_check"]
    other = made_up("other key", 32).hex()
    longer = kc + "00"
    v1 = kc[:8] + "01" + kc[10:]
    for cid, k, data in (("matches", dbk.hex(), kc), ("another-key", other, kc), ("another-app", None, kc),
                         ("wrong-marker", dbk.hex(), "4b43484c" + kc[8:]), ("short", dbk.hex(), kc[:-2]),
                         ("extra-byte", dbk.hex(), longer), ("version-1", dbk.hex(), v1),
                         ("version-1-short", dbk.hex(), v1[:12]), ("only-marker", dbk.hex(), kc[:8])):
        case(cases, "key_check", cid, "key_check_compare",
             {"app_id": OTHER_APP if k is None else APP, "key": dbk.hex() if k is None else k, "key_check": data})

    # recovery codes
    secret = made_up("code secret", 16)
    gen = case(cases, "recovery_code", "generate", "code_generate", {}, random=secret)["expect"]
    display, qr = gen["display"], gen["qr"]
    plain = display.replace("-", "")
    case(cases, "recovery_code", "zeros", "code_generate", {}, random=b"\x00" * 16)
    case(cases, "recovery_code", "ones", "code_generate", {}, random=b"\xff" * 16)
    typed = [("display", display), ("no-dashes", plain), ("small-letters", display.lower()),
             ("spaces", " ".join(plain[i:i + 5] for i in range(0, 30, 5)))]
    o_code = next(c for c in (code_display(made_up(f"zero-code-{n}", 16)) for n in range(200)) if "0" in c)
    typed.append(("letter-o-for-zero", o_code.replace("0", "O")))
    one_code = next(c for c in (code_display(made_up(f"one-code-{n}", 16)) for n in range(200)) if "1" in c)
    typed += [("letter-i-for-one", one_code.replace("1", "I")), ("letter-l-for-one", one_code.replace("1", "l"))]
    for cid, text in typed:
        case(cases, "recovery_code", f"typed-{cid}", "code_read_typed", {"text": text})
    caught = 0
    for pos in range(1, 30):
        for sym in CROCKFORD:
            if caught >= 6 or sym == plain[pos]:
                continue
            wrong = plain[:pos] + sym + plain[pos + 1:]
            try:
                code_read_typed(wrong)
            except Refused as r:
                if r.name == "TypingError":
                    case(cases, "recovery_code", f"C1-substitution-{pos}", "code_read_typed", {"text": wrong},
                         covers="C1")
                    caught += 1
                    break
    # The first character holds the code's version, which is read before the check, so a mistake there can read
    # as a newer code. C1 uses examples the check is known to catch (format: "Records that must be refused").
    swaps = 0
    for pos in range(1, 29):
        if swaps >= 4 or plain[pos] == plain[pos + 1]:
            continue
        swapped = plain[:pos] + plain[pos + 1] + plain[pos] + plain[pos + 2:]
        case(cases, "recovery_code", f"C1-swap-{pos}", "code_read_typed", {"text": swapped}, covers="C1")
        swaps += 1
    for cid, text in (("too-short", plain[:-1]), ("too-long", plain + "0"), ("letter-u", "U" + plain[1:]),
                      ("other-character", "*" + plain[1:])):
        case(cases, "recovery_code", f"C2-{cid}", "code_read_typed", {"text": text}, covers="C2")
    for version in (1, 2, 3):
        case(cases, "recovery_code", f"C3-version-{version}", "code_read_typed",
             {"text": code_symbols(version, secret)}, covers="C3")
    for cid, text in (("exact", qr),):
        case(cases, "recovery_code", f"qr-{cid}", "code_read_qr", {"text": text})
    for cid, text in (("other-prefix", "KAFKADE:K:" + plain), ("small-letters", qr.lower()),
                      ("extra-character", qr + "0"), ("too-short", qr[:-1]), ("dashes", "KAFKADE:R:" + display),
                      ("letter-o", qr[:10] + "O" + qr[11:])):
        case(cases, "recovery_code", f"C9-{cid}", "code_read_qr", {"text": text}, covers="C9")

    # passwords and settings
    for cid, text in (("12-characters", "a" * 12), ("11-characters", "a" * 11), ("1024-bytes", "a" * 1024),
                      ("1025-bytes", "a" * 1025),
                      ("12-after-nfc", "e\u0301" * 12),
                      ("11-after-nfc-from-22", "e\u0301" * 11),
                      ("1024-after-nfc", "e\u0301" * 512),
                      ("over-1024-before-nfc", "e\u0301" * 400 + "a" * 224)):
        case(cases, "passwords", f"new-{cid}", "new_password", {"password": text})
    case(cases, "passwords", "unlock-short-is-fine", "password", {"password": "short"})
    case(cases, "passwords", "unlock-1025-bytes", "password", {"password": "a" * 1025})
    for cid, s in (("lowest", (131072, 3, 1)), ("highest", (262144, 10, 4)), ("m-low", (131071, 3, 1)),
                   ("m-high", (262145, 3, 1)), ("t-low", (131072, 2, 1)), ("t-high", (131072, 11, 1)),
                   ("p-low", (131072, 3, 0)), ("p-high", (131072, 3, 5))):
        case(cases, "settings", cid, "settings", {"m_kib": s[0], "t": s[1], "p": s[2]},
             covers=None if cid in ("lowest", "highest") else "K1")

    # key headers
    def creation(cid, app, pw, settings, ms):
        return case(cases, "key_header", f"create-{cid}", "create_vault",
                    {"app_id": app, "password": pw, "m_kib": settings[0], "t": settings[1], "p": settings[2],
                     "created_ms": ms},
                    random=made_up(f"create {cid}", 16 + 32 + 16 + 16 + 32 + 24 + 24))["expect"]

    a = creation("lowest", APP, PW1, DEFAULT_SETTINGS, 1798000000000)
    b4 = creation("four-lanes", APP, PW1, (131072, 3, 4), 1798000000001)
    nfc = creation("composed-password", APP, "caf\u00e9 made-up passphrase", DEFAULT_SETTINGS, 1798000000002)
    other_lib = creation("other-library", APP, PW1, DEFAULT_SETTINGS, 1798000000003)
    other_app = creation("other-app", OTHER_APP, PW1, DEFAULT_SETTINGS, 1798000000004)
    full, ro = a["complete"], a["recovery_only"]
    for cid, data, cloud in (("complete", full, False), ("recovery-only", ro, False), ("cloud", ro, True)):
        case(cases, "key_header", f"read-{cid}", "read", {"app_id": APP, "header": data, "cloud": cloud})

    def unlock(cid, data, pw, covers=None, app=APP):
        case(cases, "key_header", f"unlock-{cid}", "unlock_password", {"app_id": app, "header": data, "password": pw},
             covers=covers)

    unlock("lowest", full, PW1)
    unlock("four-lanes", b4["complete"], PW1)
    unlock("decomposed-password", nfc["complete"], "cafe\u0301 made-up passphrase")
    unlock("K2-wrong-password", full, PW2, "K2")

    # The header's byte positions, from the layout.
    app_len = len(APP)
    lib_at = 4 + 1 + 1 + 1 + app_len
    pw_slot_at = lib_at + 16 + 4 + 4 + 16 + 16 + 8
    hash_at, present_at = pw_slot_at + 4, pw_slot_at + 4 + 32
    contents_at = present_at + 1
    recovery_at = contents_at + 116

    def at(data, index):
        return flip(data, index)

    unlock("K3-contents-changed", at(full, contents_at + 12), PW1, "K3")
    unlock("K3-hash-changed", at(full, hash_at), PW1, "K3")
    other_slot = (full[:2 * contents_at] + other_lib["complete"][2 * contents_at:2 * recovery_at]
                  + full[2 * recovery_at:])
    other_slot = other_slot[:2 * hash_at] + other_lib["complete"][2 * hash_at:2 * contents_at] + other_slot[2 * contents_at:]
    unlock("K4-slot-from-another-library", other_slot, PW1, "K4")
    made_at_changed = full[:2 * pw_slot_at] + u32(2).hex() + full[2 * (pw_slot_at + 4):]
    unlock("K4-made-at-changed", made_at_changed, PW1, "K4")
    unlock("mac-changed", at(full, len(bytes.fromhex(full)) - 1), PW1, "K2")
    unlock("revision-changed", full[:2 * (lib_at + 16 + 4)] + u32(7).hex() + full[2 * (lib_at + 16 + 8):], PW1, "K2")
    unlock("recovery-only", ro, PW1)
    for cid, value in (("m-kib-too-low", u32(131071)), ("t-too-high", None), ("p-too-high", None)):
        if cid == "m-kib-too-low":
            bad = full[:2 * contents_at] + value.hex() + full[2 * (contents_at + 4):]
        elif cid == "t-too-high":
            bad = full[:2 * (contents_at + 4)] + u32(11).hex() + full[2 * (contents_at + 8):]
        else:
            bad = full[:2 * (contents_at + 8)] + u32(5).hex() + full[2 * (contents_at + 12):]
        unlock(f"K1-{cid}", bad, PW1, "K1")
    unlock("another-app", other_app["complete"], PW1)
    unlock("password-too-long", full, "a" * 1025)

    def refuse_read(cid, data, covers=None, cloud=False, app=APP):
        case(cases, "key_header", f"read-{cid}", "read", {"app_id": app, "header": data, "cloud": cloud},
             covers=covers)

    refuse_read("K6-complete-from-cloud", full, "K6", cloud=True)
    refuse_read("K10-version-1", full[:8] + "01" + full[10:], "K10")
    refuse_read("K10-version-1-short", full[:8] + "01" + full[10:40], "K10")
    refuse_read("wrong-marker", "4b484452"[:6] + "53" + full[8:])
    refuse_read("policy-1", full[:10] + "01" + full[12:])
    refuse_read("another-app", other_app["complete"])
    refuse_read("present-2", full[:2 * present_at] + "02" + full[2 * present_at + 2:])
    refuse_read("extra-byte", full + "00")
    refuse_read("one-byte-short", full[:-2])
    refuse_read("key-version-2", full[:2 * (lib_at + 16)] + u32(2).hex() + full[2 * (lib_at + 20):])
    refuse_read("revision-0", full[:2 * (lib_at + 20)] + u32(0).hex() + full[2 * (lib_at + 24):])
    parent_at = lib_at + 16 + 4 + 4 + 16
    refuse_read("revision-1-with-a-parent", full[:2 * parent_at] + made_up("parent", 16).hex()
                + full[2 * (parent_at + 16):])

    # recovery codes on headers
    def code_unlock(cid, data, code, covers=None):
        case(cases, "recovery_unlock", cid, "unlock_code", {"app_id": APP, "header": data, "code": code},
             covers=covers)

    code_unlock("complete", full, a["code"])
    code_unlock("recovery-only", ro, a["code"].lower())
    code_unlock("C4-another-library", full, other_lib["code"], "C4")
    code_unlock("K4-recovery-slot-changed", at(full, recovery_at + 30), a["code"], "K4")
    code_unlock("mac-changed", at(full, len(bytes.fromhex(full)) - 1), a["code"], "C4")
    code_unlock("typing-error", full, a["code"][:-1] + ("0" if a["code"][-1] != "0" else "1"))

    # header changes
    def change_pw(cid, data, vk, pw, ms, rnd=True, covers=None, app=APP):
        return case(cases, "header_changes", cid, "with_new_password",
                    {"app_id": app, "header": data, "vault_key": vk, "password": pw, "m_kib": 131072, "t": 3,
                     "p": 1, "changed_ms": ms},
                    random=made_up(f"change {cid}", 16 + 32 + 24) if rnd else b"", covers=covers)["expect"]

    def change_code(cid, data, vk, ms, rnd=True, covers=None):
        return case(cases, "header_changes", cid, "with_new_code",
                    {"app_id": APP, "header": data, "vault_key": vk, "changed_ms": ms},
                    random=made_up(f"code change {cid}", 16 + 16 + 24) if rnd else b"", covers=covers)["expect"]

    r2 = change_pw("new-password", full, a["vault_key"], PW2, 1798000001000)["header"]
    case(cases, "header_changes", "unlock-new-password", "unlock_password",
         {"app_id": APP, "header": r2, "password": PW2})
    case(cases, "header_changes", "old-password-fails", "unlock_password",
         {"app_id": APP, "header": r2, "password": PW1}, covers="K2")
    case(cases, "header_changes", "old-code-still-opens", "unlock_code",
         {"app_id": APP, "header": r2, "code": a["code"]})
    r3e = change_code("new-code", r2, a["vault_key"], 1798000002000)
    r3 = r3e["header"]
    case(cases, "header_changes", "new-code-opens", "unlock_code", {"app_id": APP, "header": r3, "code": r3e["code"]})
    case(cases, "header_changes", "C8-old-code", "unlock_code", {"app_id": APP, "header": r3, "code": a["code"]},
         covers="C8")
    case(cases, "header_changes", "password-kept", "unlock_password", {"app_id": APP, "header": r3, "password": PW2})
    change_pw("from-recovery-only", ro, a["vault_key"], PW2, 1798000003000)
    change_code("new-code-from-recovery-only", ro, a["vault_key"], 1798000004000, rnd=False)
    change_pw("wrong-vault-key", full, other_lib["vault_key"], PW2, 1798000005000, rnd=False)
    change_code("wrong-vault-key-code", full, other_lib["vault_key"], 1798000006000, rnd=False)
    change_pw("new-password-too-short", full, a["vault_key"], "a" * 11, 1798000007000, rnd=False)
    last = read_header(bytes.fromhex(full), APP)
    last.update(revision=0xFFFFFFFF, parent=made_up("last parent", 16))
    last["mac"] = header_mac(last, bytes.fromhex(a["vault_key"]))
    last_hex = header_bytes(last).hex()
    change_pw("at-the-last-revision", last_hex, a["vault_key"], PW2, 1798000008000, rnd=False)
    change_code("code-at-the-last-revision", last_hex, a["vault_key"], 1798000009000, rnd=False)

    def older(cid, data, rev, commit, covers=None):
        case(cases, "header_changes", cid, "check_not_older",
             {"app_id": APP, "header": data, "revision": rev, "commit": commit}, covers=covers)

    commit2 = run({"op": "read", "input": {"app_id": APP, "header": r2}})["commit"]
    commit1 = run({"op": "read", "input": {"app_id": APP, "header": full}})["commit"]
    older("same", r2, 2, commit2)
    older("newer", r3, 2, commit2)
    older("K5-older", full, 2, commit2, "K5")
    older("K5-same-revision-other-commit", r2, 2, commit1, "K5")

    def builds(cid, data, current, covers=None):
        case(cases, "header_changes", cid, "check_builds_on", {"app_id": APP, "header": data, "current": current},
             covers=covers)

    builds("on-current", r2, full)
    builds("K9-on-older", r3, full, "K9")
    builds("K9-other-library", r2, other_lib["complete"], "K9")

    return {
        "format": "kafkade-crypt test vectors",
        "format_version": FORMAT_VERSION,
        "note": "Made by vectors/crypt/make.py. All data is made up. Contract: specs/004-crypt-keys/contracts/vectors.md",
        "cases": cases,
    }


def dump(data):
    return json.dumps(data, indent=1, ensure_ascii=False) + "\n"


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--check":
        with open(sys.argv[2], encoding="utf-8") as f:
            data = json.load(f)
        failures = [c["id"] for c in data["cases"] if run(c) != c["expect"]]
        for cid in failures:
            print(f"mismatch: {cid}", file=sys.stderr)
        print(f"{len(data['cases']) - len(failures)} of {len(data['cases'])} cases confirmed")
        sys.exit(1 if failures else 0)
    if len(sys.argv) != 1:
        sys.exit(__doc__)
    sys.stdout.write(dump(make()))


if __name__ == "__main__":
    main()
