//! The app's id, which every key derivation includes, so two apps never derive the same key.

use crate::CryptError;

/// An app id: 1 to 32 characters from `a-z`, `0-9` and `-`. The app supplies it; this crate has no list of
/// apps ([common rules](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#common-rules)).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppId(String);

impl AppId {
    /// Checks and keeps an app id.
    pub fn new(id: &str) -> Result<AppId, CryptError> {
        let valid = (1..=32).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if valid {
            Ok(AppId(id.to_owned()))
        } else {
            Err(CryptError::InvalidAppId)
        }
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}
