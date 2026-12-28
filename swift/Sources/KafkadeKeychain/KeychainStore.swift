import Foundation

/// Somewhere to keep secrets: the real Keychain (`SystemKeychain`) or, in an app's tests, `KafkadeTestSupport`'s
/// `KeychainDouble`. It only keeps bytes and reports what happened; what a result means is the app's Rust code's
/// decision.
public protocol KeychainStore: Sendable {
    /// Saves `bytes` as `item`. Without `replacing`, an existing item is left alone and the result is `alreadyExists`.
    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult
    /// Reads `item`. `prompt` is only the text the system shows when the item needs Face ID; it decides nothing.
    func read(_ item: KeychainItem, prompt: String?) -> ReadResult
    /// Deletes `item`. Deleting a missing item is `deleted`.
    func delete(_ item: KeychainItem) -> DeleteResult
}
