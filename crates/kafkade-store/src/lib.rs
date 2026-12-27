//! Shared storage for the kafkade apps.
//!
//! For now this is one piece: a runner that applies an app's numbered SQL migrations to a
//! database the app has already opened and unlocked. Each step runs as one all-or-nothing
//! transaction. Progress lives in the database's own header: `user_version` holds the last step
//! applied, and `application_id` marks which migration set the file belongs to, so no extra
//! table is added.
//!
//! The runner never opens or creates a file, never sees a key, and never logs. Its errors name
//! the set, step and step name, never the database's contents.
//!
//! Migrate right after opening, before creating any temporary table: SQLite sends a step's
//! changes to a temporary table that has the same name as one the step uses. An app with its
//! own busy handler should use a timeout instead, because the runner can't restore a handler.
//!
//! ```no_run
//! use kafkade_store::{Migration, MigrationSet};
//!
//! static STEPS: &[Migration] = &[Migration {
//!     step: 1,
//!     name: "initial_schema",
//!     sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
//! }];
//! static SET: MigrationSet = MigrationSet::new("example-widgets", STEPS);
//!
//! # fn run(conn: &mut rusqlite::Connection) -> Result<(), kafkade_store::StoreError> {
//! SET.migrate(conn)?;
//! # Ok(()) }
//! ```

#![deny(unsafe_code)]

mod create;
mod engine;
mod error;
mod files;
mod key;
mod open;
mod outcome;
mod runner;
mod set;

pub use create::create;
pub use error::StoreError;
pub use open::open;
pub use outcome::{KeyCheckState, Library, OpenError, Opened, Provider, Repair, UnsafeEngine};
pub use runner::Progress;
pub use set::{Migration, MigrationSet};
