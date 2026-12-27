//! SC-008: the whole life of a Protected vault's keys with this package alone, from the system's random source.

use kafkade_crypt::{
    AppId, CryptError, HashingSettings, KeyCheck, KeyCheckResult, KeyHeader, NewPassword, Password,
    RecoveryCode, Remembered, create_vault,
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
