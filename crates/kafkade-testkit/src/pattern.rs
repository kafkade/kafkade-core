//! Markers, secrets and the forms the scanner searches for (spec 008, research R5, contracts/scanner.md).

use aho_corasick::{AhoCorasick, MatchKind};
use std::fmt;
use zeroize::Zeroizing;

/// The shortest marker accepted: shorter ones could match by chance.
pub(crate) const MIN_MARKER: usize = 12;
/// The shortest secret accepted, in bytes.
pub(crate) const MIN_SECRET: usize = 16;

/// Which input a finding is about, by its number from 1. Never its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pattern {
    /// The marker with this number.
    Marker(usize),
    /// The secret with this number.
    Secret(usize),
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Pattern::Marker(n) => write!(f, "marker {n}"),
            Pattern::Secret(n) => write!(f, "secret {n}"),
        }
    }
}

/// How a pattern was written where it was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Form {
    /// A marker as UTF-8 text, in any letter case.
    Utf8,
    /// A marker as UTF-16, little-endian.
    Utf16Le,
    /// A marker as UTF-16, big-endian.
    Utf16Be,
    /// A marker in a file or folder name.
    Name,
    /// A secret's own bytes.
    Raw,
    /// A secret in hexadecimal, either case.
    Hex,
    /// A secret in base64, standard or URL-safe.
    Base64,
    /// A secret as decimal bytes, joined by `", "` or `","`.
    Decimal,
}

impl fmt::Display for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Form::Utf8 => "utf-8",
            Form::Utf16Le => "utf-16le",
            Form::Utf16Be => "utf-16be",
            Form::Name => "name",
            Form::Raw => "raw",
            Form::Hex => "hexadecimal",
            Form::Base64 => "base64",
            Form::Decimal => "decimal",
        })
    }
}

/// Why a marker or secret was refused. Names its number, never its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputError {
    WeakMarker(usize),
    ShortSecret(usize),
}

/// A made-up marker. Its `Debug` shows only its number.
pub(crate) struct Marker {
    pub(crate) number: usize,
    pub(crate) text: String,
}

impl fmt::Debug for Marker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Marker({})", self.number)
    }
}

/// Made-up secret bytes, wiped from memory when dropped. Its `Debug` shows only its number.
pub(crate) struct Secret {
    pub(crate) number: usize,
    pub(crate) bytes: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({})", self.number)
    }
}

/// One byte string to search for, and every pattern and form it stands for.
pub(crate) struct Needle {
    pub(crate) bytes: Zeroizing<Vec<u8>>,
    pub(crate) meanings: Vec<(Pattern, Form)>,
}

/// The markers and secrets of one scan or check, and the byte strings they become.
pub(crate) struct Patterns {
    pub(crate) markers: Vec<Marker>,
    pub(crate) secrets: Vec<Secret>,
    /// Searched ignoring ASCII letter case: markers in every encoding, secrets in hexadecimal.
    pub(crate) folded: Vec<Needle>,
    /// Searched exactly: secrets' raw bytes, base64 and decimal forms.
    pub(crate) exact: Vec<Needle>,
}

impl fmt::Debug for Patterns {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Patterns({} markers, {} secrets)",
            self.markers.len(),
            self.secrets.len()
        )
    }
}

impl Patterns {
    pub(crate) fn new(markers: &[&str], secrets: &[&[u8]]) -> Result<Patterns, InputError> {
        let mut checked_markers = Vec::new();
        for (i, text) in markers.iter().enumerate() {
            let number = i + 1;
            if text.len() < MIN_MARKER || !text.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(InputError::WeakMarker(number));
            }
            checked_markers.push(Marker {
                number,
                text: (*text).to_owned(),
            });
        }
        let mut checked_secrets = Vec::new();
        for (i, bytes) in secrets.iter().enumerate() {
            let number = i + 1;
            if bytes.len() < MIN_SECRET {
                return Err(InputError::ShortSecret(number));
            }
            checked_secrets.push(Secret {
                number,
                bytes: Zeroizing::new(bytes.to_vec()),
            });
        }
        let mut folded = Vec::new();
        let mut exact = Vec::new();
        for marker in &checked_markers {
            let pattern = Pattern::Marker(marker.number);
            add(
                &mut folded,
                marker.text.as_bytes().to_vec(),
                pattern,
                Form::Utf8,
            );
            add(
                &mut folded,
                utf16(&marker.text, false),
                pattern,
                Form::Utf16Le,
            );
            add(
                &mut folded,
                utf16(&marker.text, true),
                pattern,
                Form::Utf16Be,
            );
        }
        for secret in &checked_secrets {
            let pattern = Pattern::Secret(secret.number);
            add(&mut exact, secret.bytes.to_vec(), pattern, Form::Raw);
            add(
                &mut folded,
                hex(&secret.bytes).into_bytes(),
                pattern,
                Form::Hex,
            );
            for core in base64_cores(&secret.bytes) {
                add(&mut exact, core.into_bytes(), pattern, Form::Base64);
            }
            for separator in [", ", ","] {
                add(
                    &mut exact,
                    decimal(&secret.bytes, separator).into_bytes(),
                    pattern,
                    Form::Decimal,
                );
            }
        }
        Ok(Patterns {
            markers: checked_markers,
            secrets: checked_secrets,
            folded,
            exact,
        })
    }

    /// The longest byte string searched for, so a match across two pieces of a file is still found.
    pub(crate) fn longest(&self) -> usize {
        self.folded
            .iter()
            .chain(&self.exact)
            .map(|n| n.bytes.len())
            .max()
            .unwrap_or(0)
    }

    /// The first marker in `name`, in any letter case.
    pub(crate) fn marker_in_name(&self, name: &str) -> Option<usize> {
        let lower = name.to_ascii_lowercase();
        self.markers
            .iter()
            .find(|m| lower.contains(&m.text.to_ascii_lowercase()))
            .map(|m| m.number)
    }
}

