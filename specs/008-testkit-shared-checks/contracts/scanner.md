# Contract: the scanner and the secrecy check

Module `kafkade_testkit::scan`. Names are as planned; the implementation may adjust spelling, not behaviour. The data
model is in [data-model.md](../data-model.md).

## Inputs

| Input | Rule | Refused with |
| --- | --- | --- |
| Marker | 12 or more ASCII letters or digits | `ScanError::WeakMarker(n)` |
| Secret | 16 or more bytes | `ScanError::ShortSecret(n)` |
| Root | A path to a folder; `may_be_empty` is off unless the test sets it | |
| Exclusion | An exact path to a regular file under a root, and a reason that isn't empty | `ScanError::BadExclusion(n)` |

A scan needs at least one root and at least one marker or secret. `n` is the input's number, never its value.

## What is searched

For each regular file under each root, without following links:

| Pattern | Forms | Letter case |
| --- | --- | --- |
| Marker | UTF-8, UTF-16LE, UTF-16BE | Ignored, ASCII only |
| Marker | Every file and folder name, below the root | Ignored |
| Secret | Raw bytes | Exact |
| Secret | Hexadecimal | Ignored |
| Secret | Base64, standard and URL-safe, any alignment, padded or not | Exact |
| Secret | Decimal bytes joined by `", "` or `","` | Exact |

Matches across the pieces a file is read in are found. Memory doesn't grow with file size.

## When a scan fails

A scan **passes** only when it read every file and found nothing. It **fails** with findings, or with a reason:

| Case | Reason |
| --- | --- |
| A root is missing or isn't a folder | `RootMissing(root)` |
| A root has no regular files and may not be empty | `RootEmpty(root)` |
| A file can't be opened or read | `Unreadable(path)` |
| A file's length or modification time changed while it was read, or it disappeared | `Changed(path)` |
| A FIFO, socket or device file that isn't excluded | `NotRegular(path)` |

Symbolic links aren't followed, and don't fail the scan; the report lists each one as not read.

## The report

`Report` holds, in this order: each root with the number of files and bytes read; the findings; links not read;
exclusions with their reasons; failures; and the line "Searched only: UTF-8, UTF-16LE and UTF-16BE text, file names, raw,
hexadecimal, base64 and decimal bytes. Compressed or transformed content isn't found."

A finding is a path, a pattern number (`marker 2`, `secret 1`) and its form (`utf-16le`, `name`, `base64`).

**Nothing in a report is copied from a scanned file or an input.** Every path printed, roots included, has any part
that contains a marker or secret, in any letter case, replaced by `<name with marker 2>`. `Debug` for markers and
secrets prints only their number. Reasons for exclusions are written by the test and printed as given.

`Report::passed()` is true only with no findings and no failures. `Report::assert_passed()` panics with the report.

## The secrecy check for text

`secrecy::check(texts: &[&str], secrets: &[Secret]) -> Result<(), Leak>`

Searches each text for each secret in every secret form above. `Leak` names the text's number, the secret's number and
the form, never the text.

## Errors and output

The module writes nothing to standard output or error, and logs nothing. It has no network access, and changes no
file it scans.
