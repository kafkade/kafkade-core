use std::time::Duration;

use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::{Batch, Connection, MAIN_DB, Transaction, TransactionBehavior, ffi};

use crate::{Migration, MigrationSet, StoreError};

/// How far a database has migrated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// No set's mark and no schema objects: a new file.
    Empty,
    /// Marked for this set and at `step`. `step == last` means current.
    At { step: u32, last: u32 },
}

/// How long to wait for another opener's lock when the app hasn't set a wait (R4).
const DEFAULT_LOCK_WAIT: Duration = Duration::from_secs(5);

/// Statements a step may not contain, because they would end, split or widen the step's
/// all-or-nothing transaction, or change how the connection undoes it (`PRAGMA journal_mode`,
/// `writable_schema`, the header values and others).
const FORBIDDEN_FIRST_WORDS: &[&str] = &[
    "ATTACH",
    "BEGIN",
    "COMMIT",
    "DETACH",
    "END",
    "PRAGMA",
    "RELEASE",
    "ROLLBACK",
    "SAVEPOINT",
    "VACUUM",
];

struct Header {
    mark: u32,
    version: u32,
    has_objects: bool,
    has_tables: bool,
}

impl MigrationSet {
    /// How far a database has migrated, changing nothing. Works on a read-only connection.
    pub fn progress(&self, conn: &Connection) -> Result<Progress, StoreError> {
        self.check()?;
        let header = if conn.is_autocommit() {
            // A read transaction, so the values come from one snapshot.
            let tx = Transaction::new_unchecked(conn, TransactionBehavior::Deferred)?;
            let header = read_header(&tx)?;
            tx.finish()?;
            header
        } else {
            read_header(conn)?
        };
        self.classify(&header)
    }

    /// Applies every missing step.
    pub fn migrate(&self, conn: &mut Connection) -> Result<Progress, StoreError> {
        self.migrate_to(conn, self.last())
    }

    /// Applies missing steps up to and including `step`, each in its own transaction.
    /// Refuses with [`StoreError::Ahead`] if the database is already past `step`.
    pub fn migrate_to(&self, conn: &mut Connection, step: u32) -> Result<Progress, StoreError> {
        self.check()?;
        if step > self.last() {
            return Err(StoreError::InvalidSet {
                reason: "the requested step is past the set's last",
            });
        }
        with_lock_wait(conn, |conn| {
            refuse_unsafe_connection(conn)?;
            self.apply_up_to(conn, step)
        })
    }

    /// Records that an unmarked database with tables is already at `step`, without running any
    /// step. Only for carrying over a database made another way.
    ///
    /// Works inside a transaction the caller already holds: it marks the file in a savepoint and
    /// never commits or rolls back the caller's transaction, so the caller can change other things,
    /// such as dropping an old history table, in the same transaction. Begin it with
    /// `BEGIN IMMEDIATE`. With no transaction open, `adopt` uses its own.
    pub fn adopt(&self, conn: &mut Connection, step: u32) -> Result<Progress, StoreError> {
        self.check()?;
        if step == 0 || step > self.last() {
            return Err(StoreError::NotAdoptable {
                reason: "the step is outside the set",
            });
        }
        with_lock_wait(conn, |conn| {
            refuse_unsafe_connection(conn)?;
            if conn.is_autocommit() {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                self.mark_adopted(&tx, step)?;
                tx.commit()?;
            } else {
                let savepoint = conn.savepoint()?;
                self.mark_adopted(&savepoint, step)?;
                savepoint.commit()?;
            }
            Ok(Progress::At {
                step,
                last: self.last(),
            })
        })
    }

    fn classify(&self, header: &Header) -> Result<Progress, StoreError> {
        let last = self.last();
        match (header.mark, header.version) {
            (0, 0) if !header.has_objects => Ok(Progress::Empty),
            (0, 0) => Err(StoreError::UnmarkedNotEmpty),
            (0, found) => Err(StoreError::UnmarkedNumbered { found }),
            (mark, found) if mark == self.mark() => {
                if found > last {
                    Err(StoreError::Ahead { found, known: last })
                } else {
                    Ok(Progress::At { step: found, last })
                }
            }
            _ => Err(StoreError::AnotherSet),
        }
    }