/// Searches bytes for every needle at once, reporting overlapping matches (research R4).
pub(crate) struct Searcher {
    folded: Option<AhoCorasick>,
    exact: Option<AhoCorasick>,
    folded_meanings: Vec<Vec<(Pattern, Form)>>,
    exact_meanings: Vec<Vec<(Pattern, Form)>>,
}

impl fmt::Debug for Searcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Searcher(..)")
    }
}

impl Searcher {
    pub(crate) fn new(patterns: &Patterns) -> Searcher {
        let build = |needles: &[Needle], fold: bool| {
            if needles.is_empty() {
                return None;
            }
            Some(
                AhoCorasick::builder()
                    .ascii_case_insensitive(fold)
                    .match_kind(MatchKind::Standard)
                    .build(needles.iter().map(|n| n.bytes.as_slice()))
                    .expect("a handful of short patterns always builds"),
            )
        };
        Searcher {
            folded: build(&patterns.folded, true),
            exact: build(&patterns.exact, false),
            folded_meanings: patterns.folded.iter().map(|n| n.meanings.clone()).collect(),
            exact_meanings: patterns.exact.iter().map(|n| n.meanings.clone()).collect(),
        }
    }

    /// Calls `found` for every pattern and form matched anywhere in `haystack`, overlapping matches included.
    pub(crate) fn find(&self, haystack: &[u8], mut found: impl FnMut(Pattern, Form)) {
        for (automaton, meanings) in [
            (&self.folded, &self.folded_meanings),
            (&self.exact, &self.exact_meanings),
        ] {
            if let Some(automaton) = automaton {
                for m in automaton.find_overlapping_iter(haystack) {
                    for &(pattern, form) in &meanings[m.pattern().as_usize()] {
                        found(pattern, form);
                    }
                }
            }
        }
    }

    /// The first pattern found in `haystack`, if any.
    pub(crate) fn first(&self, haystack: &[u8]) -> Option<(Pattern, Form)> {
        let mut first = None;
        self.find(haystack, |p, f| {
            if first.is_none() {
                first = Some((p, f));
            }
        });
        first
    }
}

/// Adds `bytes` to `needles`, or the meaning to the needle that already has exactly those bytes.
fn add(needles: &mut Vec<Needle>, bytes: Vec<u8>, pattern: Pattern, form: Form) {
    let bytes = Zeroizing::new(bytes);
    if let Some(needle) = needles.iter_mut().find(|n| *n.bytes == *bytes) {
        if !needle.meanings.contains(&(pattern, form)) {
            needle.meanings.push((pattern, form));
        }
        return;
    }
    needles.push(Needle {
        bytes,
        meanings: vec![(pattern, form)],
    });
}

pub(crate) fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| {
            if big_endian {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            }
        })
        .collect()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn decimal(bytes: &[u8], separator: &str) -> String {
    bytes
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(separator)
}

