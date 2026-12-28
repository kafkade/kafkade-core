//! Every case in vectors/crypt/v0.json that the public interface can run, through kafkade-testkit's vector helper
//! (spec 008). Cases that need fixed random bytes, and the `derive` cases, whose function is crate-private, are
//! checked byte for byte inside the crate (src/vector_tests.rs); here, the vaults they made must also open.

use kafkade_crypt::{
    AppId, CodeError, CryptError, DatabaseKey, HashingSettings, KeyCheck, KeyCheckResult,
    KeyHeader, LibraryId, NewPassword, Password, RecoveryCode, Remembered, VaultKey,
};
use kafkade_testkit::vectors::{Case, Fields, Route, VectorFile};
use serde_json::{Value, json};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/crypt/v0.json");
const FORMAT: &str = "kafkade-crypt test vectors";

fn vectors() -> Vec<Value> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/crypt/v0.json"
    ))
    .expect("vectors/crypt/v0.json");
    let all: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(all["format_version"], 0);
    all["cases"].as_array().expect("cases").clone()
}

fn hex(v: &Value) -> Vec<u8> {
    let s = v.as_str().expect("hex string");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn s<'a>(i: &Fields<'a, '_>, k: &str) -> &'a str {
    i.str(k)
}

fn n(i: &Fields<'_, '_>, k: &str) -> u32 {
    u32::try_from(i[k].as_u64().unwrap_or_else(|| panic!("{k}"))).expect("u32")
}

fn key32(v: &Value) -> [u8; 32] {
    hex(v).try_into().expect("32 bytes")
}

fn err(e: CryptError) -> Value {
    json!({ "error": format!("{e:?}") })
}

fn code_err(e: CodeError) -> Value {
    json!({ "error": format!("{e:?}") })
}

fn ok() -> Value {
    json!({ "ok": true })
}

fn app(i: &Fields<'_, '_>) -> AppId {
    AppId::new(s(i, "app_id")).expect("valid app id")
}

/// Runs one case and returns what this implementation finds, in the shape of `expect`.
fn run(c: &Case<'_>) -> Value {
    let i = &c.input();
    match c.op() {
        "app_id" => AppId::new(s(i, "app_id")).map_or_else(err, |_| ok()),
        "new_password" => NewPassword::new(s(i, "password")).map_or_else(err, |_| ok()),
        "password" => Password::new(s(i, "password")).map_or_else(err, |_| ok()),
        "settings" => {
            HashingSettings::new(n(i, "m_kib"), n(i, "t"), n(i, "p")).map_or_else(err, |_| ok())
        }
        "database_key" => {
            let library = LibraryId::from_bytes(hex(&i["library_id"]).try_into().unwrap());
            let key = VaultKey::from_bytes(&key32(&i["vault_key"])).database_key(&app(i), &library);
            json!({ "database_key": to_hex(key.expose()) })
        }
        "key_check_compare" => {
            let key = DatabaseKey::from_bytes(&key32(&i["key"]));
            let result = match KeyCheck::compare(&hex(&i["key_check"]), &key, &app(i)) {
                KeyCheckResult::Matches => "Matches",
                KeyCheckResult::DoesntMatch => "DoesntMatch",
                KeyCheckResult::Unreadable => "Unreadable",
                KeyCheckResult::Unsupported => "Unsupported",
            };
            json!({ "result": result })
        }
        "code_read_typed" => RecoveryCode::read_typed(s(i, "text"))
            .map_or_else(code_err, |code| json!({ "secret": secret_of(&code) })),
        "code_read_qr" => RecoveryCode::read_qr(s(i, "text"))
            .map_or_else(code_err, |code| json!({ "secret": secret_of(&code) })),
        "read" => {
            let bytes = hex(&i["header"]);
            let read = if i["cloud"].as_bool().unwrap_or(false) {
                KeyHeader::read_from_cloud(&bytes, &app(i))
            } else {
                KeyHeader::read(&bytes, &app(i))
            };
            read.map_or_else(err, |h| {
                json!({
                    "library_id": to_hex(h.library_id().as_bytes()),
                    "revision": h.revision(),
                    "commit": to_hex(&h.commit()),
                    "complete": h.is_complete(),
                })
            })
        }
        "unlock_password" => {
            let a = app(i);
            let password = match Password::new(s(i, "password")) {
                Ok(p) => p,
                Err(e) => return err(e),
            };
            match KeyHeader::read(&hex(&i["header"]), &a) {
                Err(e) => err(e),
                Ok(h) => h
                    .unlock_with_password(&a, &password)
                    .map_or_else(err, |k| json!({ "vault_key": to_hex(k.expose()) })),
            }
        }
        "unlock_code" => {
            let a = app(i);
            match KeyHeader::read(&hex(&i["header"]), &a) {
                Err(e) => err(e),
                Ok(h) => match RecoveryCode::read_typed(s(i, "code")) {
                    Err(e) => code_err(e),
                    Ok(code) => h
                        .unlock_with_code(&a, &code)
                        .map_or_else(err, |k| json!({ "vault_key": to_hex(k.expose()) })),
                },
            }
        }
        "with_new_password" => {
            let a = app(i);
            let password = match NewPassword::new(s(i, "password")) {
                Ok(p) => p,
                Err(e) => return err(e),
            };
            let settings =
                HashingSettings::new(n(i, "m_kib"), n(i, "t"), n(i, "p")).expect("valid");
            let h = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
            let vault_key = VaultKey::from_bytes(&key32(&i["vault_key"]));
            h.with_new_password(
                &a,
                &vault_key,
                &password,
                settings,
                i["changed_ms"].as_u64().unwrap(),
            )
            .map_or_else(err, |_| panic!("{} should have been refused", c.id()))
        }
        "with_new_code" => {
            let a = app(i);
            let h = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
            let vault_key = VaultKey::from_bytes(&key32(&i["vault_key"]));
            h.with_new_code(&a, &vault_key, i["changed_ms"].as_u64().unwrap())
                .map_or_else(err, |_| panic!("{} should have been refused", c.id()))
        }
        "check_not_older" => {
            let h = KeyHeader::read(&hex(&i["header"]), &app(i)).expect("readable");
            let remembered = Remembered {
                revision: n(i, "revision"),
                commit: hex(&i["commit"]).try_into().unwrap(),
            };
            h.check_not_older(&remembered).map_or_else(err, |_| ok())
        }
        "check_builds_on" => {
            let a = app(i);
            let h = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
            let current = KeyHeader::read(&hex(&i["current"]), &a).expect("readable");
            h.check_builds_on(&current).map_or_else(err, |_| ok())
        }
        other => panic!("{other} cases are routed to src/vector_tests.rs"),
    }
}

/// The secret, for comparison: the QR text's 30 characters decode to it, so compare through the vectors' own
/// secret by reading it back from the display form.
fn secret_of(code: &RecoveryCode) -> String {
    // The secret is the 128 bits after the 2-bit version: rebuild them from the 30 Crockford symbols.
    const ALPHABET: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let qr = code.qr_text();
    let mut bits = Vec::with_capacity(150);
    for ch in qr["KAFKADE:R:".len()..].chars() {
        let v = ALPHABET.find(ch).expect("Crockford");
        bits.extend((0..5).rev().map(|b| (v >> b) & 1));
    }
    let bytes: Vec<u8> = bits[2..130]
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |acc, &b| (acc << 1) | b as u8))
        .collect();
    to_hex(&bytes)
}

