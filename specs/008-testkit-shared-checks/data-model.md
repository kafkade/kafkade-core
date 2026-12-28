# Data model: kafkade-testkit

Nothing here is saved; these are the crate's values in memory. The [contracts](contracts/) give each one's rules.

| Entity | Fields | Rules |
| --- | --- | --- |
| `Marker` | text, number | 12+ ASCII letters or digits; shown only as its number |
| `Secret` | bytes, number | 16+ bytes; shown only as its number; wiped from memory when dropped |
| `Root` | path, `may_be_empty` | Must be a folder; empty only if allowed |
| `Exclusion` | exact path, reason | A regular file under a root; reason not empty |
| `Finding` | path (redacted), pattern (marker or secret, number), form | Kept as a set: one per file, pattern and form |
| `Form` | `utf8`, `utf16le`, `utf16be`, `name`, `raw`, `hex`, `base64`, `decimal` | |
| `ScanFailure` | `RootMissing`, `RootEmpty`, `Unreadable`, `Changed`, `NotRegular`, each with a redacted path | Any one fails the scan |
| `Report` | roots with files and bytes read, findings, links not read, exclusions, failures, the searched-forms line | Passes only with no findings and no failures |
| `Leak` | text number, secret number, form | From the secrecy check |
| `Interruption` | setup, operation, check, markers, secrets, extra roots, witness | Built in the test; runs in parent and child |
| `Stop` | `Point(name)`, `Tick(k)`, `Finished` | Repeatable by name or number |
| `Witness` | path, first 16 bytes | After a run the file must exist with the same bytes |
| `VectorFile` | format, version, cases | Refused unless the format, version and fields are as given |
| `Case` | id, op, input, expect, random, covers, fields read | Fails if any input or expect field is left unread |
| `Ops` | operations run, operations elsewhere with reasons | Every case's op must be in one of them |

## States of one interruption run

```text
setup (parent) → child started → [stopped at point or tick → killed] or [finished]
              → parent: wait for the child → check → witness → scan → passed or failed
```
