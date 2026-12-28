//! The secrecy check for text (spec 008, User Story 4, contracts/scanner.md "The secrecy check for text").
//!
//! ```
//! use kafkade_testkit::secrecy;
//!
//! let key = [7u8; 32];
//! let error = String::from("the database doesn't open");
//! secrecy::check(&[&error], &[&key]).expect("no key in the text");
//! ```

use crate::pattern::{Form, Patterns, Searcher};
use std::fmt;

/// Where a secret was found in text: the text's number and the secret's number, from 1, and the form. Never the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leak {
    pub text: usize,
    pub secret: usize,
    pub form: Form,
}

impl fmt::Display for Leak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "text {} holds secret {} as {}",
            self.text, self.secret, self.form
        )
    }
}

impl std::error::Error for Leak {}

/// Checks each text for each secret in every form the scanner searches for: raw bytes, hexadecimal in either case,
/// base64 in either alphabet at any offset, and decimal bytes. Returns the first leak.
///
/// # Panics
///
/// If a secret is shorter than 16 bytes, which would match by chance. The message names its number only.
pub fn check(texts: &[&str], secrets: &[&[u8]]) -> Result<(), Leak> {
    let patterns = match Patterns::new(&[], secrets) {
        Ok(p) => p,
        Err(_) => panic!("every secret needs 16 or more bytes"),
    };
    let searcher = Searcher::new(&patterns);
    for (i, text) in texts.iter().enumerate() {
        if let Some((crate::Pattern::Secret(n), form)) = searcher.first(text.as_bytes()) {
            return Err(Leak {
                text: i + 1,
                secret: n,
                form,
            });
        }
    }
    Ok(())
}
