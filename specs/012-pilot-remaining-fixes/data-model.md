# Data model: the pilots' remaining shared findings

No saved byte changes. These are the values the new calls return. The exact interface is in
[contracts/](contracts/).

## PasswordSettings (new, `kafkade-crypt`)

| Field | Meaning | Rule |
| --- | --- | --- |
| `settings` | The header's `HashingSettings` (`m_kib`, `t`, `p`) | As the header holds them; trusted only after `verify` or an unlock accepts the header, and unlocking refuses settings outside the format's limits |
| `salt` | The password slot's 32-byte salt | Not secret; never sent off the device with the slot |

`KeyHeader::password_settings` returns `None` for a recovery-only header.

## NameKind and FolderContents (new, `kafkade-store`)

| `NameKind` | When |
| --- | --- |
| `LibraryFile` | Exactly the database's name, or with `-journal`, `-wal`, `-shm` or `.kchk` added |
| `Leftover(Leftover)` | Exactly a leftover name, as `LibraryPaths::leftover` says |
| `Lease` | Exactly `.lease` added to the database's name |
| `Other` | Every other name, including look-alikes and names that aren't valid text |

`FolderContents` holds every name in the folder in exactly one of `library_files`, `leftovers`, `lease` (present or
not) and `other`, as raw names.

## Present without a key (`kafkade-store`)

`present(db)` returns the same `Present` `inspect` reports, from names only. No file is opened.

## FolderInspection (changed, `KafkadeProtection`)

| Case | Meaning |
| --- | --- |
| `.inspected([URL: Inspection])` | The folder and everything in it, as today |
| `.unreadable(.missing)` | Nothing at that path |
| `.unreadable(.notAFolder)` | Something that isn't a folder |
| `.unreadable(.failed(code))` | The folder couldn't be listed |

## FaceID (renamed case)

`none` becomes `notRequired`; `userPresence` and `currentBiometry` are unchanged.

## Interruption secrets (`kafkade-testkit`)

| Source | When it is read | Lifetime |
| --- | --- | --- |
| `secret(bytes)` | Before the run | The whole check |
| `secrets_from(f)` (new) | In the parent, before each stop's scan, on that run's folder | That scan only, then wiped |

## Child (new, `kafkade-testkit`)

| State | Parent | Child |
| --- | --- | --- |
| Starting | `Child::start` re-runs the test with a role, and waits for ready | `child::role()` is set |
| Holding | The test does its work | Called `ready()`, in `wait_until_done()` |
| Done | `Child` dropped, even on panic: says done, waits for exit | Returns, ends |
