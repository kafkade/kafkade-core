import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Testing

@Test func theTestDoubleBehavesLikeAKeychain() {
    #expect(KeychainConformance.problems(in: KeychainDouble(), accessGroup: "test.kafkade.groupA",
                                            otherAccessGroup: "test.kafkade.groupB") == [])
}
