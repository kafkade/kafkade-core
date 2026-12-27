//! Properties no single vector shows: the typo check's strength (SC-004) and that nothing secret reaches an error
//! or debug text (SC-005).

use kafkade_crypt::{
    AppId, CryptError, DatabaseKey, HashingSettings, KeyCheck, KeyHeader, NewPassword, Password,
    RecoveryCode, VaultKey, create_vault,
};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[test]
fn the_typo_check_catches_almost_every_real_mistake() {
    // Every distinct mistake once: each substitution that changes a symbol, and each swap of two different
    // neighbours, on fresh random codes, until at least 1,000,000 have been tried. A real check lets about one in a
    // million through (2^-20); counting each mistake once keeps the result independent.
    let (mut tried, mut passed) = (0u32, 0u32);
    while tried < 1_000_000 {
        let code = RecoveryCode::generate().unwrap().qr_text()["KAFKADE:R:".len()..]
            .as_bytes()
            .to_vec();
        let mut try_one = |changed: &[u8]| {
            tried += 1;
            if RecoveryCode::read_typed(std::str::from_utf8(changed).unwrap()).is_ok() {
                passed += 1;
            }
        };
        for pos in 0..30 {
            for &sym in ALPHABET.iter().filter(|&&sym| sym != code[pos]) {
                let mut changed = code.clone();
                changed[pos] = sym;
                try_one(&changed);
            }
        }
        for pos in (0..29).filter(|&pos| code[pos] != code[pos + 1]) {
            let mut changed = code.clone();
            changed.swap(pos, pos + 1);
            try_one(&changed);
        }
    }
    assert!(passed < 10, "{passed} of {tried} mistakes passed the check");
}

#[test]
fn nothing_secret_appears_in_errors_or_debug_text() {
    let app = AppId::new("test-app").unwrap();
    let password_text = "made-up passphrase 1";
    let new = NewPassword::new(password_text).unwrap();
    let vault = create_vault(&app, &new, HashingSettings::DEFAULT, 1_798_000_000_000).unwrap();
    let code_text = vault.code.display().to_string();
    let vault_hex: String = vault
        .vault_key
        .expose()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let database_key = vault.vault_key.database_key(&app, &vault.library_id);
    let database_hex: String = database_key
        .expose()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let secrets = [
        password_text.to_string(),
        code_text.clone(),
        code_text.replace('-', ""),
        vault_hex.clone(),
        vault_hex[..16].to_string(),
        database_hex[..16].to_string(),
    ];

    let mut texts = vec![
        format!("{:?}", vault.vault_key),
        format!("{database_key:?}"),
        format!("{:?}", vault.code),
        format!("{new:?}"),
        format!("{:?}", Password::new(password_text).unwrap()),
        format!("{:?}", vault.header),
        format!("{:?}", DatabaseKey::generate().unwrap()),
    ];
    let wrong = Password::new("made-up passphrase 2").unwrap();
    let other_code = RecoveryCode::generate().unwrap();
    let errors: Vec<CryptError> = vec![
        vault.header.unlock_with_password(&app, &wrong).unwrap_err(),
        vault
            .header
            .unlock_with_code(&app, &other_code)
            .unwrap_err(),
        KeyHeader::read_from_cloud(&vault.header.to_bytes(), &app).unwrap_err(),
        vault
            .header
            .with_new_code(&app, &VaultKey::from_bytes(&[7; 32]), 0)
            .unwrap_err(),
        NewPassword::new("short").unwrap_err(),
    ];
    for e in &errors {
        texts.push(format!("{e}"));
        texts.push(format!("{e:?}"));
    }
    for code_error in [
        RecoveryCode::read_typed(&code_text[1..]).unwrap_err(),
        RecoveryCode::read_qr(&code_text).unwrap_err(),
    ] {
        texts.push(format!("{code_error}"));
        texts.push(format!("{code_error:?}"));
    }
    texts.push(format!(
        "{:?}",
        KeyCheck::make(&database_key, &app).unwrap()
    ));
    for text in &texts {
        for secret in &secrets {
            assert!(!text.contains(secret.as_str()), "{text:?} shows a secret");
        }
    }
}
