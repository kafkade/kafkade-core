//! Shared checks for the kafkade apps' tests ([spec 008](https://github.com/kafkade/kafkade-core/blob/main/specs/008-testkit-shared-checks/spec.md)).
//!
//! **For tests only.** Add this crate under `[dev-dependencies]`; it never ships in an app.
//!
//! - [`scan`]: finds made-up markers and keys left readable in a library's files, journals, caches and temporary
//!   files, and fails closed when it can't read everything.
//! - [`interrupt`]: runs an operation in a child process, stops it at named points and counted ticks, and checks
//!   what it left behind.
//! - [`secrecy`]: checks that texts, such as errors and logs, hold no key.
//! - [`vectors`]: reads a shared vector file and runs every case, refusals included.
//!
//! Nothing here writes to standard output or error, logs, or reaches the network. Reports hold no scanned content and
//! no marker or secret.

mod pattern;
mod redact;

pub mod child;
pub mod interrupt;
pub mod scan;
pub mod secrecy;
pub mod vectors;

pub use pattern::{Form, Pattern};
