# Data model: KafkadeKeychain and KafkadeProtection Swift modules

## Keychain items

Every item is a generic password in the data protection Keychain, never synchronizable (spec D1).

| Field | Meaning | Rule |
| --- | --- | --- |
| `service` | The app's service name, such as its bundle identifier | From the app; not empty |
| `name` | The item's name (`kSecAttrAccount`) | From [the names below](#item-names), or the app's own |
| `accessGroup` | The app's Keychain access group | From the app; required and not empty. Without one, Apple writes to the default group but reads from every group the app can reach |
| `availability` | When the item can be read | `whileUnlocked` or `afterFirstUnlock`, both "this device only" |
| `faceID` | Whether reading needs authentication | `none`, `userPresence` or `currentBiometry` (research R3). Any value but `none` means "when passcode set, this device only" |
| `bytes` | The secret | 1 to 4,096 bytes; never logged, printed or copied into an error |

### Item names

Proposed in [contracts/item-names.md](contracts/item-names.md), for the format (plan P2):

| Item | Name | Policy | Bytes |
| --- | --- | --- | --- |
| Database key | `database.<library_id>` | Standard | 32, from `kafkade-crypt` |
| Vault key | `vault.<library_id>` | Protected | 32, from `kafkade-crypt` |
| Remembered key header | `header-seen.<library_id>` | Protected | As `kafkade-crypt` defines them; opaque here |

`<library_id>` is the 16-byte id in lowercase hexadecimal. The module builds these names from a library id; an app
may also pass its own name for anything else it keeps.

## Read results

| Result | When |
| --- | --- |
| `found(bytes)` | The item was read |
| `missing` | No such item |
| `notAvailableNow` | The device is locked, or hasn't been unlocked since it started |
| `cancelled` | The person cancelled Face ID or the passcode |
| `authenticationFailed` | Face ID, Touch ID or the passcode failed |
| `noLongerUsable` | A `currentBiometry` item after the enrolled faces or fingerprints changed |
| `failed(status)` | Any other Keychain status, as its number only |

Saving returns `saved`, `alreadyExists` (when replacing wasn't allowed), `passcodeNotSet` (Face ID asked for on a
device without a passcode), or `failed(status)`. Deleting a missing item is not an error.

## Protection requests

| Field | Rule |
| --- | --- |
| `folder` | An existing folder the app owns |
| `protection` | `complete`, `completeUnlessOpen` or `completeUntilFirstUserAuthentication`; never "none" |
| `excludeFromBackup` | Whether to exclude the folder and its contents from device backups |

Results: `applied`, `notSupported` (the platform lacks the class, such as macOS), or `failed(errorCode)`. Reading back
returns, for the folder and each file, its class and whether it is excluded.

## Cover state

One pure decision: show the cover when the scene isn't active. The app supplies the cover view.
