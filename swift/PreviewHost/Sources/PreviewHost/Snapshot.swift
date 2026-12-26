import AppKit
import SwiftUI

/// Rasters a SwiftUI view into RGBA8 pixels without a window on screen.
@MainActor
enum Snapshot {
    static func rgba(view: NSView, pixelWidth: Int, pixelHeight: Int) -> (Data, Int)? {
        guard pixelWidth > 0, pixelHeight > 0 else { return nil }
        let pointSize = view.bounds.size
        guard pointSize.width > 0, pointSize.height > 0 else { return nil }

        guard let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: pixelWidth,
            pixelsHigh: pixelHeight,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: pixelWidth * 4,
            bitsPerPixel: 32
        ) else { return nil }
        // Draw at 1:1 into the bitmap, so text is crisp at 2x.
        rep.size = pointSize

        view.cacheDisplay(in: view.bounds, to: rep)

        guard let data = rep.bitmapData else { return nil }
        let count = pixelWidth * 4 * pixelHeight
        return (Data(bytes: data, count: count), pixelWidth * 4)
    }

    static func png(from rgba: Data, width: Int, height: Int, stride: Int, to url: URL) throws {
        guard let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: width,
            pixelsHigh: height,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: stride,
            bitsPerPixel: 32
        ), let dest = rep.bitmapData else { return }
        _ = rgba.withUnsafeBytes { raw in
            memcpy(dest, raw.baseAddress!, min(raw.count, stride * height))
        }
        guard let png = rep.representation(using: .png, properties: [:]) else { return }
        try png.write(to: url)
    }
}
