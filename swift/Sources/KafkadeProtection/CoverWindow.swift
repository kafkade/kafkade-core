import SwiftUI

#if os(iOS)
import UIKit

/// One window above everything in a scene, sheets and alerts included, that shows the app's cover while the scene
/// isn't active (spec 012, M9). `coverScenesWhenInactive` keeps one for each scene's root view; a test can drive one
/// directly. It never becomes the key window, and while it shows, VoiceOver reads only the cover.
@MainActor
public final class CoverWindow {
    /// The window itself, for tests that compare it with the scene's other windows.
    public let window: UIWindow

    public init<Cover: View>(scene: UIWindowScene, @ViewBuilder cover: () -> Cover) {
        window = UIWindow(windowScene: scene)
        window.windowLevel = .alert + 1
        let host = UIHostingController(rootView: ZStack {
            Rectangle().fill(.background)
            cover()
        }
        .ignoresSafeArea())
        host.view.accessibilityViewIsModal = true
        window.rootViewController = host
        window.isHidden = true
    }

    /// Shows the cover whenever `shouldCover(phase)` says so, and hides it otherwise.
    public func update(for phase: ScenePhase) {
        window.isHidden = !shouldCover(phase)
    }

    /// Whether the cover shows.
    public var isShowing: Bool { !window.isHidden }
}

/// Finds the scene a view is in, once it is in a window.
private struct SceneFinder: UIViewRepresentable {
    let found: (UIWindowScene) -> Void

    func makeUIView(context: Context) -> FinderView {
        let view = FinderView()
        view.found = found
        return view
    }

    func updateUIView(_ view: FinderView, context: Context) {
        view.found = found
    }

    final class FinderView: UIView {
        var found: ((UIWindowScene) -> Void)?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            if let scene = window?.windowScene { found?(scene) }
        }
    }
}

/// The scene's cover window and the scene's current phase. Creating the window applies this phase, never one saved
/// when an older closure was made, so a window created late can't stay shown over an active scene.
@MainActor
private final class CoverHolder {
    var cover: CoverWindow?
    var phase: ScenePhase = .active
}

private struct SceneCover<Cover: View>: ViewModifier {
    @Environment(\.scenePhase) private var phase
    @State private var holder = CoverHolder()
    let cover: () -> Cover

    func body(content: Content) -> some View {
        let holder = holder
        let cover = cover
        return content
            .background(SceneFinder { scene in
                if holder.cover == nil {
                    holder.cover = CoverWindow(scene: scene, cover: cover)
                }
                holder.cover?.update(for: holder.phase)
            })
            .onChange(of: phase, initial: true) { _, phase in
                holder.phase = phase
                holder.cover?.update(for: phase)
            }
    }
}
#endif

extension View {
    /// Covers the whole scene, sheets and full-screen covers included, whenever it isn't active, so the app switcher
    /// shows `cover` instead of the person's content. Apply it once, to the scene's root view (spec 012, M9).
    ///
    /// On iOS it keeps one window above everything in the scene. On the Mac it is `coverWhenInactive`: a sheet there
    /// is part of its window's presentation, so apply `coverWhenInactive` to each sheet's content too.
    public func coverScenesWhenInactive<Cover: View>(@ViewBuilder _ cover: @escaping () -> Cover) -> some View {
        #if os(iOS)
        modifier(SceneCover(cover: cover))
        #else
        coverWhenInactive(cover)
        #endif
    }
}
