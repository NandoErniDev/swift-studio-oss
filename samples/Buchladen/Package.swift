// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Buchladen",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(name: "Buchladen", path: "Sources/Buchladen")
    ]
)
