// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Sample",
    platforms: [.macOS(.v14)],
    targets: [
        .target(name: "Sample", path: "Sources/Sample")
    ]
)
