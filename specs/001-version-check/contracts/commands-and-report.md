# Contract: commands and report

What the maintainer uses. All of it is private.

## Commands

| Command | What it does |
| --- | --- |
| `version-check run` | Runs on this Mac and prints the report. Changes nothing on GitHub |
| `version-check run --app <name>` | The same for one app |
| `version-check start [--app <name>]` | Starts the GitHub job, waits, and prints the outcome and a link |
| `version-check start --release v<version>` | The same, after a release. The release command calls this |
| `version-check rehearse --from v<old> --to v<new>` | Reads the rehearsal branches and updates the rehearsal report |

| Exit code | Meaning |
| --- | --- |
| 0 | Clear |
| 1 | Needs attention |
| 2 | Incomplete |
| 64 | Wrong use, such as an unknown app name |

`release tag --push`, run in kafkade-core, calls `version-check start --release` after the tag is pushed. If
that fails, it says so clearly and gives the command to run by hand. It doesn't undo the release.

## The report issue

- One issue titled **Version check**, labelled `version-check`. Open while anything needs attention, closed
  when all is clear, and reopened when something new appears.
- The rehearsal has its own issue, titled **Rehearsal**, so the two never mix.
- A new or changed finding adds one short comment that mentions the maintainer. An unchanged one doesn't.
- The job never writes to a public repository, and never links to an app's issue or pull request.

Made-up example:

```text
NEEDS ATTENTION · last complete run 2026-12-25 06:17 · started by release v0.0.2

Update these apps
| App      | Package           | Has   | Move to | Where      | Ships    |
| -------- | ----------------- | ----- | ------- | ---------- | -------- |
| exampleA | kafkade-example   | 0.1.0 | 0.1.1   | Cargo.lock | may ship |

Couldn't tell
| exampleB | Swift | No committed Package.resolved |

Clear: exampleC, exampleD
Ignored by the app: 2 · Notices: 5   (details below)

"Clear" describes each app's main branch, not what is installed on a phone.
```

If the report is too long for an issue, the job shortens the ignored and notice sections first. It never
drops an app that needs attention; if it still doesn't fit, the run fails as incomplete.

## The monitor

After each complete run of all apps, the job calls one secret address with no content. Nothing about apps,
packages or results is sent. If no call comes for 36 hours, the monitor emails the maintainer (P1).
