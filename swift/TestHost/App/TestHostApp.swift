import SwiftUI

/// Hosts KafkadeKit's tests in the iOS Simulator. It shows nothing and stores nothing.
@main
struct TestHostApp: App {
    var body: some Scene {
        WindowGroup { Text("KafkadeKit test host") }
    }
}
