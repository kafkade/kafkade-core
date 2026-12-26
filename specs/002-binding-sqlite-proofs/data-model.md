# Data model: the prototype types

These exist only on the proof branches and are discarded afterwards (D5). The exact Swift and Rust shapes are in
[contracts/prototype-types.md](contracts/prototype-types.md).

## KafkadeKit side (Swift, shared)

| Type | Holds | Rules |
| --- | --- | --- |
| **Identifier** | Text | 1 to 255 bytes of UTF-8. Any language |
| **Change token** | Bytes | 0 to 1 KiB. Opaque: nothing reads inside it |
| **Record** | An identifier, bytes, and an optional change token | Bytes 0 to 1 MiB |
| **Failure** | One of: not found (with the identifier), conflict (with the current change token), refused (with a reason from a fixed list), unavailable | Its description never includes bytes |
| **Save result** | Either a change token, or a failure | |

Every type is a value that can be shared between threads, and can be compared for equality.

## App side (Rust, in each app)

Each app has matching types in its own Rust code, named for the app, such as rook's `ProofRecord`. The adapter in the
app converts:

```text
KafkadeKit value ──adapter──▶ binding ──▶ app's Rust value
       ▲                                          │
       └──────adapter◀── binding ◀────────────────┘
```

## Proof result

For the `rusqlite` proof, one row per active app:

| Field | Meaning |
| --- | --- |
| App | One of the seven |
| Version tried | 0.44 |
| Outcome | Passed, or blocked |
| Evidence | The CI run or test command |
| Blocker | For a blocked app: the library, the highest version it allows, and what removes it |

For the bindings proof, one row per binding style: the adapter's size, the copies at the boundary, the 1 MiB round-trip
time, and anything awkward.
