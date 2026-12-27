//! Byte-for-byte checks of the vectors that need fixed random bytes or crate-private functions. The rest run
//! through the public interface in `tests/vectors.rs`.

use crate::random::fixed;
use crate::{
    AppId, DatabaseKey, HashingSettings, KeyCheck, KeyHeader, NewPassword, RecoveryCode, VaultKey,
    create_vault, derive::derive,
};
use serde_json::Value;

const VECTORS: &str = include_str!("../../../vectors/crypt/v0.json");

fn cases(op: &str) -> Vec<Value> {
    let all: Value = serde_json::from_str(VECTORS).expect("v0.json is JSON");
    let found: Vec<Value> = all["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter(|c| c["op"] == op)
        .cloned()
        .collect();
    assert!(!found.is_empty(), "no {op} cases");
    found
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

fn app(c: &Value) -> AppId {
    AppId::new(c["input"]["app_id"].as_str().expect("app_id")).expect("valid app id")
}

fn random(c: &Value) -> Vec<u8> {
    c.get("random").map(hex).unwrap_or_default()
}

fn key32(v: &Value) -> [u8; 32] {
    hex(v).try_into().expect("32 bytes")
}

fn settings(i: &Value) -> HashingSettings {
    let n = |k: &str| u32::try_from(i[k].as_u64().expect("number")).expect("u32");
    HashingSettings::new(n("m_kib"), n("t"), n("p")).expect("valid settings")
}

#[test]
fn derive_matches_every_vector() {
    for c in cases("derive") {
        let i = &c["input"];
        let out = derive(
            &hex(&i["key"]),
            &hex(&i["salt"]),
            i["label"].as_str().unwrap(),
            &app(&c),
            &hex(&i["extra"]),
        );
        assert_eq!(to_hex(out.as_ref()), c["expect"]["out"], "{}", c["id"]);
    }
}

#[test]
fn key_checks_are_made_byte_for_byte() {
    for c in cases("key_check_make") {
        let key = DatabaseKey::from_bytes(&key32(&c["input"]["key"]));
        let made = fixed::with_bytes(random(&c), || KeyCheck::make(&key, &app(&c))).expect("made");
        assert_eq!(
            to_hex(&made.to_bytes()),
            c["expect"]["key_check"],
            "{}",
            c["id"]
        );
    }
}

#[test]
fn recovery_codes_are_made_byte_for_byte() {
    for c in cases("code_generate") {
        let code = fixed::with_bytes(random(&c), RecoveryCode::generate).expect("made");
        assert_eq!(
            code.display().as_str(),
            c["expect"]["display"],
            "{}",
            c["id"]
        );
        assert_eq!(code.qr_text().as_str(), c["expect"]["qr"], "{}", c["id"]);
    }
}

#[test]
fn vaults_are_created_byte_for_byte() {
    for c in cases("create_vault") {
        let i = &c["input"];
        let password = NewPassword::new(i["password"].as_str().unwrap()).expect("valid password");
        let a = app(&c);
        let created_ms = i["created_ms"].as_u64().unwrap();
        let vault = fixed::with_bytes(random(&c), || {
            create_vault(&a, &password, settings(i), created_ms)
        })
        .expect("created");
        let e = &c["expect"];
        assert_eq!(
            to_hex(vault.library_id.as_bytes()),
            e["library_id"],
            "{}",
            c["id"]
        );
        assert_eq!(
            to_hex(vault.vault_key.expose()),
            e["vault_key"],
            "{}",
            c["id"]
        );
        assert_eq!(vault.code.display().as_str(), e["code"], "{}", c["id"]);
        assert_eq!(
            to_hex(&vault.header.to_bytes()),
            e["complete"],
            "{}",
            c["id"]
        );
        assert_eq!(
            to_hex(&vault.header.recovery_only()),
            e["recovery_only"],
            "{}",
            c["id"]
        );
        let database_key = vault.vault_key.database_key(&a, &vault.library_id);
        assert_eq!(
            to_hex(database_key.expose()),
            e["database_key"],
            "{}",
            c["id"]
        );
    }
}

#[test]
fn header_changes_are_made_byte_for_byte() {
    for c in cases("with_new_password")
        .into_iter()
        .filter(|c| c["expect"].get("header").is_some())
    {
        let i = &c["input"];
        let a = app(&c);
        let header = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
        let vault_key = VaultKey::from_bytes(&key32(&i["vault_key"]));
        let password = NewPassword::new(i["password"].as_str().unwrap()).expect("valid password");
        let changed = fixed::with_bytes(random(&c), || {
            header.with_new_password(
                &a,
                &vault_key,
                &password,
                settings(i),
                i["changed_ms"].as_u64().unwrap(),
            )
        })
        .expect("changed");
        assert_eq!(
            to_hex(&changed.to_bytes()),
            c["expect"]["header"],
            "{}",
            c["id"]
        );
    }
    for c in cases("with_new_code")
        .into_iter()
        .filter(|c| c["expect"].get("header").is_some())
    {
        let i = &c["input"];
        let a = app(&c);
        let header = KeyHeader::read(&hex(&i["header"]), &a).expect("readable");
        let vault_key = VaultKey::from_bytes(&key32(&i["vault_key"]));
        let (changed, code) = fixed::with_bytes(random(&c), || {
            header.with_new_code(&a, &vault_key, i["changed_ms"].as_u64().unwrap())
        })
        .expect("changed");
        assert_eq!(
            to_hex(&changed.to_bytes()),
            c["expect"]["header"],
            "{}",
            c["id"]
        );
        assert_eq!(code.display().as_str(), c["expect"]["code"], "{}", c["id"]);
    }
}
