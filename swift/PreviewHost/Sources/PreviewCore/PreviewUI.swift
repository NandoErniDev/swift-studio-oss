import Foundation
import SwiftUI

/// View state that belongs to the preview, not to the source file: the chosen
/// tab and the navigation stack. A click changes it like any other SwiftUI
/// state, so the change is immediate and animated.
public final class PreviewUI: ObservableObject {
    @Published public var tab = 0
    /// A text field has focus, so the preview shows the keyboard.
    @Published public var keyboard = false
    /// An open popup menu (a picker or a context menu), drawn by the root so
    /// that no card clips it.
    @Published public var popup: IOSPopup?
    @Published public var path: [ViewNode] = []
    /// Scope (loop variables, parameters) of each pushed view.
    @Published public var scopes: [[String: String]] = []
    /// Model objects of each pushed view (`DetailView(book: book)`).
    @Published public var objectScopes: [[String: Record]] = []

    public init() {}

    public func reset() {
        tab = 0
        keyboard = false
        popup = nil
        path.removeAll()
        scopes.removeAll()
        objectScopes.removeAll()
    }
}
