# Contract: the `kafkade-scan` command

The scanner for app containers (spec D1), a binary in `kafkade-testkit` (P3). Same rules as the
[scanner](scanner.md).

## Installing

```bash
cargo install --locked --git https://github.com/kafkade/kafkade-core --tag vX.Y.Z kafkade-testkit --bin kafkade-scan
```

## Running

```text
kafkade-scan [--markers FILE] [--secrets FILE] [--allow-empty ROOT]... [--exclude PATH --reason TEXT]... ROOT...
```

| Option | Meaning |
| --- | --- |
| `--markers FILE` | One marker per line; blank lines and lines starting with `#` are skipped |
| `--secrets FILE` | One secret per line, in hexadecimal; the same skipping |
| `--allow-empty ROOT` | That root may have no files |
| `--exclude PATH --reason TEXT` | Exclude one file, with its reason, which the report lists |
| `ROOT...` | One or more folders to scan |

Markers and secrets come only from files, never the command line, which other processes and shell history can read.
At least one of `--markers` and `--secrets` is needed.

## Output and exit status

The report, as the [scanner](scanner.md#the-report) prints it, on standard output.

| Status | Meaning |
| --- | --- |
| 0 | Passed |
| 1 | Findings or failures |
| 2 | Bad options, or a weak marker, short secret or bad exclusion |

## For an app

For example, on a Simulator after the app's tests:

```bash
kafkade-scan --markers markers.txt --secrets secrets.txt "$(xcrun simctl get_app_container booted <bundle id> data)"
```

The app writes its own markers and made-up secrets to those files in its tests, and keeps a deliberate export outside
the container or excludes it by path.
