//! SC-008: the whole life of a Protected vault's keys with this package alone, from the system's random source.

use kafkade_crypt::{
    AppId, CryptError, HashingSettings, KeyCheck, KeyCheckResult, KeyHeader, NewPassword, Password,
    PasswordSettings, RecoveryCode, Remembered, create_vault,
};

#[test]
fn a_protected_vault_lives_its_whole_life() {
    let app = AppId::new("test-app").unwrap();
    let vault = create_vault(
        &app,
        &NewPassword::new("made-up passphrase 1").unwrap(),
        HashingSettings::DEFAULT,
        1,
    )
    .unwrap();
    let database_key = vault.vault_key.database_key(&app, &vault.library_id);
    let key_check = KeyCheck::make(&database_key, &app).unwrap().to_bytes();

    // The header goes to storage as bytes, and comes back untrusted until it unlocks.
    let stored = KeyHeader::read(&vault.header.to_bytes(), &app).unwrap();
    let by_password = stored
        .unlock_with_password(&app, &Password::new("made-up passphrase 1").unwrap())
        .unwrap();
    assert_eq!(by_password.expose(), vault.vault_key.expose());
    let code = RecoveryCode::read_typed(&vault.code.display().to_lowercase()).unwrap();
    let by_code = KeyHeader::read_from_cloud(&stored.recovery_only(), &app)
        .unwrap()
        .unlock_with_code(&app, &code)
        .unwrap();
    assert_eq!(by_code.expose(), vault.vault_key.expose());
    let mut remembered = Remembered {
        revision: stored.revision(),
        commit: stored.commit(),
    };

    // A new password: revision 2, built on revision 1.
    let second = stored
        .with_new_password(
            &app,
            &by_password,
            &NewPassword::new("made-up passphrase 2").unwrap(),
            HashingSettings::DEFAULT,
            2,
        )
        .unwrap();
    second.check_builds_on(&stored).unwrap();
    second.check_not_older(&remembered).unwrap();
    let unlocked = second
        .unlock_with_password(&app, &Password::new("made-up passphrase 2").unwrap())
        .unwrap();
    assert_eq!(unlocked.expose(), vault.vault_key.expose());
    assert_eq!(
        second
            .unlock_with_password(&app, &Password::new("made-up passphrase 1").unwrap())
            .unwrap_err(),
        CryptError::UnlockFailed
    );
    remembered = Remembered {
        revision: second.revision(),
        commit: second.commit(),
    };

    // A new code: the old one stops opening the new header.
    let (third, new_code) = second.with_new_code(&app, &unlocked, 3).unwrap();
    third.check_builds_on(&second).unwrap();
    assert_eq!(
        third.unlock_with_code(&app, &code).unwrap_err(),
        CryptError::CodeDoesntOpen
    );
    assert_eq!(
        third.unlock_with_code(&app, &new_code).unwrap().expose(),
        vault.vault_key.expose()
    );

    // An older header is refused once the device remembers a newer one.
    assert_eq!(
        stored.check_not_older(&remembered).unwrap_err(),
        CryptError::RolledBack
    );
    assert_eq!(
        third.check_builds_on(&stored).unwrap_err(),
        CryptError::NotCurrent
    );

    // The database key is the same, and its key check still matches.
    let again = unlocked.database_key(&app, &third.library_id());
    assert_eq!(
        KeyCheck::compare(&key_check, &again, &app),
        KeyCheckResult::Matches
    );
}

/// Spec 012, O1: a header is checked with the vault key that made it, with one refusal for anything else.
#[test]
fn a_header_is_checked_with_the_vault_key_that_made_it() {
    let app = AppId::new("test-app").unwrap();
    let password = NewPassword::new("made-up passphrase 1").unwrap();
    let vault = create_vault(&app, &password, HashingSettings::DEFAULT, 1).unwrap();
    vault.header.verify(&vault.vault_key, &app).unwrap();
    let recovery_only = KeyHeader::read_from_cloud(&vault.header.recovery_only(), &app).unwrap();
    recovery_only.verify(&vault.vault_key, &app).unwrap();

    let other = create_vault(&app, &password, HashingSettings::DEFAULT, 1).unwrap();
    assert_eq!(
        vault.header.verify(&other.vault_key, &app).unwrap_err(),
        CryptError::UnlockFailed
    );
    let other_app = AppId::new("other-app").unwrap();
    assert_eq!(
        vault
            .header
            .verify(&vault.vault_key, &other_app)
            .unwrap_err(),
        CryptError::UnlockFailed
    );

    // Every readable header with one bit changed is refused, the password slot's contents included.
    let bytes = vault.header.to_bytes();
    let mut readable = 0;
    for i in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[i] ^= 1;
        if let Ok(header) = KeyHeader::read(&changed, &app) {
            readable += 1;
            assert_eq!(
                header.verify(&vault.vault_key, &app).unwrap_err(),
                CryptError::UnlockFailed,
                "byte {i}"
            );
        }
    }
    assert!(
        readable > 100,
        "only {readable} changed headers were readable"
    );
}

/// Spec 012, O2: the password slot's settings and salt, as the header was made with; none when recovery-only.
#[test]
fn a_header_gives_its_hashing_settings_and_salt() {
    let app = AppId::new("test-app").unwrap();
    let settings = HashingSettings::new(HashingSettings::DEFAULT.m_kib(), 4, 1).unwrap();
    let vault = create_vault(
        &app,
        &NewPassword::new("made-up passphrase 1").unwrap(),
        settings,
        1,
    )
    .unwrap();
    let read: PasswordSettings = KeyHeader::read(&vault.header.to_bytes(), &app)
        .unwrap()
        .password_settings()
        .expect("a complete header has a password slot");
    assert_eq!(read.settings, settings);
    assert_eq!(read.salt.len(), 32);
    assert_ne!(read.salt, [0; 32]);
    let recovery_only = KeyHeader::read_from_cloud(&vault.header.recovery_only(), &app).unwrap();
    assert_eq!(recovery_only.password_settings(), None);
    // Nothing secret in its text.
    let shown = format!("{read:?}");
    assert!(!shown.contains("made-up"), "{shown}");
}

/// Spec 012, O3: recovery codes compare by their secret; a typo the check symbols catch never reaches a comparison.
#[test]
fn recovery_codes_compare_by_their_secret() {
    let code = RecoveryCode::generate().unwrap();
    let typed = RecoveryCode::read_typed(&code.display().to_lowercase()).unwrap();
    assert!(typed == code);
    assert!(RecoveryCode::generate().unwrap() != code);
    let mut typo: Vec<char> = code.display().chars().collect();
    let at = typo.iter().position(|c| c.is_ascii_alphanumeric()).unwrap();
    typo[at] = if typo[at] == '2' { '3' } else { '2' };
    assert!(RecoveryCode::read_typed(&typo.into_iter().collect::<String>()).is_err());
}

/// Spec 012, O4: the normalized text the key is derived from, for strength scoring; `Debug` stays redacted.
#[test]
fn a_new_password_lends_its_normalized_text() {
    // "e" followed by a combining acute accent normalizes to one "é".
    let password = NewPassword::new("made-up passphrase cafe\u{301}").unwrap();
    assert_eq!(password.as_str(), "made-up passphrase caf\u{e9}");
    assert!(!format!("{password:?}").contains("made-up"));
}
