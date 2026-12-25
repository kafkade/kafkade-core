# Licensing

Decided on 2026-12-25: **AGPL-3.0 for every kafkade app, shared package and server,
plus a [names policy](../TRADEMARKS.md).** This is general information, not legal
advice.

This repository uses it from the start, as `AGPL-3.0-only`. The apps keep their
current licences until each one is changed.

## Why

The goal is to stay open source while making it hard for a copy to break the
[privacy promise](../README.md#the-promise-it-serves).

- **No open source licence can forbid tracking.** By
  [definition](https://opensource.org/osd), it can't restrict what software is used
  for.
- **AGPL makes tracking visible.** Anyone who distributes a changed app, or runs a
  changed server for others, must offer them the source of all of it.
- **The names carry the promise.** A changed version needs its own name.

MPL-2.0 was considered. It works file by file, so a copy could put a tracker in a new
file and [keep that file private](https://www.mozilla.org/en-US/MPL/2.0/FAQ/).
Apache-2.0 and MIT allow fully closed copies.

## What it costs

- Few companies will use the shared packages, because their apps would have to be
  AGPL too.
- Outside code needs a rule before it can ship in the App Store. Until there is one,
  outside code isn't accepted.
- Versions already released under MIT or Apache-2.0 stay available on those terms.

## Changing an app

1. List any code, data or test vectors that came from elsewhere. They keep their own
   terms.
2. Check that every dependency allows AGPL-3.0, and add `AGPL-3.0-only` to the app's
   allowed licences.
3. Replace the licence file and the `license` field in every package.
4. Add or link the names policy.
5. Update the licence decision, the contribution guide and the README.
6. Note the change and its date in the changelog.

**An app must be relicensed before it ships a shared package**, because the
combined app has to follow the AGPL.
