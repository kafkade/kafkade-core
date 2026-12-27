//! Checks that the linked SQLite is SQLCipher, recent enough, and using the crypto provider the app names (spec 005,
//! D2 and research R2). These run on an in-memory connection, before the app's files are touched.

use crate::key;
use crate::outcome::{OpenError, Provider, UnsafeEngine};
use kafkade_crypt::DatabaseKey;
use rusqlite::{Connection, OptionalExtension};

/// The oldest SQLCipher this package accepts: the one `rusqlite` 0.44 bundles. Raised only in a release.
pub(crate) const MINIMUM: (u32, u32, u32) = (4, 21, 0);

/// Refuses unless the linked SQLite is SQLCipher, at least [`MINIMUM`], keyable by this build, and using `provider`.
pub(crate) fn check(provider: Provider) -> Result<(), OpenError> {
    let conn =
        Connection::open_in_memory().map_err(|e| OpenError::Database(crate::outcome::code(&e)))?;
    let version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .optional()
        .map_err(|e| OpenError::Database(crate::outcome::code(&e)))?;
    let version = version.filter(|v| !v.is_empty());
    let Some(version) = version else {
        return Err(OpenError::UnsafeEngine(UnsafeEngine::NotSqlcipher));
    };
    if !parse_version(&version).is_some_and(|v| v >= MINIMUM) {
        return Err(OpenError::UnsafeEngine(UnsafeEngine::TooOld));
    }
    // A throwaway key: an in-memory database isn't written anywhere, and SQLCipher names its provider only once keyed.
    key::apply(&conn, &DatabaseKey::from_bytes(&[0; 32]))?;
    check_provider(&conn, provider)
}

/// Refuses unless a keyed connection's provider is `provider`.
pub(crate) fn check_provider(conn: &Connection, provider: Provider) -> Result<(), OpenError> {
    let name: Option<String> = conn
        .query_row("PRAGMA cipher_provider", [], |row| row.get(0))
        .optional()
        .map_err(|e| OpenError::Database(crate::outcome::code(&e)))?;
    if name.as_deref() == Some(provider.sqlcipher_name()) {
        Ok(())
    } else {
        Err(OpenError::UnsafeEngine(UnsafeEngine::WrongProvider))
    }
}

/// The leading dotted number of SQLCipher's version text, such as `4.21.0` in `4.21.0 community`.
fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let number = text.split_whitespace().next()?;
    let mut parts = number.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_at_or_above_the_minimum_pass() {
        assert_eq!(parse_version("4.21.0 community"), Some((4, 21, 0)));
        assert!(parse_version("4.21.0 community").is_some_and(|v| v >= MINIMUM));
        assert!(parse_version("4.22.1").is_some_and(|v| v >= MINIMUM));
        assert!(parse_version("5.0.0 enterprise").is_some_and(|v| v >= MINIMUM));
    }

    /// Row L2 of the format's "Local library" refusal rows: SQLCipher older than the minimum.
    #[test]
    fn l2_versions_below_the_minimum_or_unreadable_are_refused() {
        for text in [
            "4.20.9 community",
            "4.6.1",
            "3.99.99",
            "",
            "community",
            "4.21",
            "4.21.0.1",
            "4.x.0",
        ] {
            assert!(
                !parse_version(text).is_some_and(|v| v >= MINIMUM),
                "{text:?} must be refused"
            );
        }
    }
}
