//! SC-003: settings outside the limits, and a slot that doesn't match its hash, are refused before any hashing, at least 100 times faster than an unlock at
//! the lowest settings. Ignored in the ordinary run, so no other Argon2id shares the machine; CI runs it alone with
//! `cargo test --locked -p kafkade-crypt --test timing -- --ignored`.

use kafkade_crypt::{AppId, CryptError, KeyHeader, Password};
use serde_json::Value;
use std::time::{Duration, Instant};

fn header(id: &str) -> (Vec<u8>, String) {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/crypt/v0.json"
    ))
    .unwrap();
    let all: Value = serde_json::from_str(&text).unwrap();
    let c = all["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap_or_else(|| panic!("{id}"));
    let s = c["input"]["header"].as_str().unwrap();
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect();
    (bytes, c["input"]["password"].as_str().unwrap().to_string())
}

fn median(mut runs: Vec<Duration>) -> Duration {
    runs.sort();
    runs[runs.len() / 2]
}

#[test]
#[ignore = "timing: run alone, as CI does"]
fn bad_settings_and_changed_slots_are_refused_before_any_hashing() {
    let app = AppId::new("test-app").unwrap();
    let (good, password) = header("key_header/unlock-lowest");
    let good = KeyHeader::read(&good, &app).unwrap();
    let password = Password::new(&password).unwrap();
    let unlock = median(
        (0..3)
            .map(|_| {
                let start = Instant::now();
                good.unlock_with_password(&app, &password).unwrap();
                start.elapsed()
            })
            .collect(),
    );
    let refused_early = [
        (
            "key_header/unlock-K1-m-kib-too-low",
            CryptError::SettingsOutOfLimits,
        ),
        (
            "key_header/unlock-K1-t-too-high",
            CryptError::SettingsOutOfLimits,
        ),
        (
            "key_header/unlock-K1-p-too-high",
            CryptError::SettingsOutOfLimits,
        ),
        // The format checks the slot's hash before running Argon2id too (K3).
        (
            "key_header/unlock-K3-contents-changed",
            CryptError::UnlockFailed,
        ),
        (
            "key_header/unlock-K3-hash-changed",
            CryptError::UnlockFailed,
        ),
    ];
    for (id, expected) in refused_early {
        let (bad, _) = header(id);
        let bad = KeyHeader::read(&bad, &app).unwrap();
        let refusal = median(
            (0..3)
                .map(|_| {
                    let start = Instant::now();
                    assert_eq!(
                        bad.unlock_with_password(&app, &password).unwrap_err(),
                        expected
                    );
                    start.elapsed()
                })
                .collect(),
        );
        assert!(
            refusal * 100 <= unlock,
            "{id}: refused in {refusal:?}; an unlock takes {unlock:?}"
        );
    }
}
