//! `kafkade-scan`: the scanner for an app's container (spec 008, contracts/cli.md).
//!
//! ```text
//! kafkade-scan [--markers FILE] [--secrets FILE] [--allow-empty ROOT]... [--exclude PATH --reason CODE]... ROOT...
//! ```
//!
//! Exits 0 when the scan passed, 1 with findings or failures, and 2 for bad input. Markers and secrets come only
//! from files, so nothing private is on the command line.

use kafkade_testkit::scan::{Reason, Scan};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use zeroize::Zeroizing;

const USAGE: &str = "usage: kafkade-scan [--markers FILE] [--secrets FILE] [--allow-empty ROOT]... \
[--exclude PATH --reason export|fixture|system]... ROOT...";

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1).collect()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("kafkade-scan: {message}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Lines of a file, without blank lines and `#` comments.
fn lines(path: &OsString) -> Result<Vec<Zeroizing<String>>, String> {
    let text = Zeroizing::new(std::fs::read_to_string(path).map_err(|_| "a file can't be read")?);
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| Zeroizing::new(l.to_owned()))
        .collect())
}

fn decode_hex(text: &str, number: usize) -> Result<Zeroizing<Vec<u8>>, String> {
    let bad = || format!("secret {number} isn't hexadecimal");
    if !text.len().is_multiple_of(2) {
        return Err(bad());
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(text.len() / 2));
    for i in (0..text.len()).step_by(2) {
        let pair = text.get(i..i + 2).ok_or_else(bad)?;
        bytes.push(u8::from_str_radix(pair, 16).map_err(|_| bad())?);
    }
    Ok(bytes)
}

fn reason(code: Option<OsString>) -> Result<Reason, String> {
    match code.as_deref().and_then(|c| c.to_str()) {
        Some("export") => Ok(Reason::Export),
        Some("fixture") => Ok(Reason::Fixture),
        Some("system") => Ok(Reason::System),
        _ => Err("--reason is export, fixture or system".into()),
    }
}

fn run(args: Vec<OsString>) -> Result<bool, String> {
    let mut markers = Vec::new();
    let mut secrets = Vec::new();
    let mut roots: Vec<(PathBuf, bool)> = Vec::new();
    let mut allow_empty = Vec::new();
    let mut exclusions = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--markers") => {
                let file = args.next().ok_or("--markers needs a file")?;
                markers.extend(lines(&file)?);
            }
            Some("--secrets") => {
                let file = args.next().ok_or("--secrets needs a file")?;
                for line in lines(&file)? {
                    secrets.push(decode_hex(&line, secrets.len() + 1)?);
                }
            }
            Some("--allow-empty") => {
                allow_empty.push(PathBuf::from(
                    args.next().ok_or("--allow-empty needs a folder")?,
                ));
            }
            Some("--exclude") => {
                let path = PathBuf::from(args.next().ok_or("--exclude needs a path")?);
                if args.next().as_deref().and_then(|a| a.to_str()) != Some("--reason") {
                    return Err("--exclude needs --reason after its path".into());
                }
                exclusions.push((path, reason(args.next())?));
            }
            Some(option) if option.starts_with("--") => return Err("unknown option".into()),
            _ => roots.push((PathBuf::from(arg), false)),
        }
    }
    for root in &allow_empty {
        let mut named = false;
        for entry in roots.iter_mut().filter(|(r, _)| r == root) {
            entry.1 = true;
            named = true;
        }
        if !named {
            return Err("--allow-empty names a folder that isn't scanned".into());
        }
    }
    let mut scan = Scan::new();
    for marker in &markers {
        scan = scan.marker(marker);
    }
    for secret in &secrets {
        scan = scan.secret(secret);
    }
    for (root, may_be_empty) in &roots {
        scan = if *may_be_empty {
            scan.root_may_be_empty(root)
        } else {
            scan.root(root)
        };
    }
    for (path, reason) in exclusions {
        scan = scan.exclude(path, reason);
    }
    let report = scan.run().map_err(|e| e.to_string())?;
    println!("{report}");
    Ok(report.passed())
}
