import Foundation

/// The host app's two Keychain access groups, from its Info.plist, where the build fills in the signing prefix
/// (`$(AppIdentifierPrefix)`), so the same tests run in the Simulator and on a device.
enum HostGroups {
    static let first = group("KafkadeTestGroupFirst")
    static let second = group("KafkadeTestGroupSecond")

    private static func group(_ key: String) -> String {
        guard let value = Bundle.main.object(forInfoDictionaryKey: key) as? String, !value.isEmpty else {
            fatalError("The host app's Info.plist lacks \(key)")
        }
        return value
    }
}