/// A created vault's header must unlock with its password and its code, to its vault key and database key.
fn check_created(c: &Case<'_>) {
    let i = &c.input();
    let e = &c.expect();
    let a = app(i);
    let header = KeyHeader::read(&hex(&e["complete"]), &a).expect("readable");
    assert!(header.is_complete());
    assert_eq!(to_hex(&header.recovery_only()), e["recovery_only"]);
    let password = Password::new(s(i, "password")).unwrap();
    let vault_key = header.unlock_with_password(&a, &password).expect("unlocks");
    assert_eq!(to_hex(vault_key.expose()), e["vault_key"]);
    let code = RecoveryCode::read_typed(s(e, "code")).unwrap();
    assert_eq!(
        to_hex(header.unlock_with_code(&a, &code).expect("opens").expose()),
        e["vault_key"]
    );
    assert_eq!(
        to_hex(vault_key.database_key(&a, &header.library_id()).expose()),
        e["database_key"]
    );
}

fn route(c: &Case<'_>) -> Route {
    if c.has_random() || c.op() == "derive" {
        Route::Elsewhere(
            "needs fixed random bytes or a crate-private function: src/vector_tests.rs",
        )
    } else {
        Route::Run
    }
}

#[test]
fn every_vector_agrees() {
    let file = VectorFile::load(PATH, FORMAT, 0).expect("vectors/crypt/v0.json");
    let ran = file.run(route, |c| {
        let found = run(c);
        let expected = c.expect().all();
        if found == expected {
            Ok(())
        } else {
            Err(format!("expected {expected}, found {found}"))
        }
    });
    // The rest, 23, run in src/vector_tests.rs; together they are every case.
    assert_eq!(ran.ran.len(), 124);
    assert_eq!(ran.elsewhere.len(), 23);
    assert_eq!(file.len(), 147);
}