pub(crate) const STANDARD: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub(crate) const URL_SAFE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 with padding, in the given alphabet.
pub(crate) fn base64(bytes: &[u8], alphabet: &[u8; 64]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(alphabet[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The part of a secret's base64 that is the same wherever the secret sits in a longer base64 text: for each of the
/// three offsets, the groups of four characters made only from the secret's bytes. Both alphabets (research R5).
pub(crate) fn base64_cores(secret: &[u8]) -> Vec<String> {
    let mut cores = Vec::new();
    for alphabet in [STANDARD, URL_SAFE] {
        for offset in 0..3 {
            let mut shifted = vec![0u8; offset];
            shifted.extend_from_slice(secret);
            let encoded = base64(&shifted, alphabet);
            // A group that holds a byte before the secret changes with what comes before it.
            let start = if offset == 0 { 0 } else { 4 };
            // A last group with fewer than three bytes changes with what comes after it.
            let end = if shifted.len().is_multiple_of(3) {
                encoded.len()
            } else {
                encoded.len() - 4
            };
            if end > start {
                let core = encoded[start..end].to_owned();
                if !cores.contains(&core) {
                    cores.push(core);
                }
            }
        }
    }
    cores
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: &str = "KTKMARK7Q2X9ZZ";
    const SECRET: &[u8; 16] = b"made-up secret!!";

    #[test]
    fn markers_and_secrets_are_checked() {
        assert_eq!(
            Patterns::new(&["SHORT1"], &[]).unwrap_err(),
            InputError::WeakMarker(1)
        );
        assert_eq!(
            Patterns::new(&[MARKER, "WITH-A-HYPHEN-1"], &[]).unwrap_err(),
            InputError::WeakMarker(2)
        );
        assert_eq!(
            Patterns::new(&[], &[b"fifteen bytes.."]).unwrap_err(),
            InputError::ShortSecret(1)
        );
        assert!(Patterns::new(&[MARKER], &[SECRET]).is_ok());
    }

    #[test]
    fn utf16_has_both_byte_orders() {
        assert_eq!(utf16("Ab", false), [b'A', 0, b'b', 0]);
        assert_eq!(utf16("Ab", true), [0, b'A', 0, b'b']);
    }

    #[test]
    fn hex_and_decimal_are_as_written_by_hand() {
        assert_eq!(hex(&[0x00, 0xab, 0x10]), "00ab10");
        assert_eq!(decimal(&[7, 200, 0], ", "), "7, 200, 0");
        assert_eq!(decimal(&[7, 200, 0], ","), "7,200,0");
    }

    #[test]
    fn base64_matches_known_values() {
        // RFC 4648, section 10.
        assert_eq!(base64(b"foobar", STANDARD), "Zm9vYmFy");
        assert_eq!(base64(b"fooba", STANDARD), "Zm9vYmE=");
        assert_eq!(base64(b"foob", STANDARD), "Zm9vYg==");
        assert_eq!(base64(&[0xfb, 0xff], STANDARD), "+/8=");
        assert_eq!(base64(&[0xfb, 0xff], URL_SAFE), "-_8=");
    }

    #[test]
    fn a_base64_core_is_inside_the_secret_s_base64_at_every_offset() {
        let secret = b"made-up secret, never a real one";
        let cores = base64_cores(secret);
        for alphabet in [STANDARD, URL_SAFE] {
            for before in 0..3 {
                for after in 0..3 {
                    let mut text = vec![0x55u8; before];
                    text.extend_from_slice(secret);
                    text.extend(std::iter::repeat_n(0xaa, after));
                    let encoded = base64(&text, alphabet);
                    let unpadded = encoded.trim_end_matches('=');
                    assert!(
                        cores.iter().any(|c| unpadded.contains(c.as_str())),
                        "{before} before, {after} after"
                    );
                }
            }
        }
    }

    #[test]
    fn the_same_bytes_keep_every_meaning() {
        let lower = MARKER.to_ascii_lowercase();
        let patterns = Patterns::new(&[MARKER, MARKER], &[]).unwrap();
        let utf8 = patterns
            .folded
            .iter()
            .find(|n| *n.bytes == *MARKER.as_bytes())
            .unwrap();
        assert_eq!(
            utf8.meanings,
            [
                (Pattern::Marker(1), Form::Utf8),
                (Pattern::Marker(2), Form::Utf8)
            ]
        );
        assert_eq!(patterns.marker_in_name(&format!("a-{lower}.txt")), Some(1));
        assert_eq!(patterns.marker_in_name("plain.txt"), None);
    }

    #[test]
    fn overlapping_matches_are_each_found() {
        // The second marker starts inside the first, so a search that skips past a match would miss it.
        let first = "AAAAKTKMARK7Q2X9";
        let second = "KTKMARK7Q2X9ZZZZ";
        let patterns = Patterns::new(&[first, second], &[]).unwrap();
        let searcher = Searcher::new(&patterns);
        let mut found = Vec::new();
        searcher.find(b"..aaaaktkmark7q2x9zzzz..", |p, f| found.push((p, f)));
        found.sort();
        assert_eq!(
            found,
            [
                (Pattern::Marker(1), Form::Utf8),
                (Pattern::Marker(2), Form::Utf8)
            ]
        );
    }

    #[test]
    fn debug_shows_numbers_only() {
        let patterns = Patterns::new(&[MARKER], &[SECRET]).unwrap();
        let text = format!(
            "{:?} {:?} {:?}",
            patterns, patterns.markers[0], patterns.secrets[0]
        );
        assert_eq!(text, "Patterns(1 markers, 1 secrets) Marker(1) Secret(1)");
    }
}
