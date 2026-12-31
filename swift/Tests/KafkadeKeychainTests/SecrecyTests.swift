import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Security
import Testing

private let testGroup = "test.kafkade.group"

// SC-005: no result's text, debug text or reflection shows a key's bytes.

/// A made-up key whose bytes are printable, so a raw copy in text would show.
private let keyBytes = Data("made-up key, never a real one 01".utf8)

private func leaks(_ text: String) -> Bool {
    let hex = keyBytes.map { String(format: "%02x", $0) }.joined()
    let forms = [String(decoding: keyBytes, as: UTF8.self), hex, hex.uppercased(), keyBytes.base64EncodedString()]
    if forms.contains(where: text.contains) { return true }
    // Any 8 bytes in a row would be too many.
    return (0...(keyBytes.count - 8)).contains { start in
        text.contains(String(decoding: keyBytes[start..<start + 8], as: UTF8.self))
    }
}

private func everyTextForm(of value: Any) -> [String] {
    var dumped = ""
    dump(value, to: &dumped)
    return [String(describing: value), String(reflecting: value), dumped]
}

@Test func noResultShowsTheKey() {
    let keychain = KeychainDouble()
    let item = KeychainItem(service: "test.kafkade.secrecy", name: "key", accessGroup: testGroup, availability: .whileUnlocked)
    #expect(keychain.save(keyBytes, as: item, replacing: false) == .saved)
    let read = keychain.read(item, prompt: nil)
    #expect(read == .found(keyBytes))
    let values: [Any] = [read, item, SaveResult.saved, SaveResult.failed(errSecParam), DeleteResult.deleted,
                         ReadResult.missing, ReadResult.failed(errSecIO), keychain]
    for value in values {
        for text in everyTextForm(of: value) {
            #expect(!leaks(text), "\(type(of: value)) shows the key")
        }
    }
}

@Test func theCheckCatchesAPlantedLeak() {
    #expect(leaks("key: \(keyBytes.map { String(format: "%02X", $0) }.joined())"))
    #expect(leaks(String(decoding: keyBytes, as: UTF8.self)))
    #expect(!leaks("found(32 bytes)"))
}

/// Spec 011: a list's text shows how many names it holds, never the names, which hold library ids.
@Test func aListShowsACountNotTheNames() {
    let listed = ListResult.listed(["database.000102030405060708090a0b0c0d0e0f", "vault.made-up-name"])
    for text in everyTextForm(of: listed) {
        #expect(!text.contains("000102030405"), "\(text)")
        #expect(!text.contains("made-up-name"), "\(text)")
    }
    #expect(String(describing: listed) == "listed(2 names)")
}
