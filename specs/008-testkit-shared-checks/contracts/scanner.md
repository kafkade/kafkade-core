# Contract: the scanner and the secrecy check

Module `kafkade_testkit::scan`. Names are as planned; the implementation may adjust spelling, not behaviour. The data
model is in [data-model.md](../data-model.md).

## Inputs

| Input | Rule | Refused with |
| --- | --- | --- |
| Marker | 12 or more ASCII letters or digits | `ScanError::WeakMarker(n)` |
| Secret | 16 or more bytes | `ScanError::ShortSecret(n)` |
| Root | A path to a folder that isn't itself a symbolic link; `may_be_empty` is off unless the test sets it | `ScanFailure::RootMissing` or `RootIsLink` when scanned |
| Exclusion | An exact path to a file under a root that isn't a folder: a regular file, or a FIFO, socket or device file. A reason code: `Export` (a copy the person asked for), `Fixture` (a test's own plaintext input) or `System` (a file the system keeps there) | `ScanError::BadExclusion(n)` |

Each root is resolved to its real path once, before the scan, so a linked parent folder, such as `/var` on macOS, leads
to the real folder; the scan then never follows a link below it. An exclusion is resolved only as far as its root: the
part below the root is matched as written, and an exclusion with a symbolic link anywhere below the root, itself
included, is refused, so excluding a link can never exempt the file it points to.

A scan needs at least one root and at least one marker or secret. `n` is the input's number, never its value.

**The caller keeps the roots still.** Nothing may write under a root while it is scanned: the app has stopped, or the
interruption check's child has been killed and waited for. The scanner detects the changes listed below, but can't
promise to see every change made during a scan.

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

The search reports **overlapping** matches, so a pattern inside another, or two forms that share bytes, are each found.
One byte string that belongs to several patterns or forms counts for each. Matches across the pieces a file is read in
are found. Memory doesn't grow with file size.

## When a scan fails

A scan **passes** only when it read every file and found nothing. It **fails** with findings, or with a reason:

| Case | Reason |
| --- | --- |
| A root is missing or isn't a folder | `RootMissing(root)` |
| A root is a symbolic link | `RootIsLink(root)` |
| A root gave no regular file that was read, because it is empty or everything in it is excluded, and may not be empty | `RootEmpty(root)` |
| A folder can't be listed, or one of its entries can't be inspected | `Unreadable(path)` |
| A file can't be opened or read | `Unreadable(path)` |
| A file's length or modification time differs before and after its read, or it disappeared | `Changed(path)` |
| A second listing at the end differs from the first: an entry added, removed, or with a new length or modification time | `Changed(path)` |
| A FIFO, socket or device file that isn't excluded | `NotRegular(path)` |

Symbolic links below a root aren't followed, and don't fail the scan; the report lists each one as not read.

## The report

`Report` holds, in this order: each root with the number of files and bytes read; the findings; links not read;
exclusions with their reasons; failures; and the line "Searched only: UTF-8, UTF-16LE and UTF-16BE text, file names, raw,
hexadecimal, base64 and decimal bytes. Files deleted while open, compressed or transformed content aren't found."

A finding is a path, a pattern number (`marker 2`, `secret 1`) and its form (`utf-16le`, `name`, `base64`).

**A report holds no scanned content, and no marker or secret.** It does name paths, so roots and file names must be
made up, as all test data is. Every path printed, roots included, has any part that contains a marker or secret, in
any letter case or form, replaced by `<name with marker 2>`. Exclusion reasons are fixed codes, so no free text reaches the report. `Debug` for markers and secrets prints only their number.

`Report::passed()` is true only with no findings and no failures. `Report::assert_passed()` panics with the report.

## The secrecy check for text

`secrecy::check(texts: &[&str], secrets: &[Secret]) -> Result<(), Leak>`

Searches each text for each secret in every secret form above. `Leak` names the text's number, the secret's number and
the form, never the text.

## Errors and output

The module writes nothing to standard output or error, and logs nothing. It has no network access, and changes no
file it scans.
