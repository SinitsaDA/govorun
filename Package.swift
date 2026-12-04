// swift-tools-version: 5.10
import Foundation
import PackageDescription

let packageDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent().path
let tinyasrLibDir = "\(packageDir)/vendor/tinyasr/target/release"

let package = Package(
    name: "Govorun",
    defaultLocalization: "ru",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "Govorun", targets: ["Govorun"])
    ],
    targets: [
        .target(
            name: "CTinyASR",
            path: "Sources/CTinyASR",
            publicHeadersPath: "include"
        ),
        .executableTarget(
            name: "Govorun",
            dependencies: ["CTinyASR"],
            path: "Sources/Govorun",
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
