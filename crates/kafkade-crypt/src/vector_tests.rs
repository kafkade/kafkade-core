//! Byte-for-byte checks of the vectors that need fixed random bytes or crate-private functions, through
//! kafkade-testkit's vector helper (spec 008). The rest run through the public interface in `tests/vectors.rs`.

use crate::random::fixed;
use crate::{
    AppId, DatabaseKey, HashingSettings, KeyCheck, KeyHeader, NewPassword, RecoveryCode, VaultKey,
    create_vault, derive::derive,
};
use kafkade_testkit::vectors::{Case, Fields, Route, VectorFile};
use serde_json::Value;

const VECTORS: &str = include_str!("../../../vectors/crypt/v0.json");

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

fn app(i: &Fields<'_, '_>) -> AppId {
    AppId::new(i.str("app_id")).expect("valid app id")
}

fn random(c: &Case<'_>) -> Vec<u8> {
    hex(c.random())
}

fn key32(v: &Value) -> [u8; 32] {
    hex(v).try_into().expect("32 bytes")
}

fn settings(i: &Fields<'_, '_>) -> HashingSettings {
    let n = |k: &str| u32::try_from(i[k].as_u64().expect("number")).expect("u32");
    HashingSettings::new(n("m_kib"), n("t"), n("p")).expect("valid settings")
}

fn derive_matches(c: &Case<'_>) {
    let i = c.input();
    let out = derive(
        &hex(&i["key"]),
        &hex(&i["salt"]),
        i.str("label"),
        &app(&i),
        &hex(&i["extra"]),
    );
    assert_eq!(to_hex(out.as_ref()), c.expect()["out"]);
}

fn key_check_is_made(c: &Case<'_>) {
    let i = c.input();
    let key = DatabaseKey::from_bytes(&key32(&i["key"]));
    let made = fixed::with_bytes(random(c), || KeyCheck::make(&key, &app(&i))).expect("made");
    assert_eq!(to_hex(&made.to_bytes()), c.expect()["key_check"]);
}

fn recovery_code_is_made(c: &Case<'_>) {
    let code = fixed::with_bytes(random(c), RecoveryCode::generate).expect("made");
    let e = c.expect();
    assert_eq!(code.display().as_str(), e["display"]);
    assert_eq!(code.qr_text().as_str(), e["qr"]);
}

fn vault_is_created(c: &Case<'_>) {
    let i = c.input();
    let password = NewPassword::new(i.str("password")).expect("valid password");
    let a = app(&i);
    let created_ms = i["created_ms"].as_u64().unwrap();
    let vault = fixed::with_bytes(random(c), || {
        create_vault(&a, &password, settings(&i), created_ms)
    })
    .expect("created");
    let e = c.expect();
    assert_eq!(to_hex(vault.library_id.as_bytes()), e["library_id"]);
    assert_eq!(to_hex(vault.vault_key.expose()), e["vault_key"]);
    assert_eq!(vault.code.display().as_str(), e["code"]);
    assert_eq!(to_hex(&vault.header.to_bytes()), e["complete"]);
    assert_eq!(to_hex(&vault.header.recovery_only()), e["recovery_only"]);
    let database_key = vault.vault_key.database_key(&a, &vault.library_id);
    assert_eq!(to_hex(database_key.expose()), e["database_key"]);
}

fn password_is_changed(c: &Case<'_>) {
    let i = c.input();
    let a = app(&i);
    let header = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
    let vault_key = VaultKey::from_bytes(&key32(&i["vault_key"]));
    let password = NewPassword::new(i.str("password")).expect("valid password");
    let changed = fixed::with_bytes(random(c), || {
        header.with_new_password(
            &a,
            &vault_key,
            &password,
            settings(&i),
            i["changed_ms"].as_u64().unwrap(),
        )
    })
    .expect("changed");
    assert_eq!(to_hex(&changed.to_bytes()), c.expect()["header"]);
}

fn code_is_changed(c: &Case<'_>) {
    let i = c.input();
    let a = app(&i);
    let header = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
    let vault_key = VaultKey::from_bytes(&key32(&i["vault_key"]));
    let (changed, code) = fixed::with_bytes(random(c), || {
        header.with_new_code(&a, &vault_key, i["changed_ms"].as_u64().unwrap())
    })
    .expect("changed");
    let e = c.expect();
    assert_eq!(to_hex(&changed.to_bytes()), e["header"]);
    assert_eq!(code.display().as_str(), e["code"]);
}

/// Every case with fixed random bytes, and every `derive` case: 23 of the file's 147. The integration test runs the
/// other 124.
#[test]
fn every_case_with_fixed_bytes_or_a_private_function_agrees() {
    let file =
        VectorFile::parse(VECTORS, "kafkade-crypt test vectors", 0).expect("v0.json is valid");
    let ran = file.run(
        |c| {
            if c.has_random() || c.op() == "derive" {
                Route::Run
            } else {
                Route::Elsewhere("runs through the public interface: tests/vectors.rs")
            }
        },
        |c| {
            match c.op() {
                "derive" => derive_matches(c),
                "key_check_make" => key_check_is_made(c),
                "code_generate" => recovery_code_is_made(c),
                "create_vault" => vault_is_created(c),
                "with_new_password" => password_is_changed(c),
                "with_new_code" => code_is_changed(c),
                other => return Err(format!("no byte-for-byte check for {other}")),
            }
            Ok(())
        },
    );
    assert_eq!(ran.ran.len(), 23);
    assert_eq!(ran.elsewhere.len(), 124);
}
