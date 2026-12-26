// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Bibliothek",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(
            name: "Bibliothek",
            path: "Sources/Bibliothek"
        )
    ]
)
