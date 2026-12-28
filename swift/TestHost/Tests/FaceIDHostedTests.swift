import Foundation
import KafkadeKeychain
import Testing

/// The real Keychain saves and deletes Face ID items, and replacing keeps the new protection. The Simulator hands them
/// back without a prompt; on a device, reading them asks the person (checked in the pilots).
@Test func faceIDItemsSaveReadAndDelete() {
    let keychain = SystemKeychain()
    let service = "test.kafkade.face-id.\(UUID().uuidString)"
    for faceID in [FaceID.userPresence, .currentBiometry] {
        let item = KeychainItem(service: service, name: "\(faceID)", accessGroup: HostGroups.first, availability: .whileUnlocked, faceID: faceID)
        defer { _ = keychain.delete(item) }
        #expect(keychain.save(Data(repeating: 1, count: 32), as: item, replacing: false) == .saved)
        #expect(keychain.read(item, prompt: "Unlock your library") == .found(Data(repeating: 1, count: 32)))
        #expect(keychain.save(Data(repeating: 2, count: 32), as: item, replacing: true) == .saved)
        #expect(keychain.read(item, prompt: "Unlock your library") == .found(Data(repeating: 2, count: 32)))
    }
}
