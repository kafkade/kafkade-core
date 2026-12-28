//! The vector helper (spec 008, User Story 5, contracts/vectors.md).
//!
//! Reads a shared vector file, gives every case a route, runs the ones routed here, and fails a case whose
//! expected fields weren't all read, so a test can't pass by checking less than the file says.
//!
//! ```no_run
//! use kafkade_testkit::vectors::{Route, VectorFile};
//!
//! let file = VectorFile::load("vectors/crypt/v0.json", "kafkade-crypt test vectors", 0).expect("a vector file");
//! let ran = file.run(
//!     |case| if case.has_random() { Route::Elsewhere("needs fixed random bytes") } else { Route::Run },
//!     |case| {
//!         let _input = case.input();
//!         let _expected = case.expect().all();
//!         Ok(())
//!     },
//! );
//! assert_eq!(ran.ran.len() + ran.elsewhere.len(), file.len());
//! ```

use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::ops::Index;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

/// The case fields a vector file may have.
const FIELDS: [&str; 6] = ["id", "op", "input", "expect", "random", "covers"];

static NULL: Value = Value::Null;

/// Why a vector file was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VectorError {
    /// The file couldn't be read.
    Unreadable,
    /// The text isn't JSON.
    NotJson,
    /// The top level lacks `format`, `format_version` or `cases`.
    NoTopLevel,
    /// `format` isn't the one the test named.
    WrongFormat,
    /// `format_version` isn't the one the test named.
    WrongVersion,
    /// `cases` is empty.
    NoCases,
    /// Two cases share this id.
    RepeatedId(String),
    /// The case at this position, with its id if it has one, lacks a field or has one the format doesn't have.
    BadCase { index: usize, id: Option<String> },
}

impl fmt::Display for VectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VectorError::Unreadable => f.write_str("the vector file can't be read"),
            VectorError::NotJson => f.write_str("the vector file isn't JSON"),
            VectorError::NoTopLevel => {
                f.write_str("the vector file needs format, format_version and cases")
            }
            VectorError::WrongFormat => f.write_str("the vector file is another format"),
            VectorError::WrongVersion => f.write_str("the vector file is another version"),
            VectorError::NoCases => f.write_str("the vector file has no cases"),
            VectorError::RepeatedId(id) => write!(f, "two cases are called {id}"),
            VectorError::BadCase { index, id } => write!(
                f,
                "case {index} ({}) needs id, op, input and expect, and nothing but those, random and covers",
                id.as_deref().unwrap_or("no id")
            ),
        }
    }
}

impl std::error::Error for VectorError {}

/// A vector file, read and checked.
#[derive(Debug)]
pub struct VectorFile {
    cases: Vec<Value>,
}

impl VectorFile {
    /// Reads `path`, refusing it unless its `format` and `format_version` are the ones given.
    pub fn load(
        path: impl AsRef<Path>,
        format: &str,
        version: u64,
    ) -> Result<VectorFile, VectorError> {
        let text = std::fs::read_to_string(path).map_err(|_| VectorError::Unreadable)?;
        VectorFile::parse(&text, format, version)
    }

