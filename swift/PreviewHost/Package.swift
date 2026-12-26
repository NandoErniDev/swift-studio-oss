// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "PreviewHost",
    platforms: [.macOS(.v14)],
    products: [
        .executable(name: "PreviewHost", targets: ["PreviewHost"]),
        .library(name: "PreviewKit", type: .dynamic, targets: ["PreviewKit"]),
    ],
    targets: [
        .target(
            name: "PreviewCore",
            path: "Sources/PreviewCore",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .executableTarget(
            name: "PreviewHost",
            dependencies: ["PreviewCore"],
            path: "Sources/PreviewHost",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .target(
            name: "PreviewKit",
            dependencies: ["PreviewCore"],
            path: "Sources/PreviewKit",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
