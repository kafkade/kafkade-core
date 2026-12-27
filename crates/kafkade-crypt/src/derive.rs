//! The format's one key derivation:
//! `derive(key, salt, label, extra) = HKDF-SHA256(ikm = key, salt = salt,
//! info = lp(label) ‖ lp(app_id) ‖ extra, length = 32)`
//! ([common rules](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#common-rules)).

use crate::AppId;
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

pub(crate) const DATABASE: &str = "kafkade/v1/database";
pub(crate) const HEADER_MAC: &str = "kafkade/v1/header-mac";
pub(crate) const PASSWORD_WRAP: &str = "kafkade/v1/password-wrap";
pub(crate) const RECOVERY_WRAP: &str = "kafkade/v1/recovery-wrap";
pub(crate) const KEY_CHECK: &str = "kafkade/v1/key-check";

/// Appends `x`'s length as one byte, then `x`. Every input here is at most 255 bytes.
pub(crate) fn lp(out: &mut Vec<u8>, x: &[u8]) {
    let len = u8::try_from(x.len()).expect("a length-prefixed value is at most 255 bytes");
    out.push(len);
    out.extend_from_slice(x);
}

pub(crate) fn derive(
    key: &[u8],
    salt: &[u8],
    label: &str,
    app: &AppId,
    extra: &[u8],
) -> Zeroizing<[u8; 32]> {
    let mut info = Vec::with_capacity(2 + label.len() + app.as_bytes().len() + extra.len());
    lp(&mut info, label.as_bytes());
    lp(&mut info, app.as_bytes());
    info.extend_from_slice(extra);
    let mut out = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(salt), key)
        .expand(&info, out.as_mut())
        .expect("32 bytes is a valid HKDF-SHA256 length");
    out
}