    /// Reads vector text, such as a file a test includes at build time.
    pub fn parse(text: &str, format: &str, version: u64) -> Result<VectorFile, VectorError> {
        let all: Value = serde_json::from_str(text).map_err(|_| VectorError::NotJson)?;
        let (Some(found_format), Some(found_version), Some(cases)) = (
            all.get("format").and_then(Value::as_str),
            all.get("format_version").and_then(Value::as_u64),
            all.get("cases").and_then(Value::as_array),
        ) else {
            return Err(VectorError::NoTopLevel);
        };
        if found_format != format {
            return Err(VectorError::WrongFormat);
        }
        if found_version != version {
            return Err(VectorError::WrongVersion);
        }
        if cases.is_empty() {
            return Err(VectorError::NoCases);
        }
        let mut ids = BTreeSet::new();
        for (index, case) in cases.iter().enumerate() {
            let id = case.get("id").and_then(Value::as_str);
            let bad = || VectorError::BadCase {
                index,
                id: id.map(str::to_owned),
            };
            let object = case.as_object().ok_or_else(bad)?;
            let well_formed = id.is_some()
                && object.get("op").is_some_and(Value::is_string)
                && object.get("input").is_some_and(Value::is_object)
                && object.get("expect").is_some_and(Value::is_object)
                && object.keys().all(|k| FIELDS.contains(&k.as_str()));
            if !well_formed {
                return Err(bad());
            }
            let id = id.unwrap_or_default();
            if !ids.insert(id) {
                return Err(VectorError::RepeatedId(id.to_owned()));
            }
        }
        Ok(VectorFile {
            cases: cases.clone(),
        })
    }

    /// How many cases the file has.
    pub fn len(&self) -> usize {
        self.cases.len()
    }

    /// Always false: a file without cases is refused.
    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
    }

    /// Every case, for checks outside [`VectorFile::run`]. Reads here aren't tracked.
    pub fn cases(&self) -> impl Iterator<Item = Case<'_>> {
        self.cases.iter().map(Case::new)
    }

    /// Routes every case, runs those routed here, and panics with every failure together.
    #[track_caller]
    pub fn run(
        &self,
        route: impl Fn(&Case<'_>) -> Route,
        check: impl Fn(&Case<'_>) -> Result<(), String>,
    ) -> Ran {
        match self.try_run(route, check) {
            Ok(ran) => ran,
            Err(failures) => panic!(
                "{} vector cases failed:\n{}",
                failures.len(),
                failures.join("\n")
            ),
        }
    }

    /// As [`VectorFile::run`], returning the failures instead of panicking.
    pub fn try_run(
        &self,
        route: impl Fn(&Case<'_>) -> Route,
        check: impl Fn(&Case<'_>) -> Result<(), String>,
    ) -> Result<Ran, Vec<String>> {
        let mut ran = Ran::default();
        let mut failures = Vec::new();
        for value in &self.cases {
            let case = Case::new(value);
            match route(&case) {
                Route::Elsewhere(reason) if reason.trim().is_empty() => {
                    failures.push(format!("{}: routed elsewhere without a reason", case.id()));
                }
                Route::Elsewhere(_) => ran.elsewhere.push(case.id().to_owned()),
                Route::Run => {
                    ran.ran.push(case.id().to_owned());
                    let outcome = panic::catch_unwind(AssertUnwindSafe(|| check(&case)));
                    match outcome {
                        Ok(Ok(())) => {
                            for field in case.unread_expect() {
                                failures
                                    .push(format!("{}: expect.{field} was never read", case.id()));
                            }
                            if !case.expects_refusal() {
                                for field in case.unread_input() {
                                    failures.push(format!(
                                        "{}: input.{field} was never read",
                                        case.id()
                                    ));
                                }
                            }
                        }
                        Ok(Err(message)) => failures.push(format!("{}: {message}", case.id())),
                        Err(payload) => failures.push(format!(
                            "{}: panicked: {}",
                            case.id(),
                            panic_message(&*payload)
                        )),
                    }
                }
            }
        }
        if failures.is_empty() {
            Ok(ran)
        } else {
            Err(failures)
        }
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message")
}

/// Where a case is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// In this test.
    Run,
    /// In another test, for the reason given, which must not be empty.
    Elsewhere(&'static str),
}

/// The ids a run checked and routed elsewhere, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    pub ran: Vec<String>,
    pub elsewhere: Vec<String>,
}

/// One case. Reading its `input` and `expect` fields records which were read.
pub struct Case<'a> {
    value: &'a Value,
    input_read: RefCell<BTreeSet<String>>,
    expect_read: RefCell<BTreeSet<String>>,
}

impl fmt::Debug for Case<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Case({})", self.id())
    }
}

