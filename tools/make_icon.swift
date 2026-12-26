// Draws the Swift Studio app icon: a dark rounded square with white curly
// braces and an orange caret between them. Shapes only, so it builds without
// any font and stays readable at 16 px.
//
//   swift tools/make_icon.swift /tmp/AppIcon.png

import AppKit
import CoreGraphics
import Foundation

let side = 1024
let space = CGColorSpaceCreateDeviceRGB()
guard let context = CGContext(
    data: nil,
    width: side,
    height: side,
    bitsPerComponent: 8,
    bytesPerRow: 0,
    space: space,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
) else {
    FileHandle.standardError.write(Data("icon: no bitmap context\n".utf8))
    exit(1)
}

func color(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    let r = CGFloat((hex >> 16) & 0xFF) / 255
    let g = CGFloat((hex >> 8) & 0xFF) / 255
    let b = CGFloat(hex & 0xFF) / 255
    return CGColor(colorSpace: space, components: [r, g, b, alpha])!
}

let width = CGFloat(side)
let inset = width * 0.06
let plate = CGRect(x: inset, y: inset, width: width - inset * 2, height: width - inset * 2)
let corner = plate.width * 0.22

// macOS icons sit in a square canvas; keep a small transparent margin.
context.setAllowsAntialiasing(true)

// Plate with a soft vertical gradient.
context.saveGState()
let platePath = CGPath(roundedRect: plate, cornerWidth: corner, cornerHeight: corner, transform: nil)
context.addPath(platePath)
context.clip()
let gradient = CGGradient(
    colorsSpace: space,
    colors: [color(0x2B3242), color(0x14171E)] as CFArray,
    locations: [0, 1]
)!
context.drawLinearGradient(
    gradient,
    start: CGPoint(x: 0, y: plate.maxY),
    end: CGPoint(x: 0, y: plate.minY),
    options: []
)
context.restoreGState()

// Thin inner highlight so the plate reads as a surface, not a hole.
context.saveGState()
context.addPath(platePath)
context.setStrokeColor(color(0xFFFFFF, 0.10))
context.setLineWidth(width * 0.012)
context.strokePath()
context.restoreGState()

// A curly brace as a polyline with round joins: top hook, stem, middle
// notch, stem, bottom hook. Mirrored for the right-hand brace.
func brace(mirrored: Bool) -> CGPath {
    let path = CGMutablePath()
    let unit = plate.width
    let mid = plate.minY + unit * 0.5
    let top = plate.minY + unit * 0.29
    let bottom = plate.minY + unit * 0.71
    let tip = plate.minX + unit * 0.43
    let stem = plate.minX + unit * 0.33
    let notch = plate.minX + unit * 0.22
    let shoulder = unit * 0.055

    path.move(to: CGPoint(x: tip, y: top))
    path.addLine(to: CGPoint(x: stem, y: top + shoulder))
    path.addLine(to: CGPoint(x: stem, y: mid - unit * 0.10))
    path.addLine(to: CGPoint(x: notch, y: mid))
    path.addLine(to: CGPoint(x: stem, y: mid + unit * 0.10))
    path.addLine(to: CGPoint(x: stem, y: bottom - shoulder))
    path.addLine(to: CGPoint(x: tip, y: bottom))

    if !mirrored {
        return path
    }
    var flip = CGAffineTransform(translationX: width, y: 0).scaledBy(x: -1, y: 1)
    return path.copy(using: &flip) ?? path
}

context.setLineCap(.round)
context.setLineJoin(.round)
context.setStrokeColor(color(0xF4F6FA))
context.setLineWidth(plate.width * 0.048)
context.addPath(brace(mirrored: false))
context.strokePath()
context.addPath(brace(mirrored: true))
context.strokePath()

// Orange caret between the braces: the editor cursor.
let caretWidth = plate.width * 0.055
let caret = CGRect(
    x: width / 2 - caretWidth / 2,
    y: plate.minY + plate.width * 0.365,
    width: caretWidth,
    height: plate.width * 0.27
)
context.setFillColor(color(0xF05138))
context.addPath(CGPath(roundedRect: caret, cornerWidth: caretWidth / 2, cornerHeight: caretWidth / 2, transform: nil))
context.fillPath()

guard let image = context.makeImage() else {
    FileHandle.standardError.write(Data("icon: no image\n".utf8))
    exit(1)
}
let output = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "/tmp/SwiftStudioIcon.png"
let url = URL(fileURLWithPath: output)
guard let destination = CGImageDestinationCreateWithURL(
    url as CFURL,
    "public.png" as CFString,
    1,
    nil
) else {
    FileHandle.standardError.write(Data("icon: cannot write \(output)\n".utf8))
    exit(1)
}
CGImageDestinationAddImage(destination, image, nil)
guard CGImageDestinationFinalize(destination) else {
    FileHandle.standardError.write(Data("icon: write failed\n".utf8))
    exit(1)
}
print(output)