    fn apply_up_to(&self, conn: &mut Connection, target: u32) -> Result<Progress, StoreError> {
        let last = self.last();
        loop {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            // Read again under the write lock: another opener may have moved it on.
            let current = match self.classify(&read_header(&tx)?)? {
                Progress::Empty => {
                    write_header_value(&tx, "application_id", self.mark())?;
                    0
                }
                Progress::At { step, .. } => step,
            };
            if current > target {
                return Err(StoreError::Ahead {
                    found: current,
                    known: target,
                });
            }
            if current == target {
                tx.commit()?;
                return Ok(Progress::At {
                    step: current,
                    last,
                });
            }
            let migration = &self.steps[current as usize];
            let applied = run_step(&tx, migration)
                .and_then(|()| {
                    if read_header(&tx)?.mark != self.mark() {
                        return Err(refusal("a step may not change application_id"));
                    }
                    write_header_value(&tx, "user_version", migration.step)
                })
                .and_then(|()| tx.commit());
            if let Err(cause) = applied {
                return Err(StoreError::StepFailed {
                    set: self.name(),
                    step: migration.step,
                    name: migration.name,
                    cause,
                });
            }
        }
    }

    fn mark_adopted(&self, conn: &Connection, step: u32) -> Result<(), StoreError> {
        let header = read_header(conn)?;
        match (header.mark, header.version) {
            (0, 0) if !header.has_objects => Err(StoreError::NotAdoptable {
                reason: "the database is empty",
            }),
            (0, 0) if !header.has_tables => Err(StoreError::NotAdoptable {
                reason: "the database has no tables",
            }),
            (0, 0) => {
                write_header_value(conn, "application_id", self.mark())?;
                write_header_value(conn, "user_version", step)?;
                Ok(())
            }
            (0, found) => Err(StoreError::UnmarkedNumbered { found }),
            (mark, _) if mark == self.mark() => Err(StoreError::NotAdoptable {
                reason: "the database is already marked for this set",
            }),
            _ => Err(StoreError::AnotherSet),
        }
    }
}

/// Reads both header values of the main database, and whether it has schema objects. Callers
/// read inside a transaction, so the values come from one snapshot.
fn read_header(conn: &Connection) -> rusqlite::Result<Header> {
    // SQLite stores both as signed 32-bit numbers; keep their bits.
    let mark: i32 = conn.query_row("PRAGMA main.application_id", [], |row| row.get(0))?;
    let version: i32 = conn.query_row("PRAGMA main.user_version", [], |row| row.get(0))?;
    let (has_objects, has_tables) = conn.query_row(
        "SELECT
            EXISTS (SELECT 1 FROM main.sqlite_schema WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\'),
            EXISTS (SELECT 1 FROM main.sqlite_schema
                    WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\')",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(Header {
        mark: mark.cast_unsigned(),
        version: version.cast_unsigned(),
        has_objects,
        has_tables,
    })
}

/// Writes a header value. SQLite reads it as a signed 32-bit number: an unsigned one above
/// `i32::MAX` would be stored as 0.
fn write_header_value(conn: &Connection, pragma: &str, value: u32) -> rusqlite::Result<()> {
    conn.pragma_update(Some("main"), pragma, value.cast_signed())
}

/// Refuses a connection that can't write, or can't undo a failed step.
fn refuse_unsafe_connection(conn: &Connection) -> Result<(), StoreError> {
    let query_only: bool = conn.query_row("PRAGMA query_only", [], |row| row.get(0))?;
    if query_only || conn.is_readonly(MAIN_DB)? {
        return Err(StoreError::ReadOnly);
    }
    let journal_mode: String = conn.query_row("PRAGMA main.journal_mode", [], |row| row.get(0))?;
    if journal_mode.eq_ignore_ascii_case("off") {
        return Err(StoreError::Database(refusal(
            "with journal_mode OFF a failed step can't be undone",
        )));
    }
    Ok(())
}

/// Runs `f` with a lock wait. If the app hasn't set one, uses 5 seconds. Gives the app back its
/// own setting afterwards, whatever happens. Apps that install a custom busy handler must
/// use a timeout instead: SQLite reports such a handler as no wait, and this replaces it.
fn with_lock_wait<T>(
    conn: &mut Connection,
    f: impl FnOnce(&mut Connection) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let previous: i64 = conn.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
    let previous = u64::try_from(previous).unwrap_or(0);
    if previous == 0 {
        conn.busy_timeout(DEFAULT_LOCK_WAIT)?;
    }
    let result = f(conn);
    // Given back even if a step changed it.
    let restored = conn.busy_timeout(Duration::from_millis(previous));
    let value = result?;
    restored?;
    Ok(value)
}

/// Runs a step's SQL one statement at a time, refusing a statement that would break the step's
/// transaction before it runs. Anything already run is rolled back with the step.
fn run_step(conn: &Connection, migration: &Migration) -> rusqlite::Result<()> {
    // SQLite applies some PRAGMA settings while preparing a statement, so look before preparing.
    if mentions_pragma(migration.sql) {
        return Err(refusal(
            "a step may not control transactions, attach databases, vacuum or use PRAGMA",
        ));
    }
    let mut batch = Batch::new(conn, migration.sql);
    while let Some(mut statement) = batch.next()? {
        let sql = statement
            .expanded_sql()
            .ok_or_else(|| refusal("a statement's text couldn't be read"))?;
        let first = first_word(&sql).to_ascii_uppercase();
        if FORBIDDEN_FIRST_WORDS.contains(&first.as_str()) {
            return Err(refusal(
                "a step may not control transactions, attach databases, vacuum or use PRAGMA",
            ));
        }
        let mut rows = statement.raw_query();
        while rows.next()?.is_some() {}
        drop(rows);
        if conn.is_autocommit() {
            return Err(refusal("a step ended its own transaction"));
        }
    }
    Ok(())
}

fn refusal(message: &str) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(
        ffi::Error::new(ffi::SQLITE_MISUSE),
        Some(message.to_owned()),
    )
}

