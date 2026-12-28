# Data model: kafkade-testkit

Nothing here is saved; these are the crate's values in memory. The [contracts](contracts/) give each one's rules.

| Entity | Fields | Rules |
| --- | --- | --- |
| `Marker` | text, number | 12+ ASCII letters or digits; shown only as its number |
| `Secret` | bytes, number | 16+ bytes; shown only as its number; wiped from memory when dropped |
| `Root` | path, `may_be_empty` | A folder that isn't itself a link, resolved to its real path; must give at least one file read, unless `may_be_empty` |
| `Exclusion` | path, reason | An exact path under a root that isn't a folder, with no link below the root; reason is `Export`, `Fixture` or `System` |
| `Finding` | path (redacted), pattern (marker or secret, number), form | From overlapping matches; kept as a set: one per file, pattern and form |
| `Form` | `utf8`, `utf16le`, `utf16be`, `name`, `raw`, `hex`, `base64`, `decimal` | |
| `ScanFailure` | `RootMissing`, `RootIsLink`, `RootEmpty`, `Unreadable`, `Changed`, `NotRegular`, each with a redacted path | Any one fails the scan |
| `Report` | roots with files and bytes read, findings, links not read, exclusions, failures, the searched-forms line, `passed` | `passed` is true only with no findings and no failures |
| `Leak` | text number, secret number, form | From the secrecy check |
| `Interruption` | setup, operation, check, markers, secrets, extra roots, witness, expect points, expect ticks, timeout | Built in the test; children run only the operation or the check; the check returns a fixed code; timeout 60 seconds unless set |
| `Stop` | `Point(name)`, `Tick(k)`, `Finished` | Repeatable by name or number |
| `Witness` | path, bytes | `bytes` is the file's first 16; after a run the file must exist and start with them |
| `VectorFile` | format, version, cases | Refused unless the format, version and fields are as given |
| `Case` | id, op, input, expect, random, covers, fields read | Fails if an expect field is left unread, or an input field unless the case expects a refusal |
| `Route` | `Run`, or `Elsewhere` with a reason | Every case gets one; the reason isn't empty |

## States of one interruption run

```text
setup (parent) → child started → [stopped at point or tick → killed] or [finished, successful exit] or [timed out → killed]
              → parent: wait for the child → witness → scan → check, in a second child → passed or failed
```
