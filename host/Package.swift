// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "PreviewHost",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "PreviewHost", targets: ["PreviewHost"])],
    targets: [
        .executableTarget(
            name: "PreviewHost",
            path: "Sources/PreviewHost",
            swiftSettings: [.swiftLanguageMode(.v5)]
        )
    ]
)
