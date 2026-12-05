// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "MijiaMenuBar",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "MijiaMenuBar", targets: ["MijiaMenuBar"])
    ],
    targets: [
        // The Rust core's C ABI. The header is a symlink to `include/mijia.h`;
        // the static library is produced by `cargo build --release` at the
        // repository root (see make-app.sh).
        .systemLibrary(
            name: "MijiaCore",
            path: "Sources/MijiaCore"
        ),
        .executableTarget(
            name: "MijiaMenuBar",
            dependencies: ["MijiaCore"],
            path: "Sources/MijiaMenuBar",
            linkerSettings: [
                .unsafeFlags([
                    // Link the static archive explicitly: the Rust build also
                    // emits a cdylib, and `-lmijia` would pick that instead.
                    "../../target/release/libmijia.a",
                    "-framework", "CoreFoundation",
                ])
            ]
        ),
    ],
    swiftLanguageModes: [.v5]
)
