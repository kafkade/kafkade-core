#![cfg(feature = "sqlcipher-tests")]
//! An app-shaped example (spec 008, FR-024, SC-009): a made-up notes app runs the four shared checks with only
//! kafkade-store, kafkade-crypt and kafkade-testkit, as an app would in its own tests. Everything here is made up;
//! nothing is shared with kafkade-store's own tests.

use kafkade_crypt::{AppId, DatabaseKey};
use kafkade_store::{Library, Migration, MigrationSet, OpenError, Provider, Repair};
use kafkade_testkit::interrupt::{self, Interruption, Stop};
use kafkade_testkit::scan::Scan;
use kafkade_testkit::{secrecy, this_test};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// The app's own marker, typed into every piece of content its journeys write.
const MARKER: &str = "EXAMPLENOTES7Q2X";
/// The app's made-up database key.
const KEY: [u8; 32] = *b"example notes made-up key 32 by!";

static MIGRATIONS: &[Migration] = &[
    Migration {
        step: 1,
        name: "notes",
        sql: "CREATE TABLE note (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL);",
    },
    Migration {
        step: 2,
        name: "search",
        sql: "CREATE INDEX note_title ON note (title);",
    },
];
static SCHEMA: MigrationSet = MigrationSet::new("example-notes", MIGRATIONS);

fn app() -> AppId {
    AppId::new("example-notes").unwrap()
}

fn key() -> DatabaseKey {
    DatabaseKey::from_bytes(&KEY)
}

fn library_path(dir: &Path) -> PathBuf {
    dir.join("notes.db")
}

/// The app's "first launch": create the library, already at the schema's last step.
fn first_launch(dir: &Path) -> Library {
    kafkade_store::create(
        &library_path(dir),
        &key(),
        &app(),
        Provider::OpenSsl,
        &SCHEMA,
        SCHEMA.last_step(),
    )
    .expect("a new library")
}

fn launch(dir: &Path, repair: Repair) -> Result<Library, OpenError> {
    kafkade_store::open(
        &library_path(dir),
        &key(),
        &app(),
        Provider::OpenSsl,
        repair,
    )
    .map(|opened| opened.library)
}

/// The app's journey: write notes whose title and body hold the marker.
fn write_notes(library: &Library, count: u32) {
    library
        .execute_batch(&format!(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {count})
             INSERT INTO note (title, body)
             SELECT 'Groceries {MARKER} ' || i, 'Buy made-up things, {MARKER} ' || i FROM n;"
        ))
        .expect("notes written");
}

fn note_count(library: &Library) -> Result<i64, &'static str> {
    library
        .query_row("SELECT count(*) FROM note", [], |r| r.get(0))
        .map_err(|_| "cant-read")
}

struct Container(PathBuf);

impl Container {
    fn new() -> Container {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "example-notes-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("Caches")).unwrap();
        Container(path)
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// C1 and C2: after the app's journeys, nothing in its container is readable, and its key isn't in any file.
#[test]
fn c1_c2_nothing_readable_and_no_key_at_rest() {
    let container = Container::new();
    let library = first_launch(&container.0);
    write_notes(&library, 50);
    // The app also keeps a cache; here, the count of notes only.
    fs::write(container.0.join("Caches/count"), b"50").unwrap();
    drop(library);
    let report = Scan::new()
        .marker(MARKER)
        .secret(&KEY)
        .root(&container.0)
        .root(container.0.join("Caches"))
        .run()
        .unwrap();
    report.assert_passed();
}

/// C2: no error the app could show or log holds its key.
#[test]
fn c2_no_key_in_error_text() {
    let container = Container::new();
    let mut texts = Vec::new();
    let missing = launch(&container.0, Repair::Refuse).unwrap_err();
    texts.push(format!("{missing} {missing:?}"));
    drop(first_launch(&container.0));
    let wrong = kafkade_store::open(
        &library_path(&container.0),
        &DatabaseKey::from_bytes(&[3; 32]),
        &app(),
        Provider::OpenSsl,
        Repair::Refuse,
    )
    .unwrap_err();
    texts.push(format!("{wrong} {wrong:?}"));
    let all: Vec<&str> = texts.iter().map(String::as_str).collect();
    assert_eq!(secrecy::check(&all, &[&KEY]), Ok(()));
}

/// C3 and C4: the app's first launch, interrupted, leaves nothing or a library that opens, at a whole step.
#[test]
fn c3_c4_an_interrupted_first_launch() {
    Interruption::new()
        .operation(|dir| {
            interrupt::point("before the first launch");
            // Created at the first step and migrated the rest of the way, so the migration can be interrupted too.
            let mut library = kafkade_store::create(
                &library_path(dir),
                &key(),
                &app(),
                Provider::OpenSsl,
                &SCHEMA,
                1,
            )
            .unwrap();
            interrupt::point("created");
            library
                .progress_handler(
                    1,
                    Some(|| {
                        interrupt::tick();
                        false
                    }),
                )
                .unwrap();
            SCHEMA.migrate(&mut library).unwrap();
            interrupt::point("migrated");
        })
        .check(|dir, stop| {
            let before = *stop == Stop::Point("before the first launch#1".to_owned());
            match launch(dir, Repair::AllowIfKeyCheckMatches) {
                Err(OpenError::NotFound) if before => Ok(()),
                Err(_) => Err("no-library-after-create"),
                Ok(_) if before => Err("a-library-before-create"),
                Ok(_) => Ok(()),
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .may_be_empty()
        .expect_points(&["before the first launch", "created", "migrated"])
        .expect_ticks()
        .run(&this_test!());
}

/// C3 and C4: saving notes, interrupted anywhere, leaves the notes from before or after, and nothing readable.
#[test]
fn c3_c4_an_interrupted_save() {
    Interruption::new()
        .setup(|dir| write_notes(&first_launch(dir), 20))
        .operation(|dir| {
            let mut library = launch(dir, Repair::Refuse).unwrap();
            library
                .progress_handler(
                    1,
                    Some(|| {
                        interrupt::tick();
                        false
                    }),
                )
                .unwrap();
            library
                .execute_batch("PRAGMA cache_size = 2; BEGIN;")
                .unwrap();
            write_notes(&library, 300);
            interrupt::point("before the commit");
            library.execute_batch("COMMIT;").unwrap();
            interrupt::point("after the commit");
        })
        .check(|dir, _| {
            let library = launch(dir, Repair::AllowIfKeyCheckMatches).map_err(|_| "didnt-open")?;
            match note_count(&library)? {
                20 | 320 => Ok(()),
                _ => Err("part-of-a-save"),
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .witness("notes.db")
        .expect_points(&["before the commit", "after the commit"])
        .expect_ticks()
        .run(&this_test!());
}
