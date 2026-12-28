import SwiftUI

/// Whether the app's content must be covered: whenever its scene isn't active. iOS takes the app-switcher picture after
/// the scene stops being active, so covering on `.inactive` is in time (spec 007, research R6).
public func shouldCover(_ phase: ScenePhase) -> Bool {
    phase != .active
}

extension View {
    /// Shows `cover` over this view whenever its scene isn't active, so the app switcher shows the cover instead of the
    /// person's content. What the cover looks like is the app's choice. While it shows, the content is hidden, also
    /// from accessibility, and an opaque background fills the screen behind the cover, so a small or transparent cover
    /// can't let the content show through.
    ///
    /// A sheet or full-screen cover the app presents sits above this view: apply the modifier to its content too.
    public func coverWhenInactive<Cover: View>(@ViewBuilder _ cover: @escaping () -> Cover) -> some View {
        modifier(CoverWhenInactive(cover: cover))
    }
}

private struct CoverWhenInactive<Cover: View>: ViewModifier {
    @Environment(\.scenePhase) private var phase
    let cover: () -> Cover

    func body(content: Content) -> some View {
        let covered = shouldCover(phase)
        content
            .opacity(covered ? 0 : 1)
            .accessibilityHidden(covered)
            .overlay {
                if covered {
                    ZStack {
                        Rectangle().fill(.background)
                        cover()
                    }
                    .ignoresSafeArea()
                }
            }
    }
}