/// The vaults the format's `create_vault` cases made open with their password and their code.
#[test]
fn created_vaults_open_through_the_public_interface() {
    let file = VectorFile::load(PATH, FORMAT, 0).expect("vectors/crypt/v0.json");
    let created: Vec<Case<'_>> = file.cases().filter(|c| c.op() == "create_vault").collect();
    assert_eq!(created.len(), 5);
    for c in &created {
        check_created(c);
    }
}

/// Changing any byte of a valid key header, in either form, or of a key check, must be refused: a broken check
/// can't pass silently. Uses the code, and the slot's hash, so no change needs Argon2id.
#[test]
fn changing_any_byte_is_refused() {
    let all = vectors();
    let mut headers = Vec::new();
    for c in &all {
        match c["op"].as_str().unwrap() {
            "create_vault" if c["input"]["app_id"] == "test-app" => {
                let code = RecoveryCode::read_typed(c["expect"]["code"].as_str().unwrap()).unwrap();
                headers.push((hex(&c["expect"]["complete"]), code));
                let code = RecoveryCode::read_typed(c["expect"]["code"].as_str().unwrap()).unwrap();
                headers.push((hex(&c["expect"]["recovery_only"]), code));
            }
            _ => {}
        }
    }
    assert!(headers.len() >= 6);
    let a = AppId::new("test-app").unwrap();
    let anything = Password::new("not the password").unwrap();
    for (bytes, code) in &headers {
        for i in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[i] ^= 0x01;
            let Ok(h) = KeyHeader::read(&changed, &a) else {
                continue;
            };
            if h.unlock_with_code(&a, code).is_err() {
                continue;
            }
            // Only the password slot's contents are outside `mac`; its hash, which `mac` covers, must catch them
            // before any hashing.
            let err = h.unlock_with_password(&a, &anything).unwrap_err();
            assert!(
                matches!(
                    err,
                    CryptError::UnlockFailed | CryptError::SettingsOutOfLimits
                ),
                "byte {i}: {err:?}"
            );
            assert!(
                h.is_complete(),
                "byte {i} of a recovery-only header was accepted"
            );
        }
    }
    for c in all
        .iter()
        .filter(|c| c["op"] == "key_check_compare" && c["expect"]["result"] == "Matches")
    {
        let bytes = hex(&c["input"]["key_check"]);
        let key = DatabaseKey::from_bytes(&key32(&c["input"]["key"]));
        for i in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[i] ^= 0x01;
            assert_ne!(
                KeyCheck::compare(
                    &changed,
                    &key,
                    &AppId::new(c["input"]["app_id"].as_str().unwrap()).unwrap()
                ),
                KeyCheckResult::Matches,
                "byte {i}"
            );
        }
    }
}
