# Contract: the prototype types and both boundaries

Temporary. Nothing here merges into an app (D1) or stays in this repository (D5).

## KafkadeKit prototype (Swift)

A package called `KafkadeKit` with one module, `KafkadeProof`, for iOS 17 and macOS 14 or later, in Swift 6 language
mode. No dependencies, and no Rust, generated bindings or C code.

```swift
public struct KafkadeID: Hashable, Sendable          // init?(_ text: String): nil if empty or over 255 UTF-8 bytes
public struct ChangeToken: Hashable, Sendable        // init?(_ bytes: Data): nil if over 1 KiB
public struct SealedRecord: Equatable, Sendable {    // init? fails if payload is over 1 MiB
    public let id: KafkadeID
    public let payload: Data
    public let token: ChangeToken?
}
public enum RefusalReason: Sendable { case tooLarge, wrongKind, notAllowed }
public enum KafkadeFailure: Error, Equatable, Sendable {
    case notFound(KafkadeID)
    case conflict(current: ChangeToken)
    case refused(RefusalReason)
    case unavailable
}
public typealias SaveResult = Result<ChangeToken, KafkadeFailure>
```

Every type's `description` and `debugDescription` show sizes, never bytes: `SealedRecord(id: note-1, payload: 12 bytes)`.

## What each app proves

Each app's Rust code offers four operations through its own binding:

| Operation | Does |
| --- | --- |
| Echo a record | Returns the record unchanged |
| Echo a failure | Returns the failure unchanged, so failures cross from Swift to Rust and back |
| Save | Returns a new change token, or the failure the test asks for |
| Size | Returns the payload's length, to time a 1 MiB crossing in one direction |

The adapter in each app is the only code that knows both KafkadeKit's types and the app's binding.

## rook: UniFFI

- Rust: records and a typed error with one case per failure, in a new file in `rook-ffi`. Bytes are `Vec<u8>`.
- Swift: an adapter in RookKit converting both ways, and its tests in RookKit's test target.
- A Rust panic must arrive in Swift as a thrown error, never as a crash. UniFFI already does this.

## toku: C interface

Following toku's existing rules:

- Every function returns a status. A new status means "typed failure". A second function then reports the failure's kind
  and its identifier or change token.
- Inputs are pointer and length, owned by Swift and copied by Rust.
- Outputs are written into buffers that Swift provides. If a buffer is too small, the function reports the size needed
  and writes nothing. Rust never returns memory that Swift must free.
- A panic returns toku's existing panic status.
- Swift: an adapter in TokuKit's FFI folder converting both ways, and its tests in TokuKit's test target.

## Test cases, the same in both apps

1. Each type round trip, with: empty payload, 1 MiB payload, no token, a 1 KiB token, and identifiers `note-1`,
   `Café-ñ`, `日本語-記録` and `🙂`.
2. Each failure case from Swift to Rust and back, and raised in Rust.
3. Limits refused before crossing: a 256-byte identifier, a token over 1 KiB, a payload over 1 MiB.
4. A payload with the marker `KAFKADE-PROOF-SECRET-MARKER` never appears in any description, debug output or failure
   message, in Swift or Rust.
5. A Rust panic surfaces as an error.
