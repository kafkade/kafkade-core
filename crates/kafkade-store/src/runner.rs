use std::time::Duration;

use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::{Batch, Connection, MAIN_DB, Transaction, TransactionBehavior};

use crate::error::{busy, outside_a_step};
use crate::outcome::SqliteFailure;
use crate::{Migration, MigrationSet, StepId, StoreError};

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

/// Where a database stands against a migration set, from its header alone (spec 010). The runner refuses every
/// standing but [`Standing::NotStarted`], [`Standing::PartWay`] and [`Standing::Complete`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Standing {
    /// No set's mark and no schema objects: a new file.
    NotStarted,
    /// Marked for this set, at `step`, before the set's `last`.
    PartWay { step: u32, last: u32 },
    /// Marked for this set, at its last step.
    Complete { step: u32 },
    /// Marked for this set, further along than it knows.
    Newer { found: u32, known: u32 },
    /// Marked as another set's.
    AnotherSet,
    /// No set's mark, but schema objects.
    UnmarkedNotEmpty,
    /// No set's mark, but a version number: something else set it.
    UnmarkedNumbered { found: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) mark: u32,
    pub(crate) version: u32,
    pub(crate) has_objects: bool,
}

/// The standing of a database with these header values against `set`, as the runner classifies it. `Err` only for an
/// invalid set.
pub(crate) fn standing(
    set: &MigrationSet,
    application_id: u32,
    user_version: u32,
    has_objects: bool,
) -> Result<Standing, StoreError> {
    set.check()?;
    Ok(set.standing_of(&Header {
        mark: application_id,
        version: user_version,
        has_objects,
    }))
}

/// Reads the header values in one read transaction when the connection has none open, so they come from one snapshot.
/// Works on a read-only connection.
pub(crate) fn read_header_snapshot(conn: &Connection) -> rusqlite::Result<Header> {
    if conn.is_autocommit() {
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Deferred)?;
        let header = read_header(&tx)?;
        tx.finish()?;
        Ok(header)
    } else {
        read_header(conn)
    }
}

impl MigrationSet {
    /// How far a database has migrated, changing nothing. Works on a read-only connection.
    pub fn progress(&self, conn: &Connection) -> Result<Progress, StoreError> {
        self.check()?;
        self.classify(&read_header_snapshot(conn).map_err(outside_a_step)?)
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

    /// The one classification of a header against this set, which the runner and inspecting share.
    fn standing_of(&self, header: &Header) -> Standing {
        let last = self.last();
        match (header.mark, header.version) {
            (0, 0) if !header.has_objects => Standing::NotStarted,
            (0, 0) => Standing::UnmarkedNotEmpty,
            (0, found) => Standing::UnmarkedNumbered { found },
            (mark, found) if mark == self.mark() => {
                if found > last {
                    Standing::Newer { found, known: last }
                } else if found == last {
                    Standing::Complete { step: found }
                } else {
                    Standing::PartWay { step: found, last }
                }
            }
            _ => Standing::AnotherSet,
        }
    }

    fn classify(&self, header: &Header) -> Result<Progress, StoreError> {
        match self.standing_of(header) {
            Standing::NotStarted => Ok(Progress::Empty),
            Standing::PartWay { step, last } => Ok(Progress::At { step, last }),
            Standing::Complete { step } => Ok(Progress::At { step, last: step }),
            Standing::Newer { found, known } => Err(StoreError::Ahead { found, known }),
            Standing::AnotherSet => Err(StoreError::AnotherSet),
            Standing::UnmarkedNotEmpty => Err(StoreError::UnmarkedNotEmpty),
            Standing::UnmarkedNumbered { found } => Err(StoreError::UnmarkedNumbered { found }),
        }
    }

    fn apply_up_to(&self, conn: &mut Connection, target: u32) -> Result<Progress, StoreError> {
        let last = self.last();
        loop {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(outside_a_step)?;
            // Read again under the write lock: another opener may have moved it on.
            let current = match self.classify(&read_header(&tx).map_err(outside_a_step)?)? {
                Progress::Empty => {
                    write_header_value(&tx, "application_id", self.mark())
                        .map_err(outside_a_step)?;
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
                tx.commit().map_err(outside_a_step)?;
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
                    Ok(write_header_value(&tx, "user_version", migration.step)?)
                })
                .and_then(|()| {
                    crate::files::test_point("before the commit of a step");
                    Ok(tx.commit()?)
                });
            if let Err(failed) = applied {
                let at = StepId {
                    set: self.name(),
                    step: migration.step,
                    name: migration.name,
                };
                return Err(match failed {
                    StepFailure::Sqlite(e) if busy(&e) => StoreError::Busy { at: Some(at) },
                    StepFailure::Sqlite(e) => StoreError::StepFailed {
                        at,
                        cause: SqliteFailure::of(&e),
                    },
                    StepFailure::Refused(reason) => StoreError::StepFailed {
                        at,
                        cause: SqliteFailure::refused(reason),
                    },
                });
            }
            crate::files::test_point("after the commit of a step");
        }
    }
}

/// Reads both header values of the main database, and whether it has schema objects. Callers
/// read inside a transaction, so the values come from one snapshot.
pub(crate) fn read_header(conn: &Connection) -> rusqlite::Result<Header> {
    // SQLite stores both as signed 32-bit numbers; keep their bits.
    let mark: i32 = conn.query_row("PRAGMA main.application_id", [], |row| row.get(0))?;
    let version: i32 = conn.query_row("PRAGMA main.user_version", [], |row| row.get(0))?;
    let has_objects = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM main.sqlite_schema WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\')",
        [],
        |row| row.get(0),
    )?;
    Ok(Header {
        mark: mark.cast_unsigned(),
        version: version.cast_unsigned(),
        has_objects,
    })
}

