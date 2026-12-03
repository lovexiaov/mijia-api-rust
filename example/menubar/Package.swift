// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "MijiaMenuBar",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "MijiaMenuBar", targets: ["MijiaMenuBar"])
    ],
    targets: [
        .executableTarget(
            name: "MijiaMenuBar",
            path: "Sources/MijiaMenuBar"
        )
    ],
    swiftLanguageModes: [.v5]
)