impl<'a> Case<'a> {
    fn new(value: &'a Value) -> Case<'a> {
        Case {
            value,
            input_read: RefCell::new(BTreeSet::new()),
            expect_read: RefCell::new(BTreeSet::new()),
        }
    }

    pub fn id(&self) -> &'a str {
        self.value["id"].as_str().unwrap_or_default()
    }

    pub fn op(&self) -> &'a str {
        self.value["op"].as_str().unwrap_or_default()
    }

    /// Whether the case gives the random bytes its result was made with.
    pub fn has_random(&self) -> bool {
        self.value.get("random").is_some()
    }

    /// The random bytes, as written in the file, or null.
    pub fn random(&self) -> &'a Value {
        self.value.get("random").unwrap_or(&NULL)
    }

    /// Whether the case expects a refusal: its `expect` has `error`.
    pub fn expects_refusal(&self) -> bool {
        self.object("expect").contains_key("error")
    }

    /// The case's input. Each field read through it is recorded.
    pub fn input(&self) -> Fields<'a, '_> {
        Fields {
            map: self.object("input"),
            read: &self.input_read,
        }
    }

    /// What the case expects. Each field read through it is recorded.
    pub fn expect(&self) -> Fields<'a, '_> {
        Fields {
            map: self.object("expect"),
            read: &self.expect_read,
        }
    }

    fn object(&self, field: &str) -> &'a Map<String, Value> {
        static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
        self.value
            .get(field)
            .and_then(Value::as_object)
            .unwrap_or_else(|| EMPTY.get_or_init(Map::new))
    }

    fn unread_input(&self) -> Vec<String> {
        unread(self.object("input"), &self.input_read.borrow())
    }

    fn unread_expect(&self) -> Vec<String> {
        unread(self.object("expect"), &self.expect_read.borrow())
    }
}

fn unread(map: &Map<String, Value>, read: &BTreeSet<String>) -> Vec<String> {
    map.keys().filter(|k| !read.contains(*k)).cloned().collect()
}

/// A case's `input` or `expect`. Indexing it, `fields["key"]`, records the field as read and gives null for a field
/// that isn't there.
pub struct Fields<'a, 'c> {
    map: &'a Map<String, Value>,
    read: &'c RefCell<BTreeSet<String>>,
}

impl fmt::Debug for Fields<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fields({} fields)", self.map.len())
    }
}

impl<'a> Fields<'a, '_> {
    /// The field, if present, recorded as read.
    pub fn get(&self, field: &str) -> Option<&'a Value> {
        self.read.borrow_mut().insert(field.to_owned());
        self.map.get(field)
    }

    /// A text field, recorded as read.
    ///
    /// # Panics
    ///
    /// If it is missing or not text.
    #[track_caller]
    pub fn str(&self, field: &str) -> &'a str {
        self.get(field)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{field} is not text"))
    }

    /// A hexadecimal field as bytes, recorded as read.
    ///
    /// # Panics
    ///
    /// If it is missing or not hexadecimal.
    #[track_caller]
    pub fn hex(&self, field: &str) -> Vec<u8> {
        hex(self.str(field))
    }

    /// Every field, all recorded as read: for comparing a whole result with what was expected.
    pub fn all(&self) -> Value {
        let mut read = self.read.borrow_mut();
        read.extend(self.map.keys().cloned());
        Value::Object(self.map.clone())
    }
}

impl<'a> Index<&str> for Fields<'a, '_> {
    type Output = Value;

    fn index(&self, field: &str) -> &Value {
        self.get(field).unwrap_or(&NULL)
    }
}

/// Decodes hexadecimal text.
///
/// # Panics
///
/// If the text isn't hexadecimal.
#[track_caller]
pub fn hex(text: &str) -> Vec<u8> {
    assert!(text.len().is_multiple_of(2), "hexadecimal of odd length");
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hexadecimal"))
        .collect()
}
