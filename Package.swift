// swift-tools-version: 5.10
import Foundation
import PackageDescription

let packageDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent().path
let tinyasrLibDir = "\(packageDir)/vendor/tinyasr/target/release"

let package = Package(
    name: "TinyDictate",
    defaultLocalization: "ru",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "TinyDictate", targets: ["TinyDictate"])
    ],
    targets: [
        .target(
            name: "CTinyASR",
            path: "Sources/CTinyASR",
            publicHeadersPath: "include"
        ),
        .executableTarget(
            name: "TinyDictate",
            dependencies: ["CTinyASR"],
            path: "Sources/TinyDictate",
            linkerSettings: [
                .unsafeFlags(["-L\(tinyasrLibDir)", "-ltinyasr"]),
                .linkedFramework("AppKit"),
                .linkedFramework("AVFoundation"),
                .linkedFramework("AudioToolbox"),
                .linkedFramework("CoreAudio"),
                .linkedFramework("Carbon"),
                .linkedFramework("ServiceManagement")
            ]
        )
    ]
)
