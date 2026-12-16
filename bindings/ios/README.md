# iOS binding

Swift shell over the Rust core. The package ships:

```
swift/
├── Package.swift
├── Artifacts/MijiaCore.xcframework   # device + simulator, static library
└── Sources/Mijia/Mijia.swift
MijiaCore.xcframework -> swift/Artifacts/MijiaCore.xcframework
lib/libmijia-ios-arm64.a
lib/libmijia-ios-simulator.a
include/mijia.h                       # plus module.modulemap
```

The XCFramework carries `module.modulemap`, so `import MijiaCore` works in Swift
without a bridging header.

## Setup

### Swift Package Manager

Add `swift/` as a local package:

```swift
// Package.swift of your app
dependencies: [
    .package(name: "Mijia", path: "../mijia-core-0.2.5-ios/swift"),
],
targets: [
    .target(name: "App", dependencies: [.product(name: "Mijia", package: "Mijia")]),
]
```

In Xcode: **File → Add Package Dependencies → Add Local…**, select `swift/`.

### Manual

Drag `MijiaCore.xcframework` and `Sources/Mijia/Mijia.swift` into the app target.
Set **Embed & Sign** only if you later switch to a dynamic library; the shipped
build is static, so *Do Not Embed* is correct.

## Usage

```swift
import Mijia
import Foundation

let authURL = URL(fileURLWithPath: NSSearchPathForDirectoriesInDomains(
    .applicationSupportDirectory, .userDomainMask, true
)[0]).appendingPathComponent("auth.json")

let mijia = try MijiaClient(authPath: authURL.path)
let devices = try mijia.listDevices()

for device in devices {
    print(device["name"] ?? "", device["model"] ?? "")
}

let temperature = try mijia.getProp(device: "温湿度计", prop: "temperature")
_ = try mijia.setProp(device: "客厅灯", prop: "on", value: true)
let consumables = try mijia.listConsumables()
```

`call(_:params:)` is the generic entry point; `params` can be a dictionary, an
array, or a raw JSON string. Results come back as `JSONSerialization` objects.
If you already have `Codable` response types, use `callData(_:params:)` to get
the raw JSON and decode it directly.

`auth.json` is a credential: keep it out of the app bundle when possible, or
fetch it from your backend and store it under Application Support with
`DataProtection`.

## Notes

- `MijiaClient` is thread-safe for `call`; don't call `close()` concurrently.
- Errors are `MijiaError` with the Rust core's message.
- The static library is built for `arm64` (device) and
  `arm64 + x86_64` (simulator).
