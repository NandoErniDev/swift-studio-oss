import AppKit
import Foundation
import PreviewCore
import SwiftUI

/// PreviewHost: keeps real SwiftUI running in one long-lived process.
/// It reads source text and pointer events over a Unix socket, and sends back
/// RGBA frames. Clicks are posted into this app's own event queue, so SwiftUI
/// sees them exactly like a user click.

let app = NSApplication.shared
// Never take focus: the preview window stays offscreen and clicks arrive
// through the hit map, not through AppKit event routing.
app.setActivationPolicy(.prohibited)

let demoSource = """
struct ContentView: View {
    @State private var count = 0

    var body: some View {
        VStack(spacing: 16) {
            Text("Swift Studio").font(.largeTitle).bold()
            Text("Taps: \\(count)")
            Button("Tap me") { count += 1 }
        }
        .padding(24)
    }
}
"""

/// Offscreen window that can take key status, so SwiftUI handles events.
final class PreviewWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
}

/// One preview document plus its SwiftUI host, kept alive between frames.
@MainActor
final class PreviewSurface {
    private(set) var window: PreviewWindow?
    private(set) var hosting: NSHostingView<PreviewRoot>?
    private var size = CGSize.zero
    let store = PreviewStore()

    var view: NSHostingView<PreviewRoot>? { hosting }

    func frame(
        node: ViewNode,
        renderer: Renderer,
        pixelWidth: Int,
        pixelHeight: Int,
        scale: Double,
        dark: Bool,
        safeTop: CGFloat,
        safeBottom: CGFloat
    ) -> (Data, Int)? {
        let points = CGSize(width: CGFloat(pixelWidth) / scale, height: CGFloat(pixelHeight) / scale)
        let root = PreviewRoot(
            store: store,
            node: node,
            renderer: renderer,
            dark: dark,
            safeTop: safeTop,
            safeBottom: safeBottom
        )
        if hosting == nil || size != points {
            let view = NSHostingView(rootView: root)
            view.frame = NSRect(origin: .zero, size: points)
            let window = PreviewWindow(
                contentRect: NSRect(origin: .zero, size: points),
                styleMask: [.borderless],
                backing: .buffered,
                defer: false
            )
            window.contentView = view
            window.isReleasedWhenClosed = false
            window.setFrameOrigin(NSPoint(x: -30000, y: -30000))
            window.orderBack(nil)
            window.makeFirstResponder(view)
            self.window = window
            self.hosting = view
            self.size = points
        } else {
            hosting?.rootView = root
        }
        guard let hosting else { return nil }
        settle()
        return Snapshot.rgba(view: hosting, pixelWidth: pixelWidth, pixelHeight: pixelHeight)
    }

    func snapshot(pixelWidth: Int, pixelHeight: Int) -> (Data, Int)? {
        guard let hosting else { return nil }
        settle()
        return Snapshot.rgba(view: hosting, pixelWidth: pixelWidth, pixelHeight: pixelHeight)
    }

    /// Let SwiftUI finish its update before rasterizing.
    private func settle() {
        RunLoop.current.run(until: Date().addingTimeInterval(0.03))
        hosting?.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.01))
    }
}

/// Reads the socket on a background thread, renders on the main thread.
@MainActor
final class HostServer {
    private let fd: Int32
    private let surface = PreviewSurface()
    private var lastNode: ViewNode?

    init(fd: Int32) {
        self.fd = fd
    }

    func run() -> Never {
        let fd = self.fd
        DispatchQueue.global(qos: .userInitiated).async {
            while let payload = Wire.readMessage(fd) {
                DispatchQueue.main.sync { self.handle(payload) }
            }
            DispatchQueue.main.async { NSApp.terminate(nil) }
            exit(0)
        }
        NSApp.run()
        exit(0)
    }

    private func send(_ pixels: Data, width: Int, height: Int, scale: Double, id: UInt64) {
        var frame = Wire.encodeFrame(width: width, height: height, scale: scale, rgba: pixels)
        frame.replaceSubrange(13..<21, with: withUnsafeBytes(of: id) { Data($0) })
        Wire.writeMessage(fd, frame)
    }

