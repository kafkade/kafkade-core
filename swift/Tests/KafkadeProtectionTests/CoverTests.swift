import KafkadeProtection
import SwiftUI
import Testing

// User Story 4: the cover shows whenever the scene isn't active, in time for the app-switcher picture.

@Test func theCoverShowsWheneverTheSceneIsntActive() {
    #expect(shouldCover(.inactive))
    #expect(shouldCover(.background))
    #expect(!shouldCover(.active))
}