/// Writes a header value. SQLite reads it as a signed 32-bit number: an unsigned one above
/// `i32::MAX` would be stored as 0.
fn write_header_value(conn: &Connection, pragma: &str, value: u32) -> rusqlite::Result<()> {
    conn.pragma_update(Some("main"), pragma, value.cast_signed())
}

/// Refuses a connection that can't write, or can't undo a failed step.
fn refuse_unsafe_connection(conn: &Connection) -> Result<(), StoreError> {
    let query_only: bool = conn
        .query_row("PRAGMA query_only", [], |row| row.get(0))
        .map_err(outside_a_step)?;
    if query_only || conn.is_readonly(MAIN_DB).map_err(outside_a_step)? {
        return Err(StoreError::ReadOnly);
    }
    let journal_mode: String = conn
        .query_row("PRAGMA main.journal_mode", [], |row| row.get(0))
        .map_err(outside_a_step)?;
    if journal_mode.eq_ignore_ascii_case("off") {
        return Err(StoreError::Database(SqliteFailure::refused(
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
    let previous: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
        .map_err(outside_a_step)?;
    let previous = u64::try_from(previous).unwrap_or(0);
    if previous == 0 {
        conn.busy_timeout(DEFAULT_LOCK_WAIT)
            .map_err(outside_a_step)?;
    }
    let result = f(conn);
    // Given back even if a step changed it.
    let restored = conn.busy_timeout(Duration::from_millis(previous));
    let value = result?;
    restored.map_err(outside_a_step)?;
    Ok(value)
}

/// Runs a step's SQL one statement at a time, refusing a statement that would break the step's
/// transaction before it runs. Anything already run is rolled back with the step.
fn run_step(conn: &Connection, migration: &Migration) -> Result<(), StepFailure> {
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

/// Why a step failed: SQLite's error, or the runner's own refusal with its fixed reason (plan Revision 1).
enum StepFailure {
    Sqlite(rusqlite::Error),
    Refused(&'static str),
}

impl From<rusqlite::Error> for StepFailure {
    fn from(e: rusqlite::Error) -> StepFailure {
        StepFailure::Sqlite(e)
    }
}

fn refusal(reason: &'static str) -> StepFailure {
    StepFailure::Refused(reason)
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
    use super::{busy, first_word, mentions_pragma, standing};
    use crate::{Migration, MigrationSet, Standing, StoreError};

    static TWO: &[Migration] = &[
        Migration {
            step: 1,
            name: "first",
            sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY);",
        },
        Migration {
            step: 2,
            name: "second",
            sql: "CREATE TABLE gadget (id INTEGER PRIMARY KEY);",
        },
    ];
    static SET: MigrationSet = MigrationSet::new("test-standing", TWO);

    /// Spec 010, data model "Standing against a migration set": one case per row.
    #[test]
    fn the_standing_follows_the_three_header_values() {
        let mark = SET.mark();
        let cases = [
            ((0, 0, false), Standing::NotStarted),
            ((mark, 0, true), Standing::PartWay { step: 0, last: 2 }),
            ((mark, 1, true), Standing::PartWay { step: 1, last: 2 }),
            ((mark, 2, true), Standing::Complete { step: 2 }),
            ((mark, 3, true), Standing::Newer { found: 3, known: 2 }),
            ((mark ^ 1, 1, true), Standing::AnotherSet),
            ((0, 0, true), Standing::UnmarkedNotEmpty),
            ((0, 4, true), Standing::UnmarkedNumbered { found: 4 }),
            ((0, 4, false), Standing::UnmarkedNumbered { found: 4 }),
        ];
        for ((application_id, user_version, has_objects), expected) in cases {
            assert_eq!(
                standing(&SET, application_id, user_version, has_objects).unwrap(),
                expected,
                "{application_id} {user_version} {has_objects}"
            );
        }
    }

    #[test]
    fn an_invalid_set_has_no_standing() {
        static GAP: &[Migration] = &[Migration {
            step: 2,
            name: "second",
            sql: "CREATE TABLE gadget (id INTEGER PRIMARY KEY);",
        }];
        let set = MigrationSet::new("test-gap", GAP);
        assert!(matches!(
            standing(&set, 0, 0, false),
            Err(StoreError::InvalidSet { .. })
        ));
    }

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

    /// Spec 011, research R3: SQLite's busy and locked results, with every extended code, are busy; nothing else is.
    #[test]
    fn busy_and_locked_are_busy_and_nothing_else_is() {
        use rusqlite::ffi;
        for code in [
            ffi::SQLITE_BUSY,
            ffi::SQLITE_BUSY_RECOVERY,
            ffi::SQLITE_BUSY_SNAPSHOT,
            ffi::SQLITE_BUSY_TIMEOUT,
            ffi::SQLITE_LOCKED,
            ffi::SQLITE_LOCKED_SHAREDCACHE,
            ffi::SQLITE_LOCKED_VTAB,
        ] {
            let e = rusqlite::Error::SqliteFailure(ffi::Error::new(code), None);
            assert!(busy(&e), "code {code}");
        }
        for code in [
            ffi::SQLITE_ERROR,
            ffi::SQLITE_READONLY,
            ffi::SQLITE_IOERR,
            ffi::SQLITE_CORRUPT,
            ffi::SQLITE_FULL,
            ffi::SQLITE_CONSTRAINT_UNIQUE,
        ] {
            let e = rusqlite::Error::SqliteFailure(ffi::Error::new(code), None);
            assert!(!busy(&e), "code {code}");
        }
        assert!(!busy(&rusqlite::Error::InvalidQuery));
    }
}

/// Spec 008, C3 and C4: migrating, stopped by a real kill around each step's commit and at seeded ticks from SQLite's
/// progress handler. Afterwards the library opens, after a repair if needed, at a step whose tables are all there.
#[cfg(all(test, feature = "sqlcipher-tests"))]
mod interrupted {
    use super::*;
    use crate::{OpenError, Provider, Repair};
    use kafkade_crypt::{AppId, DatabaseKey};
    use kafkade_testkit::interrupt::{self, Interruption};
    use std::path::Path;

    const KEY: [u8; 32] = [5; 32];
    const MARKER: &str = "KTKSTORERUN00001";
    static STEPS: &[Migration] = &[
        Migration {
            step: 1,
            name: "notes",
            sql: "CREATE TABLE note (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
                  INSERT INTO note (body) VALUES ('made-up note KTKSTORERUN00001');",
        },
        Migration {
            step: 2,
            name: "tags",
            sql: "CREATE TABLE tag (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
                  INSERT INTO tag (name) VALUES ('made-up tag KTKSTORERUN00001');",
        },
        Migration {
            step: 3,
            name: "more notes",
            sql: "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
                  INSERT INTO note (body) SELECT 'made-up note KTKSTORERUN00001 ' || i FROM n;",
        },
    ];
    static SET: MigrationSet = MigrationSet::new("made-up-notes", STEPS);

    fn app() -> AppId {
        AppId::new("test-app").unwrap()
    }

    fn open(dir: &Path, repair: Repair) -> Result<crate::Opened, OpenError> {
        crate::open(
            &dir.join("library.db"),
            &DatabaseKey::from_bytes(&KEY),
            &app(),
            Provider::OpenSsl,
            repair,
        )
    }

    fn tables(conn: &Connection) -> Result<(bool, bool, i64), &'static str> {
        let has = |name: &str| -> Result<bool, &'static str> {
            conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = ?1)",
                [name],
                |r| r.get(0),
            )
            .map_err(|_| "cant-read")
        };
        let note = has("note")?;
        let notes = if note {
            conn.query_row("SELECT count(*) FROM note", [], |r| r.get(0))
                .map_err(|_| "cant-read")?
        } else {
            0
        };
        Ok((note, has("tag")?, notes))
    }

    #[test]
    fn a_killed_migration_is_at_a_whole_step() {
        Interruption::new()
            .setup(|dir| {
                // Created at step 1, so the operation has steps 2 and 3 to migrate (spec 010, T022).
                crate::create(
                    &dir.join("library.db"),
                    &DatabaseKey::from_bytes(&KEY),
                    &app(),
                    Provider::OpenSsl,
                    &SET,
                    1,
                )
                .unwrap();
            })
            .operation(|dir| {
                let mut conn = open(dir, Repair::Refuse).unwrap().library.into_connection();
                conn.progress_handler(
                    1,
                    Some(|| {
                        interrupt::tick();
                        false
                    }),
                )
                .unwrap();
                SET.migrate(&mut conn).unwrap();
            })
            .check(|dir, _| {
                let opened = open(dir, Repair::AllowIfKeyCheckMatches).map_err(|e| match e {
                    OpenError::NotFound => "not-found",
                    _ => "didnt-open",
                })?;
                let conn = opened.library.into_connection();
                let step = match SET.progress(&conn).map_err(|_| "no-progress")? {
                    Progress::Empty => 0,
                    Progress::At { step, .. } => step,
                };
                let expected = match step {
                    0 => (false, false, 0),
                    1 => (true, false, 1),
                    2 => (true, true, 1),
                    3 => (true, true, 201),
                    _ => return Err("unknown-step"),
                };
                if tables(&conn)? == expected {
                    Ok(())
                } else {
                    Err("tables-dont-match-the-step")
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness("library.db")
            .expect_points(&[
                "before the commit of a step",
                "after the commit of a step",
                "before the commit of a step",
                "after the commit of a step",
            ])
            .expect_ticks()
            .run(&kafkade_testkit::this_test!());
    }
}
