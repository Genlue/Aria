// swift-tools-version: 5.10
import Foundation
import PackageDescription

private func resolveMacOSSDKVersion() -> String? {
    let env = ProcessInfo.processInfo.environment
    var candidates: [String] = []
    if let sdkRoot = env["SDKROOT"], !sdkRoot.isEmpty {
        candidates.append("\(sdkRoot)/SDKSettings.plist")
    }
    if let devDir = env["DEVELOPER_DIR"], !devDir.isEmpty {
        candidates.append("\(devDir)/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/SDKSettings.plist")
    }
    candidates.append("/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/SDKSettings.plist")
    candidates.append("/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk/SDKSettings.plist")
    for path in candidates {
        if let dict = NSDictionary(contentsOfFile: path),
           let version = dict["Version"] as? String,
           !version.isEmpty {
            return version
        }
    }
    return nil
}

// `ToolbarContent.visibilityPriority` is only declared in macOS 27+ SDK.
private let glassSwiftSettings: [SwiftSetting] = {
    guard let sdkVersion = resolveMacOSSDKVersion(),
          let majorPart = sdkVersion.split(separator: ".").first,
          let major = Int(majorPart), major >= 27 else {
        return []
    }
    return [.define("GLASS_SDK_HAS_VISIBILITY_PRIORITY")]
}()

private let sdkLinkerSettings: [LinkerSetting] = {
    guard let sdkVersion = resolveMacOSSDKVersion() else { return [] }
    return [.unsafeFlags(["-Xlinker", "-platform_version", "-Xlinker", "macos", "-Xlinker", "14.0", "-Xlinker", sdkVersion])]
}()

let package = Package(
    name: "AriaMac",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .library(name: "GlassDesign", targets: ["GlassDesign"]),
        .executable(name: "AriaMac", targets: ["AriaMac"])
    ],
    targets: [
        .target(
            name: "GlassCore",
            path: "Sources/GlassCore"
        ),
        .target(
            name: "GlassDesign",
            dependencies: ["GlassCore"],
            path: "Sources/GlassDesign",
            swiftSettings: glassSwiftSettings
        ),
        .executableTarget(
            name: "AriaMac",
            dependencies: ["GlassDesign", "GlassCore"],
            path: "Sources/AriaMac",
            linkerSettings: sdkLinkerSettings + [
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
            dependencies: ["AriaMac", "GlassDesign", "GlassCore"],
            path: "Tests/AriaMacTests",
            linkerSettings: sdkLinkerSettings
        )
    ]
)
