import Foundation
import KafkadeKeychain
import Security

/// The behaviour every `KeychainStore` must have, as one set of checks (spec 007, FR-017). It runs against
/// `KeychainDouble` and against `SystemKeychain`, so the two can't drift apart. It uses only items without Face ID
/// prompts, plus saving and deleting Face ID items, so it never waits for a person.
public enum KeychainConformance {
    /// Runs every check against `store`, using items under a fresh service name in `accessGroup`, which it deletes
    /// afterwards. With `otherAccessGroup`, also checks that the two groups are kept apart. Returns a description of
    /// each problem found; an empty list means the store behaves as it must.
    public static func problems(in store: KeychainStore, accessGroup: String, otherAccessGroup: String? = nil,
                                passcodeSet: Bool = true) -> [String] {
        var problems: [String] = []
        func check(_ condition: Bool, _ message: String) { if !condition { problems.append(message) } }

        let service = "test.kafkade.conformance.\(UUID().uuidString)"
        let libraryA = LibraryID(bytes: Data((0..<16).map { UInt8($0) }))!
        let libraryB = LibraryID(bytes: Data((0..<16).map { UInt8(0xf0 + $0 % 16) }))!
        let first = Data(repeating: 0x11, count: 32)
        let second = Data(repeating: 0x22, count: 32)
        var made: [KeychainItem] = []
        defer { for item in made { _ = store.delete(item) } }

        let named: [(String, KeychainItem)] = [
            ("database key", .databaseKey(library: libraryA, service: service, accessGroup: accessGroup, availability: .whileUnlocked)),
            ("vault key", .vaultKey(library: libraryA, service: service, accessGroup: accessGroup, availability: .afterFirstUnlock)),
            ("remembered header", .headerSeen(library: libraryA, service: service, accessGroup: accessGroup, availability: .afterFirstUnlock)),
        ]
        for (label, item) in named {
            made.append(item)
            check(store.read(item, prompt: nil) == .missing, "\(label): a new item must read as missing")
            check(store.save(first, as: item, replacing: false) == .saved, "\(label): saving must succeed")
            check(store.read(item, prompt: nil) == .found(first), "\(label): reading must return the saved bytes")
            check(store.save(second, as: item, replacing: false) == .alreadyExists,
                  "\(label): saving again without replacing must be alreadyExists")
            check(store.read(item, prompt: nil) == .found(first), "\(label): a refused save must change nothing")
            check(store.save(second, as: item, replacing: true) == .saved, "\(label): replacing must succeed")
            check(store.read(item, prompt: nil) == .found(second), "\(label): replacing must change the bytes")
            check(store.delete(item) == .deleted, "\(label): deleting must succeed")
            check(store.read(item, prompt: nil) == .missing, "\(label): a deleted item must read as missing")
            check(store.delete(item) == .deleted, "\(label): deleting a missing item must be deleted")
        }

        let a = KeychainItem.databaseKey(library: libraryA, service: service, accessGroup: accessGroup, availability: .whileUnlocked)
        let b = KeychainItem.databaseKey(library: libraryB, service: service, accessGroup: accessGroup, availability: .whileUnlocked)
        let other = KeychainItem.databaseKey(library: libraryA, service: service + ".other", accessGroup: accessGroup, availability: .whileUnlocked)
        made += [a, b, other]
        _ = store.save(first, as: a, replacing: false)
        check(store.read(b, prompt: nil) == .missing, "another library must not see this library's item")
        check(store.read(other, prompt: nil) == .missing, "another service must not see this service's item")
        _ = store.save(second, as: b, replacing: false)
        check(store.read(a, prompt: nil) == .found(first), "saving another library's item must not change this one")
        let noGroup = KeychainItem(service: service, name: "no-group", accessGroup: "", availability: .whileUnlocked)
        check(store.save(first, as: noGroup, replacing: false) == .failed(errSecParam), "an empty group must be refused")
        if let otherAccessGroup {
            let elsewhere = KeychainItem(service: a.service, name: a.name, accessGroup: otherAccessGroup,
                                         availability: .whileUnlocked)
            made.append(elsewhere)
            check(store.read(elsewhere, prompt: nil) == .missing, "another group must not see this group's item")
            check(store.save(second, as: elsewhere, replacing: false) == .saved, "the same name in another group")
            check(store.read(a, prompt: nil) == .found(first), "another group's item must not change this one")
            check(store.delete(elsewhere) == .deleted, "deleting in another group must succeed")
            check(store.read(a, prompt: nil) == .found(first), "deleting in another group must not touch this one")
        }

        // Spec 011: whether an item exists, and listing, without any prompt.
        let listed = service + ".list"
        let x = KeychainItem(service: listed, name: "x", accessGroup: accessGroup, availability: .whileUnlocked)
        let y = KeychainItem(service: listed, name: "y", accessGroup: accessGroup, availability: .afterFirstUnlock)
        made += [x, y]
        check(store.list(service: listed, accessGroup: accessGroup) == .listed([]), "an unknown service must list as empty")
        check(store.exists(x) == .missing, "a new item must not exist")
        _ = store.save(first, as: y, replacing: false)
        _ = store.save(first, as: x, replacing: false)
        check(store.exists(x) == .exists, "a saved item must exist")
        check(store.list(service: listed, accessGroup: accessGroup) == .listed(["x", "y"]),
              "the list must be every saved name, sorted")
        if let otherAccessGroup {
            check(store.list(service: listed, accessGroup: otherAccessGroup) == .listed([]),
                  "another group must not list this group's items")
            let elsewhere = KeychainItem(service: listed, name: "x", accessGroup: otherAccessGroup,
                                         availability: .whileUnlocked)
            check(store.exists(elsewhere) == .missing, "another group must not see this group's item exist")
        }
        check(store.delete(x) == .deleted, "deleting a listed item must succeed")
        check(store.exists(x) == .missing, "a deleted item must not exist")
        check(store.list(service: listed, accessGroup: accessGroup) == .listed(["y"]), "a deleted item must not be listed")
        check(store.list(service: "", accessGroup: accessGroup) == .failed(errSecParam), "an empty service must be refused")
        check(store.exists(noGroup) == .failed(errSecParam), "an empty group must be refused")

        let sizes = KeychainItem(service: service, name: "sizes", accessGroup: accessGroup, availability: .whileUnlocked)
        made.append(sizes)
        check(store.save(Data(), as: sizes, replacing: false) == .failed(errSecParam), "0 bytes must be refused")
        check(store.save(Data(count: KeychainItem.maximumBytes + 1), as: sizes, replacing: false) == .failed(errSecParam),
              "more than the maximum must be refused")
        check(store.save(Data(count: KeychainItem.maximumBytes), as: sizes, replacing: false) == .saved,
              "the maximum must be accepted")
        let unnamed = KeychainItem(service: "", name: "x", accessGroup: accessGroup, availability: .whileUnlocked)
        check(store.save(first, as: unnamed, replacing: false) == .failed(errSecParam), "an empty service must be refused")

        for faceID in [FaceID.userPresence, .currentBiometry] {
            let item = KeychainItem(service: service, name: "face-id-\(faceID)", accessGroup: accessGroup,
                                    availability: .whileUnlocked,
                                    faceID: faceID)
            made.append(item)
            let saved = store.save(first, as: item, replacing: false)
            check(saved == (passcodeSet ? .saved : .passcodeNotSet), "Face ID \(faceID): saving gave \(saved)")
            if passcodeSet {
                check(store.exists(item) == .exists, "Face ID \(faceID): the item must exist, with no prompt")
            }
            check(store.delete(item) == .deleted, "Face ID \(faceID): deleting must succeed")
        }
        return problems
    }
}
