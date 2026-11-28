// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "AriaMac",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "AriaMac", targets: ["AriaMac"])
    ],
    targets: [
        .executableTarget(
            name: "AriaMac",
            path: "Sources/AriaMac",
            linkerSettings: [
                .linkedLibrary("z"),
                .linkedFramework("AVFoundation"),
                .linkedFramework("MediaPlayer"),
                .linkedFramework("JavaScriptCore"),
                .linkedFramework("Network"),
                .linkedFramework("CoreAudio"),
                .linkedFramework("AppKit"),
            ]
        ),
        .testTarget(
            name: "AriaMacTests",
            dependencies: ["AriaMac"],
            path: "Tests/AriaMacTests"
        )
    ]
)
