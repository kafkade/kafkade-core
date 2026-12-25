# Contract: the own list

The public list of security problems in kafkade-core's own packages. It lives at
`security/affected.json` on this repository's main branch. It isn't a saved or synced app format; those
are in the [vault format](../../../docs/vault-format.md).

## Example

```json
{
  "format": 1,
  "releases": [
    { "version": "0.0.1", "fixes": [] },
    { "version": "0.0.2", "fixes": ["KC-2026-001"] }
  ],
  "problems": [
    {
      "id": "KC-2026-001",
      "rehearsal": true,
      "summary": "REHEARSAL. Not a real problem. Tests how fast a fix reaches the apps.",
      "packages": [
        { "kind": "rust", "name": "kafkade-rehearsal" },
        { "kind": "swift", "name": "KafkadeKit" }
      ],
      "affected": [{ "from": "0.0.1", "before": "0.0.2" }],
      "fixed": "0.0.2",
      "advisory": null
    }
  ]
}
```

## Fields

- **`format`**: always 1. A reader refuses any other number.
- **`releases`**: every release, oldest first. `fixes` is always present. An empty list is the statement
  "this release fixes no security problem" (FR-018).
- **`id`**: `KC-<year>-<three digits>`. Never reused or removed.
- **`rehearsal`**: true only for a pretend problem. Its summary must start with `REHEARSAL`.
- **`packages`**: `rust` with a crate name, or `swift` with `KafkadeKit`. Swift records don't say which
  module an app uses, so every app using the package counts.
- **`affected`**: one or more ranges. `from` is included and `before` isn't.
- **`fixed`**: the first version to move to. It must be outside every affected range, and that release's
  `fixes` must name this problem.
- **`advisory`**: a public link, or null until there is one.

## Rules

- No field may name an app or say how to attack the problem.
- An entry joins the list in the same release pull request as its fix, which is merged only when the tag
  is about to be pushed (P3).
- A correction changes `affected`, `packages`, `summary` or `advisory` in a normal pull request, with no
  release.

## A reader must accept

1. The example above.
2. An empty list: format 1, no releases, no problems, when no release tag exists.
3. A problem with two ranges, such as 0.1.0 to 0.1.4 and 0.2.0 to 0.2.1.
4. One release newer than the newest tag. This is normal for the few minutes before the tag is pushed.

## A reader must refuse

Any of these makes the run incomplete, never clear:

1. A missing file, broken JSON, or an unknown `format`.
2. A missing, unknown or repeated field, or a wrong type.
3. A repeated problem `id` or release version, or releases out of order.
4. A version that isn't three plain numbers, such as `1.2`, `v1.2.3` or `latest`.
5. A range whose `before` isn't higher than its `from`.
6. A `fixed` version inside an affected range, or not in `releases`.
7. A release that fixes an unknown problem, or a problem whose fixing release doesn't name it.
8. A release tag with no entry in `releases`, or more than one entry without a tag.
9. `rehearsal: true` without the `REHEARSAL` summary, or a rehearsal that names a package other than
   `kafkade-rehearsal` and `KafkadeKit`.

Example files for each case go in `security/examples/`. This repository's checks and the private check
both have to pass all of them.
