# Contract: Keychain item names for the vault format

The format names the synced items (`root.<library_id>.<key id>` and `header.<library_id>.<commit>`), but not the
device-only ones. Plan P2 proposes adding these to the [vault format](../../../docs/vault-format.md#keys), under
"Keys", after the table, so every app and later shared code, such as deletion in Phase 2, finds them the same way.
This is the wording proposed, for the maintainer to read before it goes into the format as the first task.

> **Device-only Keychain items** are named, with `<library_id>` in lowercase hexadecimal:
>
> | Item | Name | Policy |
> | --- | --- | --- |
> | Database key | `database.<library_id>` | Standard |
> | Vault key | `vault.<library_id>` | Protected |
> | The key header revision and commit a device remembers | `header-seen.<library_id>` | Protected |
>
> They never sync, and are always in a "this device only" class.

The remembered revision's bytes are `kafkade-crypt`'s to define when ldgr needs them; Swift only keeps them.