    private func handle(_ payload: Data) {
        let started = Date()
        guard let request = try? JSONDecoder().decode(Wire.RenderRequest.self, from: payload) else {
            Wire.writeMessage(fd, Wire.encodeStatus(["ok": false, "message": "bad request"]))
            return
        }

        var parser = PreviewParser(source: request.source)
        parser.parseStates()
        let root = parser.parseBody()
        guard let root else {
            let message = parser.issues.first?.message ?? "Kein Body gefunden"
            Wire.writeMessage(fd, Wire.encodeStatus([
                "ok": false,
                "id": request.id,
                "message": message,
                "ms": Date().timeIntervalSince(started) * 1000,
            ]))
            return
        }

        let renderer = Renderer(dark: request.dark)
        lastNode = root
        surface.store.load(parser.states, reset: false)

        guard let (pixels, stride) = surface.frame(
            node: root,
            renderer: renderer,
            pixelWidth: request.width,
            pixelHeight: request.height,
            scale: request.scale,
            dark: request.dark,
            safeTop: CGFloat(request.safeTop),
            safeBottom: CGFloat(request.safeBottom)
        ) else {
            Wire.writeMessage(fd, Wire.encodeStatus(["ok": false, "id": request.id, "message": "render failed"]))
            return
        }
        send(pixels, width: request.width, height: request.height, scale: request.scale, id: request.id)
        Wire.writeMessage(fd, Wire.encodeStatus([
            "ok": true,
            "id": request.id,
            "nodes": renderer.count(root),
            "states": parser.states.count,
            "ms": Date().timeIntervalSince(started) * 1000,
            "stride": stride,
            "w": request.width,
            "h": request.height,
            "scale": request.scale,
        ]))
    }

}

@MainActor
func serve(path: String) -> Never {
    guard let fd = connectUnix(path: path) else {
        FileHandle.standardError.write(Data("PreviewHost: cannot connect to \(path)\n".utf8))
        exit(3)
    }
    Wire.writeMessage(fd, Wire.encodeStatus(["hello": true, "pid": getpid()]))
    FileHandle.standardError.write(Data("PreviewHost: connected pid=\(getpid())\n".utf8))
    HostServer(fd: fd).run()
}

@MainActor
func snapshotDemo(output: String) -> Never {
    var parser = PreviewParser(source: demoSource)
    parser.parseStates()
    guard let root = parser.parseBody() else {
        FileHandle.standardError.write(Data("parse failed\n".utf8))
        exit(4)
    }
    let store = PreviewStore()
    store.load(parser.states, reset: true)
    let renderer = Renderer(dark: false)
    let view = NSHostingView(rootView: PreviewRoot(
        store: store,
        node: root,
        renderer: renderer,
        dark: false,
        safeTop: 0,
        safeBottom: 0
    ))
    view.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
    RunLoop.current.run(until: Date().addingTimeInterval(0.05))
    view.layoutSubtreeIfNeeded()
    guard let (pixels, stride) = Snapshot.rgba(view: view, pixelWidth: 780, pixelHeight: 1688) else {
        FileHandle.standardError.write(Data("render failed\n".utf8))
        exit(5)
    }
    do {
        try Snapshot.png(from: pixels, width: 780, height: 1688, stride: stride, to: URL(fileURLWithPath: output))
        print("wrote \(output) stride=\(stride) nodes=\(renderer.count(root))")
    } catch {
        FileHandle.standardError.write(Data("png failed: \(error)\n".utf8))
        exit(6)
    }
    exit(0)
}

let arguments = CommandLine.arguments
if arguments.count >= 3, arguments[1] == "--snapshot" {
    MainActor.assumeIsolated { snapshotDemo(output: arguments[2]) }
} else if arguments.count >= 3, arguments[1] == "--socket" {
    // `serve` never returns.
    MainActor.assumeIsolated { serve(path: arguments[2]) }
} else {
    print("usage: PreviewHost --snapshot <out.png> | --socket <path>")
    exit(2)
}
