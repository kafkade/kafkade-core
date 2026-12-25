# Data model: Version check

Only the own list is public. Its exact layout is in [contracts/own-list.md](contracts/own-list.md).

## App entry (private configuration)

| Field | Meaning | Rule |
| --- | --- | --- |
| Name, repository | Which app | Unique; seven entries, no pildora |
| Shipped crate | The Rust crate built into the app | Must exist in the lock file, or the app is unknown |
| Expected files | Lock files and Swift project files | A missing one makes the app unknown. An extra one is read and pointed out |
| Required check | The app's merge check, such as `CI Pass` | Used only in a rehearsal |

## Package in use

App, file, language, name, version, origin (`crates.io`, `github` or `local`), and for GitHub the
address, tag and commit. `may ship` or `doesn't ship`.

Rust packages are identified by crate name. Swift packages are identified by address, in lower case
and without `https://` or `.git`.

## Finding

| Field | Meaning |
| --- | --- |
| Key | App + package + version + problem. Aliases of one advisory make one finding |
| Kind | `affected`, `possible match`, `unknown`, `mismatch`, `ignored` or `notice` |
| Fixed version | Or "no fix available" |
| Source | Own list, or the advisory's identifier and link |
| First seen, last seen | Dates |

Which kinds matter:

| Kind | Alerts when new | Blocks the all-clear |
| --- | --- | --- |
| Affected, possible match, unknown | Yes | Yes |
| Mismatch (Rust and Swift on different kafkade-core versions) | Yes | No |
| Ignored by the app | No | No |
| Notice, such as unmaintained (P2) | No | No |

An app can ignore an outside advisory, but not an own-list match. "Possible match" is for a package
from GitHub that shares a name with a vulnerable crates.io one.

### Life of a finding

```text
new ──alert──▶ open ──app read again and it's gone──▶ resolved
                │  ▲
                └──┘ app or source couldn't be read: stays open, marked "not rechecked"
```

A resolved finding that comes back is new again.

## Run

Reason (`schedule`, `release`, `manual`, `rehearsal`), start and end, the commit read for each app, each
source's result, and one outcome:

| Outcome | When | Signal to the monitor |
| --- | --- | --- |
| Clear | Everything read; nothing blocks the all-clear | Yes |
| Needs attention | Everything read; something blocks it | Yes |
| Incomplete | An app, source or list couldn't be read or trusted | No |

A one-app run updates only that app and never signals the monitor or gives an all-clear.

## Rehearsal record

The old and new test versions, when the fix was released, and for each app four steps:

```text
waiting ──▶ old version seen ──▶ fixed version seen ──▶ ready
            (Rust and Swift)      (Rust and Swift)       (required check passed)
```

It passes only if all seven are "ready" on the release's calendar day in the maintainer's time zone.
An app that was never seen on the old version fails the rehearsal.
