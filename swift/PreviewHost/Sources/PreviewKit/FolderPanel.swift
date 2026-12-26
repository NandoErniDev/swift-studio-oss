import AppKit

/// Opens the real macOS folder panel for the app.
///
/// `NSOpenPanel.runModal()` cannot be called from a GPUI callback: the nested
/// modal loop borrows the GPUI app a second time and the process aborts.
/// `beginSheetModal(for:)` does not block. It shows the panel as a sheet on the
/// app window, returns at once, and reports the choice later on the main
/// thread. The app receives it through a channel and changes its state outside
/// the callback.
///
/// The panel is kept in a global while it is open, because AppKit does not
/// keep it alive on its own before the completion handler runs.
private var activePanel: NSOpenPanel?

public typealias FolderPanelCallback = @convention(c) (
    UnsafeMutableRawPointer?, UnsafePointer<CChar>?
) -> Void

/// Shows the panel on `window` as a sheet, or as its own window when the app
/// has no window yet. Returns false when the panel could not start.
@MainActor
public func showFolderPanel(
    on window: NSWindow?,
    start: String?,
    callback: FolderPanelCallback?,
    context: UnsafeMutableRawPointer?
) -> Bool {
    let panel = NSOpenPanel()
    panel.canChooseFiles = false
    panel.canChooseDirectories = true
    panel.canCreateDirectories = true
    panel.allowsMultipleSelection = false
    panel.prompt = "Öffnen"
    panel.message = "Ordner mit Swift-Dateien wählen"
    if let start {
        panel.directoryURL = URL(fileURLWithPath: start)
    }
    activePanel = panel
    NSApp.activate(ignoringOtherApps: true)
    let finish: (NSApplication.ModalResponse) -> Void = { response in
        let path = response == .OK ? panel.url?.path : nil
        if let path {
            path.withCString { pointer in
                callback?(context, pointer)
            }
        } else {
            callback?(context, nil)
        }
        activePanel = nil
    }
    if let window, window.isVisible {
        panel.beginSheetModal(for: window, completionHandler: finish)
    } else {
        panel.begin(completionHandler: finish)
    }
    return true
}
