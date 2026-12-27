# Quickstart: proving it works

Nothing here works yet. The contract is in [contracts/prototype-types.md](contracts/prototype-types.md).

## Bindings proof

The maintainer creates these branches. Agents don't.

| Repository | Branch | Holds |
| --- | --- | --- |
| kafkade-core | `proof/kafkadekit-types` | The prototype package and its tests |
| rook | `proof/kafkadekit-types` | The Rust types, adapter and tests; the package from kafkade-core's branch |
| toku | `proof/kafkadekit-types` | The same, through the C interface |

1. In kafkade-core: `swift test` passes on the Mac.
2. In rook and toku: the Rust tests pass. Then each app's usual Apple build and tests run the adapter's tests on an
   iPhone simulator and a Mac.
3. Open a **draft** pull request in rook and in toku. Don't use `pr-submit`, which turns on automatic merging. Each
   app's required check must pass. rook's pull request title starts with `chore:`.
4. Record in the plan: each test's result, each adapter's size, the copies at the boundary, and the 1 MiB time.

## `rusqlite` proof

1. kento, kora, ldgr and rook: record the latest green CI run on each main branch, already on 0.44.
2. brega: on a branch `proof/rusqlite-0.44`, change `rusqlite` to 0.44 and the storage crate's low-level SQLite
   library to 0.41. Open a draft pull request; brega's required check must pass.
3. fond and toku: record the latest green CI run on each main branch once it is on 0.44 with kafkade-core's runner
   (toku since toku#351; fond after its spec 003 adoption, when the maintainer says it is ready).

## Afterwards

Close every draft unmerged and delete every proof branch, here and in the apps. Confirm that no main branch changed.