/// Whether the SQL has the word PRAGMA outside strings, quoted names and comments.
fn mentions_pragma(sql: &str) -> bool {
    // Like SQLite, any non-ASCII character is part of a name.
    let in_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$' || !c.is_ascii();
    let mut chars = sql.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let closing = match c {
            '\'' => Some('\''),
            '"' => Some('"'),
            '`' => Some('`'),
            '[' => Some(']'),
            _ => None,
        };
        if let Some(close) = closing {
            // A doubled quote inside a string is the quote itself, and keeps the string open.
            while let Some((_, d)) = chars.next() {
                if d == close && (close == ']' || chars.next_if(|&(_, e)| e == close).is_none()) {
                    break;
                }
            }
        } else if c == '-' && chars.next_if(|&(_, d)| d == '-').is_some() {
            for (_, d) in chars.by_ref() {
                if d == '\n' {
                    break;
                }
            }
        } else if c == '/' && chars.next_if(|&(_, d)| d == '*').is_some() {
            let mut previous = ' ';
            for (_, d) in chars.by_ref() {
                if previous == '*' && d == '/' {
                    break;
                }
                previous = d;
            }
        } else if in_name(c) {
            let mut end = start + c.len_utf8();
            while let Some((i, d)) = chars.next_if(|&(_, d)| in_name(d)) {
                end = i + d.len_utf8();
            }
            if sql[start..end].eq_ignore_ascii_case("pragma") {
                return true;
            }
        }
    }
    false
}

/// The first word of a statement, after any spaces, comments, empty statements and byte-order
/// marks.
fn first_word(sql: &str) -> &str {
    let mut rest = sql;
    loop {
        let trimmed =
            rest.trim_start_matches(|c: char| c.is_whitespace() || c == ';' || c == '\u{feff}');
        if let Some(after) = trimmed.strip_prefix("--") {
            rest = after.split_once('\n').map_or("", |(_, tail)| tail);
        } else if let Some(after) = trimmed.strip_prefix("/*") {
            rest = after.split_once("*/").map_or("", |(_, tail)| tail);
        } else {
            let end = trimmed
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(trimmed.len());
            return &trimmed[..end];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{first_word, mentions_pragma};

    #[test]
    fn pragma_is_found_only_as_a_word() {
        assert!(mentions_pragma(
            "CREATE TABLE t (x); pragma foreign_keys = ON;"
        ));
        assert!(mentions_pragma("/* a */PRAGMA x"));
        assert!(!mentions_pragma(
            "INSERT INTO t VALUES ('pragma', 'it''s PRAGMA');"
        ));
        assert!(!mentions_pragma(
            "CREATE TABLE \"pragma\" ([PRAGMA] TEXT, `pragma` TEXT);"
        ));
        assert!(!mentions_pragma(
            "-- PRAGMA in a comment\nCREATE TABLE pragmatic (x); /* PRAGMA */"
        ));
        assert!(!mentions_pragma("CREATE TABLE t (x_pragma INTEGER);"));
        assert!(!mentions_pragma(
            "CREATE TABLE cafépragma (x); CREATE TABLE pragmaé (x);"
        ));
        assert!(mentions_pragma("CREATE TABLE café (x); PRAGMA x;"));
    }

    #[test]
    fn first_word_skips_spaces_and_comments() {
        assert_eq!(first_word("  CREATE TABLE t (x)"), "CREATE");
        assert_eq!(first_word("-- note\n  commit;"), "commit");
        assert_eq!(first_word("/* a */ /* b */BEGIN"), "BEGIN");
        assert_eq!(first_word("-- only a comment"), "");
        assert_eq!(first_word("END"), "END");
        assert_eq!(first_word(" ;COMMIT;"), "COMMIT");
        assert_eq!(first_word("\u{feff}COMMIT"), "COMMIT");
        assert_eq!(first_word("; -- x\n ; /* y */ ROLLBACK"), "ROLLBACK");
    }
}
