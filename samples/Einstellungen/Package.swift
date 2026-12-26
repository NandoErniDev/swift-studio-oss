// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Einstellungen",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(
            name: "Einstellungen",
            path: "Sources/Einstellungen"
        )
    ]
)
