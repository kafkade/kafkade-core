//! Paths without markers or secrets (spec 008, contracts/scanner.md "The report").

use crate::pattern::{Pattern, Patterns, Searcher};
use std::path::{Component, Path};

/// Hides the parts of paths that hold a marker, in any letter case or encoding, or a secret in any written form.
#[derive(Debug)]
pub(crate) struct Redactor<'a> {
    patterns: &'a Patterns,
    searcher: &'a Searcher,
}

impl<'a> Redactor<'a> {
    pub(crate) fn new(patterns: &'a Patterns, searcher: &'a Searcher) -> Redactor<'a> {
        Redactor { patterns, searcher }
    }

    /// `path` with `/` between its parts, and each part that holds a marker or secret replaced.
    pub(crate) fn path(&self, path: &Path) -> String {
        let mut parts = Vec::new();
        let mut absolute = false;
        for component in path.components() {
            match component {
                Component::RootDir => absolute = true,
                Component::Prefix(prefix) => {
                    parts.push(self.part(&prefix.as_os_str().to_string_lossy()))
                }
                Component::CurDir => parts.push(".".to_owned()),
                Component::ParentDir => parts.push("..".to_owned()),
                Component::Normal(name) => parts.push(self.part(&name.to_string_lossy())),
            }
        }
        let joined = parts.join("/");
        if absolute {
            format!("/{joined}")
        } else {
            joined
        }
    }

    fn part(&self, part: &str) -> String {
        if let Some(n) = self.patterns.marker_in_name(part) {
            return format!("<name with marker {n}>");
        }
        match self.searcher.first(part.as_bytes()) {
            Some((Pattern::Marker(n), _)) => format!("<name with marker {n}>"),
            Some((Pattern::Secret(n), _)) => format!("<name with secret {n}>"),
            None => part.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: &str = "KTKMARK7Q2X9ZZ";
    const SECRET: &[u8; 16] = b"made-up secret!!";

    #[test]
    fn parts_holding_a_marker_or_secret_are_hidden() {
        let patterns = Patterns::new(&[MARKER], &[SECRET]).unwrap();
        let searcher = Searcher::new(&patterns);
        let redactor = Redactor::new(&patterns, &searcher);
        let hex = crate::pattern::hex(SECRET);
        let path = Path::new("/tmp/ok/notes-ktkmark7q2x9zz-1/a").join(format!("key-{hex}.bin"));
        assert_eq!(
            redactor.path(&path),
            "/tmp/ok/<name with marker 1>/a/<name with secret 1>"
        );
        assert_eq!(redactor.path(Path::new("plain/file.txt")), "plain/file.txt");
    }
}
