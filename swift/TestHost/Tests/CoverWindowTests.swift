import KafkadeProtection
import SwiftUI
import Testing
import UIKit

/// Spec 012, M9: the cover window sits above everything in its scene, sheets included, and shows only while the scene
/// isn't active.
@MainActor
@Test func theCoverWindowCoversAPresentedSheetWhileTheSceneIsntActive() async throws {
    let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    let appWindow = try #require(scene.windows.first { $0.isKeyWindow } ?? scene.windows.first)
    let root = try #require(appWindow.rootViewController)
    let sheet = UIViewController()
    // UIKit finishes a presentation after `present` returns, so wait for it before looking at the sheet's window.
    await withCheckedContinuation { done in root.present(sheet, animated: false) { done.resume() } }
    defer { sheet.dismiss(animated: false) }

    let cover = CoverWindow(scene: scene) { Text("made-up cover") }
    cover.update(for: .active)
    #expect(!cover.isShowing)
    cover.update(for: .inactive)
    #expect(cover.isShowing)
    // A sheet is presented inside the app's own window, so a window above every other window in the scene covers it.
    let others = scene.windows.filter { $0 !== cover.window }
    #expect(others.allSatisfy { cover.window.windowLevel > $0.windowLevel })
    #expect(sheet.view.window === appWindow)
    cover.update(for: .background)
    #expect(cover.isShowing)
    cover.update(for: .active)
    #expect(!cover.isShowing)
}

/// Each cover window belongs to its own scene's root view: two never share or hide each other.
@MainActor
@Test func twoCoverWindowsAreIndependent() throws {
    let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    let first = CoverWindow(scene: scene) { Text("first") }
    let second = CoverWindow(scene: scene) { Text("second") }
    first.update(for: .inactive)
    second.update(for: .active)
    #expect(first.isShowing && !second.isShowing)
    #expect(first.window !== second.window)
    first.update(for: .active)
}
