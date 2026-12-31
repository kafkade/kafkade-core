//! Checks that the linked SQLite is SQLCipher, recent enough, using the crypto provider the app names (spec 005, D2 and
//! research R2), and able to keep temporary storage in memory (spec 009). These run on an in-memory connection, before
//! the app's files are touched.

use crate::key;
use crate::outcome::{OpenError, Provider, UnsafeEngine};
use kafkade_crypt::DatabaseKey;
use rusqlite::{Connection, OptionalExtension};

/// The oldest SQLCipher this package accepts: the one `rusqlite` 0.44 bundles. Raised only in a release.
pub(crate) const MINIMUM: (u32, u32, u32) = (4, 21, 0);

/// Refuses unless the linked SQLite is SQLCipher, at least [`MINIMUM`], keyable by this build, using `provider`, and
/// built so that temporary storage can be memory (row L19).
pub(crate) fn check(provider: Provider) -> Result<(), OpenError> {
    let conn = Connection::open_in_memory()
        .map_err(|e| OpenError::Database(crate::outcome::SqliteFailure::of(&e)))?;
    let version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .optional()
        .map_err(|e| OpenError::Database(crate::outcome::SqliteFailure::of(&e)))?;
    let version = version.filter(|v| !v.is_empty());
    let Some(version) = version else {
        return Err(OpenError::UnsafeEngine(UnsafeEngine::NotSqlcipher));
    };
    if !parse_version(&version).is_some_and(|v| v >= MINIMUM) {
        return Err(OpenError::UnsafeEngine(UnsafeEngine::TooOld));
    }
    // A throwaway key: an in-memory database isn't written anywhere, and SQLCipher names its provider only once keyed.
    key::apply(&conn, &DatabaseKey::from_bytes(&[0; 32]))?;
    check_provider(&conn, provider)?;
    let options = compile_options(&conn)
        .map_err(|e| OpenError::Database(crate::outcome::SqliteFailure::of(&e)))?;
    if !built_in_allows_memory(&options) {
        return Err(OpenError::UnsafeEngine(UnsafeEngine::TemporaryFiles));
    }
    keep_temporary_storage_in_memory(&conn)
}

/// Asks the connection to keep temporary storage in memory: temporary tables and indexes, sorts and statement
/// journals, which SQLCipher doesn't encrypt. With built-in settings 1 to 3, which [`check`] requires, this is what
/// decides (research R1). Then reads it back, and refuses unless it held (row L20). Run it on a fresh connection,
/// before the key: SQLite refuses the change inside a transaction that has temporary storage (research R2).
pub(crate) fn keep_temporary_storage_in_memory(conn: &Connection) -> Result<(), OpenError> {
    let failed = |e: rusqlite::Error| OpenError::Database(crate::outcome::SqliteFailure::of(&e));
    conn.execute_batch("PRAGMA temp_store = MEMORY;")
        .map_err(failed)?;
    let reported: Option<i64> = conn
        .query_row("PRAGMA temp_store", [], |row| row.get(0))
        .optional()
        .map_err(failed)?;
    if setting_held(reported) {
        Ok(())
    } else {
        Err(OpenError::UnsafeEngine(UnsafeEngine::TemporaryFiles))
    }
}

/// Whether `PRAGMA temp_store` reported memory (2). No row is a build without the pragma (research R2, R4).
fn setting_held(reported: Option<i64>) -> bool {
    reported == Some(2)
}

fn compile_options(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = conn.prepare("PRAGMA compile_options")?;
    let rows = statement.query_map([], |row| row.get(0))?;
    rows.collect()
}

/// Whether the database code's built-in temporary storage setting lets a connection keep it in memory: exactly one
/// `TEMP_STORE=` option, of 1, 2 or 3. SQLite always lists it, so a build that doesn't is refused (research R1, R3).
fn built_in_allows_memory<S: AsRef<str>>(options: &[S]) -> bool {
    let mut values = options
        .iter()
        .filter_map(|option| option.as_ref().strip_prefix("TEMP_STORE="));
    matches!(
        (values.next(), values.next()),
        (Some("1" | "2" | "3"), None)
    )
}

/// Refuses unless a keyed connection's provider is `provider`.
pub(crate) fn check_provider(conn: &Connection, provider: Provider) -> Result<(), OpenError> {
    let name: Option<String> = conn
        .query_row("PRAGMA cipher_provider", [], |row| row.get(0))
        .optional()
        .map_err(|e| OpenError::Database(crate::outcome::SqliteFailure::of(&e)))?;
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

    /// Row L19 of the format's "Local library" refusal rows: database code whose temporary storage is always a file,
    /// or that doesn't report that it can be memory (research R3).
    #[test]
    fn l19_code_that_cant_keep_temporary_storage_in_memory_is_refused() {
        let refused: [&[&str]; 8] = [
            &[],
            &["ENABLE_FTS5", "THREADSAFE=1"],
            &["TEMP_STORE=0"],
            &["TEMP_STORE=2", "TEMP_STORE=2"],
            &["TEMP_STORE=4"],
            &["TEMP_STORE="],
            &["TEMP_STORE=x"],
            &["TEMP_STORE=22"],
        ];
        for options in refused {
            assert!(
                !built_in_allows_memory(options),
                "{options:?} must be refused"
            );
        }
    }

    #[test]
    fn code_that_can_keep_temporary_storage_in_memory_passes() {
        for value in ["1", "2", "3"] {
            let option = format!("TEMP_STORE={value}");
            let options = ["ENABLE_FTS5", option.as_str(), "THREADSAFE=1"];
            assert!(built_in_allows_memory(&options), "{options:?} must pass");
        }
    }

    /// Row L20 of the format's "Local library" refusal rows: a connection that doesn't report temporary storage in
    /// memory after it was asked for it. No row is what a build without the pragma returns (research R2, R4).
    #[test]
    fn l20_a_setting_that_didnt_hold_is_refused() {
        for reported in [None, Some(0), Some(1), Some(3), Some(-1)] {
            assert!(!setting_held(reported), "{reported:?} must be refused");
        }
        assert!(setting_held(Some(2)));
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
