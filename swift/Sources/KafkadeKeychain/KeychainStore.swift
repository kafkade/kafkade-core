import Foundation

/// Somewhere to keep secrets: the real Keychain (`SystemKeychain`) or, in an app's tests, `KafkadeTestSupport`'s
/// `KeychainDouble`. It only keeps bytes and reports what happened; what a result means is the app's Rust code's
/// decision.
///
/// This protocol is the intended test seam: an app's code takes a `KeychainStore`, and its tests pass
/// `KeychainDouble`, whose `failNext…` calls make each result happen, or a conformer of the app's own.
public protocol KeychainStore: Sendable {
    /// Saves `bytes` as `item`. Without `replacing`, an existing item is left alone and the result is `alreadyExists`.
    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult
    /// Reads `item`. `prompt` is only the text the system shows when the item needs Face ID; it decides nothing.
    func read(_ item: KeychainItem, prompt: String?) -> ReadResult
    /// Deletes `item`. Deleting a missing item is `deleted`. It finds the item by service, name and access group only;
    /// availability and Face ID don't take part, so any `KeychainItem` with a listed name deletes it (spec 011, D5).
    func delete(_ item: KeychainItem) -> DeleteResult
    /// Whether `item` is there, by service, name and access group, without any prompt and without reading its bytes.
    /// An item that needs Face ID, or whose enrolment changed, exists. What that means for a library is the app's
    /// decision (spec 011, FR-022).
    func exists(_ item: KeychainItem) -> ExistsResult
    /// The names of every item under `service` and `accessGroup`, sorted, without any prompt and without reading any
    /// bytes. Complete or a failure, never short. List while the device is unlocked (spec 011, research R7).
    func list(service: String, accessGroup: String) -> ListResult
}
