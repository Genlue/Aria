import CoreGraphics
import Foundation
import SwiftUI

// MARK: - Core Value Types (1:1 parity with GlassDesign v0.15.4 crates/glass-core)

public struct FfiRgb: Equatable, Hashable, Sendable {
    public let r: UInt8
    public let g: UInt8
    public let b: UInt8

    public init(r: UInt8, g: UInt8, b: UInt8) {
        self.r = r
        self.g = g
        self.b = b
    }

    public var swiftUIColor: Color {
        Color(.sRGB, red: Double(r) / 255.0, green: Double(g) / 255.0, blue: Double(b) / 255.0, opacity: 1.0)
    }
}

public struct FfiRgba: Equatable, Hashable, Sendable {
    public let r: UInt8
    public let g: UInt8
    public let b: UInt8
    public let a: Double
    public let argbU32: UInt32

    public init(r: UInt8, g: UInt8, b: UInt8, a: Double, argbU32: UInt32? = nil) {
        self.r = r
        self.g = g
        self.b = b
        let clamped = min(max(a, 0.0), 1.0)
        self.a = clamped
        if let argbU32 {
            self.argbU32 = argbU32
        } else {
            let aByte = UInt32((clamped * 255.0).rounded()) & 0xFF
            self.argbU32 = (aByte << 24) | (UInt32(r) << 16) | (UInt32(g) << 8) | UInt32(b)
        }
    }

    public var swiftUIColor: Color {
        Color(.sRGB, red: Double(r) / 255.0, green: Double(g) / 255.0, blue: Double(b) / 255.0, opacity: a)
    }

    public func withAlpha(_ alpha: Double) -> FfiRgba {
        FfiRgba(r: r, g: g, b: b, a: alpha)
    }
}

public enum FfiThemeMode: Equatable, Hashable, Sendable, CaseIterable {
    case light
    case dark
    case system
}

public enum FfiGlassEffects: Equatable, Hashable, Sendable, CaseIterable {
    case auto
    case blur
    case solid

    public var key: String {
        switch self {
        case .auto: return "auto"
        case .blur: return "blur"
        case .solid: return "solid"
        }
    }

    public init?(key: String) {
        switch key.lowercased() {
        case "auto": self = .auto
        case "blur": self = .blur
        case "solid": self = .solid
        default: return nil
        }
    }
}

public enum FfiSurfaceKind: Equatable, Hashable, Sendable, CaseIterable {
    case chrome
    case panel
    case capsule
    case dock
    case menu
    case toast
    case sheet
    case thumb
}

public enum FfiLocale: Equatable, Hashable, Sendable, CaseIterable {
    case zhCn
    case en
}

public enum FfiPlayMode: Equatable, Hashable, Sendable, CaseIterable {
    case sequential
    case loopList
    case loopOne
    case shuffle
}

public struct FfiSwatchPreset: Equatable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let nameZh: String
    public let hex: String

    public init(id: String, name: String, nameZh: String, hex: String) {
        self.id = id
        self.name = name
        self.nameZh = nameZh
        self.hex = hex
    }
}

public struct FfiAccentPalette: Equatable, Hashable, Sendable {
    public let base: FfiRgb
    public let accent: FfiRgba
    public let accentHover: FfiRgba
    public let accentSoft: FfiRgba
    public let accentRing: FfiRgba
    public let textOnAccent: FfiRgb
}

public struct FfiColorTokens: Equatable, Hashable, Sendable {
    public let glassRgb: FfiRgb
    public let scrim: FfiRgba
    public let surfaceWindow: FfiRgba
    public let surfaceContent: FfiRgba
    public let surfaceElevated: FfiRgba
    public let surfaceSunken: FfiRgba
    public let surfaceCard: FfiRgba
    public let surfaceCardHover: FfiRgba
    public let surfaceWell: FfiRgba
    public let surfaceControl: FfiRgba
    public let surfaceControlHover: FfiRgba
    public let surfaceControlActive: FfiRgba
    public let surfaceControlSolid: FfiRgba
    public let surfaceSelection: FfiRgba
    public let surfaceSelectionStrong: FfiRgba
    public let surfaceHover: FfiRgba
    public let surfaceNavSelected: FfiRgba
    public let surfaceNavCard: FfiRgba
    public let surfaceNavCardHover: FfiRgba
    public let navRing: FfiRgba
    public let textPrimary: FfiRgba
    public let textSecondary: FfiRgba
    public let textTertiary: FfiRgba
    public let textQuaternary: FfiRgba
    public let textOnAccent: FfiRgba
    public let textGlass1: FfiRgba
    public let textGlass2: FfiRgba
    public let textGlass3: FfiRgba
    public let textGlass4: FfiRgba
    public let line: FfiRgba
    public let lineSoft: FfiRgba
    public let lineStrong: FfiRgba
    public let lineHighlight: FfiRgba
    public let accent: FfiRgba
    public let accentHover: FfiRgba
    public let accentSoft: FfiRgba
    public let accentRing: FfiRgba
    public let danger: FfiRgba
    public let dangerSoft: FfiRgba
    public let warning: FfiRgba
    public let success: FfiRgba
}

public struct FfiRadiusScale: Equatable, Hashable, Sendable {
    public let xs: Double
    public let sm: Double
    public let md: Double
    public let lg: Double
    public let xl: Double
    public let window: Double
    public let pill: Double
    public let cornerK: Double
}

public struct FfiTypographyTokens: Equatable, Hashable, Sendable {
    public let fs11: Double
    public let fs12: Double
    public let fs13: Double
    public let fs15: Double
    public let fs17: Double
    public let fs22: Double
    public let fs28: Double
    public let fs34: Double
    public let lhTight: Double
    public let lhSnug: Double
    public let lhBase: Double
    public let trackingDisplay: Double
    public let trackingTitle: Double
    public let trackingBody: Double
    public let trackingCaption: Double
    public let trackingSection: Double
}

public struct FfiGlassOptics: Equatable, Hashable, Sendable {
    public var band: Double
    public var amount: Double
    public var depth: Double
    public var dispersion: Double
    public var vibrancy: Double
    public var coating: Double
    public var strokeHalf: Double
    public var strokeFeather: Double
    public var strokeAlpha: Double
    public var bloom: Double
    public var falloff: Double
    public var light: Double
    public var blurK: Double
    public var sheen: Double
    public var sheenDepth: Double
    public var cornerGap: Double
    public var darkWidth: Double
    public var darkAlpha: Double
    public var hlBottom: Double
    public var cornerK: Double
}

public struct FfiGlassTierSpec: Equatable, Hashable, Sendable {
    public let level: UInt8
    public let lightAlpha: Double
    public let darkAlpha: Double
    public let blurPx: Double
    public let saturation: Double
}

public struct FfiStrings: Equatable, Hashable, Sendable {
    public let emptyDefault: String
    public let loading: String
    public let close: String
    public let pin: String
    public let unpin: String
    public let cancel: String
    public let confirm: String
    public let clear: String
    public let retry: String
    public let searchPlaceholder: String
    public let noResults: String
    public let themeLight: String
    public let themeDark: String
    public let themeSystem: String
    public let themeCycleFmt: String
    public let removeFmt: String
    public let selectPlaceholder: String
    public let suggestionsLabel: String
    public let enterToUse: String
    public let dropHint: String
    public let dropSubHint: String
    public let browse: String
    public let selectedFilesLabel: String
    public let filesSelectedFmt: String
    public let fileUnsupportedFmt: String
    public let fileTooLargeFmt: String
    public let fileLimitFmt: String
    public let listSep: String
    public let requiredFmt: String
    public let expandCardLabel: String
}

public struct FfiDocumentTab: Equatable, Hashable, Sendable, Identifiable {
    public let id: String
    public let label: String
    public let dirty: Bool
    public let pinned: Bool
    public let closable: Bool

    public init(id: String, label: String, dirty: Bool = false, pinned: Bool = false, closable: Bool = true) {
        self.id = id
        self.label = label
        self.dirty = dirty
        self.pinned = pinned
        self.closable = closable
    }
}

public struct FfiToolbarField: Equatable, Hashable, Sendable, Identifiable {
    public let id: String
    public let label: String
    public let visible: Bool
    public let locked: Bool

    public init(id: String, label: String, visible: Bool = true, locked: Bool = false) {
        self.id = id
        self.label = label
        self.visible = visible
        self.locked = locked
    }
}

public struct FfiWaveBarMetrics: Equatable, Hashable, Sendable {
    public let height: Double
    public let width: Double
    public init(height: Double, width: Double) {
        self.height = height
        self.width = width
    }
}

public enum FfiLyricLineState: Equatable, Hashable, Sendable {
    case past
    case active
    case future
}

// MARK: - Free Helpers

public func nextThemeMode(mode: FfiThemeMode) -> FfiThemeMode {
    switch mode {
    case .light: return .dark
    case .dark: return .system
    case .system: return .light
    }
}

// MARK: - Core Bridge

public enum GlassCoreBridge {
    public static var version: String { "0.15.4" }
    public static var defaultOverscanRows: Int { 6 }

    private static let lightTokens = FfiColorTokens(
        glassRgb: FfiRgb(r: 242, g: 245, b: 252),
        scrim: FfiRgba(r: 0, g: 0, b: 0, a: 0.34),
        surfaceWindow: FfiRgba(r: 255, g: 255, b: 255, a: 1.0),
        surfaceContent: FfiRgba(r: 255, g: 255, b: 255, a: 1.0),
        surfaceElevated: FfiRgba(r: 255, g: 255, b: 255, a: 1.0),
        surfaceSunken: FfiRgba(r: 237, g: 237, b: 241, a: 1.0),
        surfaceCard: FfiRgba(r: 245, g: 245, b: 247, a: 1.0),
        surfaceCardHover: FfiRgba(r: 238, g: 238, b: 242, a: 1.0),
        surfaceWell: FfiRgba(r: 120, g: 120, b: 128, a: 0.09),
        surfaceControl: FfiRgba(r: 120, g: 120, b: 128, a: 0.12),
        surfaceControlHover: FfiRgba(r: 120, g: 120, b: 128, a: 0.18),
        surfaceControlActive: FfiRgba(r: 120, g: 120, b: 128, a: 0.24),
        surfaceControlSolid: FfiRgba(r: 255, g: 255, b: 255, a: 1.0),
        surfaceSelection: FfiRgba(r: 0, g: 0, b: 0, a: 0.06),
        surfaceSelectionStrong: FfiRgba(r: 0, g: 0, b: 0, a: 0.09),
        surfaceHover: FfiRgba(r: 0, g: 0, b: 0, a: 0.04),
        surfaceNavSelected: FfiRgba(r: 0, g: 0, b: 0, a: 0.09),
        surfaceNavCard: FfiRgba(r: 0, g: 0, b: 0, a: 0.045),
        surfaceNavCardHover: FfiRgba(r: 0, g: 0, b: 0, a: 0.065),
        navRing: FfiRgba(r: 255, g: 255, b: 255, a: 0.82),
        textPrimary: FfiRgba(r: 29, g: 29, b: 31, a: 1.0),
        textSecondary: FfiRgba(r: 110, g: 110, b: 115, a: 1.0),
        textTertiary: FfiRgba(r: 142, g: 142, b: 147, a: 1.0),
        textQuaternary: FfiRgba(r: 174, g: 174, b: 178, a: 1.0),
        textOnAccent: FfiRgba(r: 255, g: 255, b: 255, a: 1.0),
        textGlass1: FfiRgba(r: 29, g: 29, b: 31, a: 1.0),
        textGlass2: FfiRgba(r: 69, g: 69, b: 74, a: 1.0),
        textGlass3: FfiRgba(r: 85, g: 85, b: 90, a: 1.0),
        textGlass4: FfiRgba(r: 106, g: 106, b: 112, a: 1.0),
        line: FfiRgba(r: 0, g: 0, b: 0, a: 0.08),
        lineSoft: FfiRgba(r: 0, g: 0, b: 0, a: 0.06),
        lineStrong: FfiRgba(r: 0, g: 0, b: 0, a: 0.14),
        lineHighlight: FfiRgba(r: 255, g: 255, b: 255, a: 0.55),
        accent: FfiRgba(r: 10, g: 132, b: 255, a: 1.0),
        accentHover: FfiRgba(r: 0, g: 113, b: 227, a: 1.0),
        accentSoft: FfiRgba(r: 10, g: 132, b: 255, a: 0.12),
        accentRing: FfiRgba(r: 10, g: 132, b: 255, a: 0.35),
        danger: FfiRgba(r: 255, g: 59, b: 48, a: 1.0),
        dangerSoft: FfiRgba(r: 255, g: 59, b: 48, a: 0.12),
        warning: FfiRgba(r: 255, g: 159, b: 10, a: 1.0),
        success: FfiRgba(r: 48, g: 209, b: 88, a: 1.0)
    )

    private static let darkTokens = FfiColorTokens(
        glassRgb: FfiRgb(r: 34, g: 38, b: 48),
        scrim: FfiRgba(r: 0, g: 0, b: 0, a: 0.52),
        surfaceWindow: FfiRgba(r: 28, g: 28, b: 30, a: 1.0),
        surfaceContent: FfiRgba(r: 30, g: 30, b: 32, a: 1.0),
        surfaceElevated: FfiRgba(r: 38, g: 38, b: 42, a: 1.0),
        surfaceSunken: FfiRgba(r: 22, g: 22, b: 24, a: 1.0),
        surfaceCard: FfiRgba(r: 38, g: 38, b: 42, a: 1.0),
        surfaceCardHover: FfiRgba(r: 46, g: 46, b: 51, a: 1.0),
        surfaceWell: FfiRgba(r: 255, g: 255, b: 255, a: 0.06),
        surfaceControl: FfiRgba(r: 255, g: 255, b: 255, a: 0.12),
        surfaceControlHover: FfiRgba(r: 255, g: 255, b: 255, a: 0.18),
        surfaceControlActive: FfiRgba(r: 255, g: 255, b: 255, a: 0.24),
        surfaceControlSolid: FfiRgba(r: 58, g: 58, b: 64, a: 1.0),
        surfaceSelection: FfiRgba(r: 255, g: 255, b: 255, a: 0.10),
        surfaceSelectionStrong: FfiRgba(r: 255, g: 255, b: 255, a: 0.14),
        surfaceHover: FfiRgba(r: 255, g: 255, b: 255, a: 0.06),
        surfaceNavSelected: FfiRgba(r: 255, g: 255, b: 255, a: 0.12),
        surfaceNavCard: FfiRgba(r: 255, g: 255, b: 255, a: 0.05),
        surfaceNavCardHover: FfiRgba(r: 255, g: 255, b: 255, a: 0.075),
        navRing: FfiRgba(r: 28, g: 28, b: 30, a: 0.78),
        textPrimary: FfiRgba(r: 245, g: 245, b: 247, a: 1.0),
        textSecondary: FfiRgba(r: 235, g: 235, b: 245, a: 0.62),
        textTertiary: FfiRgba(r: 235, g: 235, b: 245, a: 0.42),
        textQuaternary: FfiRgba(r: 235, g: 235, b: 245, a: 0.26),
        textOnAccent: FfiRgba(r: 255, g: 255, b: 255, a: 1.0),
        textGlass1: FfiRgba(r: 247, g: 247, b: 249, a: 1.0),
        textGlass2: FfiRgba(r: 240, g: 240, b: 246, a: 0.90),
        textGlass3: FfiRgba(r: 240, g: 240, b: 246, a: 0.76),
        textGlass4: FfiRgba(r: 240, g: 240, b: 246, a: 0.62),
        line: FfiRgba(r: 255, g: 255, b: 255, a: 0.10),
        lineSoft: FfiRgba(r: 255, g: 255, b: 255, a: 0.06),
        lineStrong: FfiRgba(r: 255, g: 255, b: 255, a: 0.18),
        lineHighlight: FfiRgba(r: 255, g: 255, b: 255, a: 0.14),
        accent: FfiRgba(r: 10, g: 132, b: 255, a: 1.0),
        accentHover: FfiRgba(r: 64, g: 156, b: 255, a: 1.0),
        accentSoft: FfiRgba(r: 10, g: 132, b: 255, a: 0.20),
        accentRing: FfiRgba(r: 10, g: 132, b: 255, a: 0.45),
        danger: FfiRgba(r: 255, g: 69, b: 58, a: 1.0),
        dangerSoft: FfiRgba(r: 255, g: 69, b: 58, a: 0.18),
        warning: FfiRgba(r: 255, g: 179, b: 64, a: 1.0),
        success: FfiRgba(r: 50, g: 215, b: 75, a: 1.0)
    )

    public static func colorTokens(isDark: Bool) -> FfiColorTokens {
        isDark ? darkTokens : lightTokens
    }

    public static func accentPalette(hex: String, isDark: Bool) -> FfiAccentPalette {
        let parsed = GlassColorEngine.parseHex(hex)
        let br = Int(parsed?.r ?? 0x0a)
        let bg = Int(parsed?.g ?? 0x84)
        let bb = Int(parsed?.b ?? 0xff)

        func mix(_ a: Int, _ b: Int, _ t: Double) -> UInt8 {
            UInt8(min(255, max(0, Int((Double(a) + (Double(b) - Double(a)) * t).rounded()))))
        }
        func lin(_ v: Int) -> Double {
            let s = Double(v) / 255.0
            return s <= 0.03928 ? s / 12.92 : pow((s + 0.055) / 1.055, 2.4)
        }
        let lum = 0.2126 * lin(br) + 0.7152 * lin(bg) + 0.0722 * lin(bb)

        let ar = isDark ? mix(br, 255, 0.06) : mix(br, 0, 0.10)
        let ag = isDark ? mix(bg, 255, 0.06) : mix(bg, 0, 0.10)
        let ab = isDark ? mix(bb, 255, 0.06) : mix(bb, 0, 0.10)
        let hr = isDark ? mix(br, 255, 0.16) : mix(br, 0, 0.22)
        let hg = isDark ? mix(bg, 255, 0.16) : mix(bg, 0, 0.22)
        let hb = isDark ? mix(bb, 255, 0.16) : mix(bb, 0, 0.22)
        let ink = lum > 0.62 ? FfiRgb(r: 0x1d, g: 0x1d, b: 0x1f) : FfiRgb(r: 0xff, g: 0xff, b: 0xff)

        return FfiAccentPalette(
            base: FfiRgb(r: UInt8(br), g: UInt8(bg), b: UInt8(bb)),
            accent: FfiRgba(r: ar, g: ag, b: ab, a: 1.0),
            accentHover: FfiRgba(r: hr, g: hg, b: hb, a: 1.0),
            accentSoft: FfiRgba(r: UInt8(br), g: UInt8(bg), b: UInt8(bb), a: isDark ? 0.22 : 0.12),
            accentRing: FfiRgba(r: UInt8(br), g: UInt8(bg), b: UInt8(bb), a: isDark ? 0.48 : 0.36),
            textOnAccent: ink
        )
    }

    public static func presets() -> [FfiSwatchPreset] {
        [
            FfiSwatchPreset(id: "blue", name: "Blue", nameZh: "蓝色", hex: "#0a84ff"),
            FfiSwatchPreset(id: "purple", name: "Purple", nameZh: "紫色", hex: "#bf5af2"),
            FfiSwatchPreset(id: "pink", name: "Pink", nameZh: "粉色", hex: "#ff375f"),
            FfiSwatchPreset(id: "red", name: "Red", nameZh: "红色", hex: "#ff453a"),
            FfiSwatchPreset(id: "orange", name: "Orange", nameZh: "橙色", hex: "#ff9f0a"),
            FfiSwatchPreset(id: "yellow", name: "Yellow", nameZh: "黄色", hex: "#ffd60a"),
            FfiSwatchPreset(id: "green", name: "Green", nameZh: "绿色", hex: "#30d158"),
            FfiSwatchPreset(id: "graphite", name: "Graphite", nameZh: "石墨", hex: "#8e8e93"),
        ]
    }

    public static func radii(smooth: Bool) -> FfiRadiusScale {
        smooth
            ? FfiRadiusScale(xs: 9, sm: 13, md: 17, lg: 22, xl: 26, window: 22, pill: 999, cornerK: 1.15)
            : FfiRadiusScale(xs: 6, sm: 9, md: 12, lg: 15, xl: 18, window: 20, pill: 999, cornerK: 1.0)
    }

    public static func typography() -> FfiTypographyTokens {
        FfiTypographyTokens(
            fs11: 11, fs12: 12, fs13: 13, fs15: 15,
            fs17: 17, fs22: 22, fs28: 28, fs34: 34,
            lhTight: 1.15, lhSnug: 1.3, lhBase: 1.5,
            trackingDisplay: -0.022, trackingTitle: -0.014,
            trackingBody: -0.004, trackingCaption: 0.006, trackingSection: 0.02
        )
    }
}

// MARK: - Optics Engine

public enum GlassOpticsEngine {
    public static func optics(for surface: FfiSurfaceKind) -> FfiGlassOptics {
        switch surface {
        case .chrome:
            return FfiGlassOptics(band: 28, amount: 18, depth: 0.65, dispersion: 0.24, vibrancy: 1.85, coating: 0.22, strokeHalf: 0.85, strokeFeather: 0.32, strokeAlpha: 0.52, bloom: 0.52, falloff: 1, light: 0, blurK: 0.55, sheen: 0.16, sheenDepth: 6, cornerGap: 0.45, darkWidth: 0.55, darkAlpha: 0.22, hlBottom: 0.88, cornerK: 1.15)
        case .panel:
            return FfiGlassOptics(band: 34, amount: 24, depth: 0.70, dispersion: 0.32, vibrancy: 1.85, coating: 0.24, strokeHalf: 0.90, strokeFeather: 0.28, strokeAlpha: 0.62, bloom: 0.62, falloff: 1, light: 0, blurK: 0.60, sheen: 0.20, sheenDepth: 7, cornerGap: 0.45, darkWidth: 0.55, darkAlpha: 0.24, hlBottom: 0.88, cornerK: 1.15)
        case .capsule:
            return FfiGlassOptics(band: 22, amount: 20, depth: 0.76, dispersion: 0.0, vibrancy: 2.00, coating: 0.14, strokeHalf: 0.95, strokeFeather: 0.30, strokeAlpha: 0.72, bloom: 0.58, falloff: 1, light: 0, blurK: 0.42, sheen: 0.24, sheenDepth: 6.5, cornerGap: 0.45, darkWidth: 0.45, darkAlpha: 0.16, hlBottom: 0.88, cornerK: 1.00)
        case .dock:
            return FfiGlassOptics(band: 24, amount: 20, depth: 0.72, dispersion: 0.32, vibrancy: 1.85, coating: 0.18, strokeHalf: 0.85, strokeFeather: 0.30, strokeAlpha: 0.58, bloom: 0.12, falloff: 1, light: 0, blurK: 0.35, sheen: 0.18, sheenDepth: 6, cornerGap: 0.45, darkWidth: 0.55, darkAlpha: 0.22, hlBottom: 0.88, cornerK: 1.00)
        case .menu:
            return FfiGlassOptics(band: 28, amount: 20, depth: 0.68, dispersion: 0.26, vibrancy: 1.80, coating: 0.32, strokeHalf: 0.85, strokeFeather: 0.30, strokeAlpha: 0.56, bloom: 0.56, falloff: 1, light: 0, blurK: 0.65, sheen: 0.18, sheenDepth: 6.5, cornerGap: 0.45, darkWidth: 0.55, darkAlpha: 0.24, hlBottom: 0.88, cornerK: 1.15)
        case .toast:
            return FfiGlassOptics(band: 18, amount: 16, depth: 0.70, dispersion: 0.28, vibrancy: 1.85, coating: 0.16, strokeHalf: 0.85, strokeFeather: 0.30, strokeAlpha: 0.56, bloom: 0.12, falloff: 1, light: 0, blurK: 0.35, sheen: 0.18, sheenDepth: 5.5, cornerGap: 0.45, darkWidth: 0.55, darkAlpha: 0.22, hlBottom: 0.88, cornerK: 1.00)
        case .sheet:
            return FfiGlassOptics(band: 36, amount: 24, depth: 0.68, dispersion: 0.28, vibrancy: 1.80, coating: 0.38, strokeHalf: 0.90, strokeFeather: 0.28, strokeAlpha: 0.62, bloom: 0.62, falloff: 1, light: 0, blurK: 0.75, sheen: 0.20, sheenDepth: 7.5, cornerGap: 0.45, darkWidth: 0.55, darkAlpha: 0.24, hlBottom: 0.88, cornerK: 1.15)
        case .thumb:
            return FfiGlassOptics(band: 6, amount: 10.5, depth: 0.78, dispersion: 0.24, vibrancy: 1.35, coating: 0.14, strokeHalf: 0.70, strokeFeather: 0.35, strokeAlpha: 0.0, bloom: 0.0, falloff: 1, light: 0, blurK: 0.30, sheen: 0.16, sheenDepth: 4.5, cornerGap: 0.45, darkWidth: 0.50, darkAlpha: 0.18, hlBottom: 0.88, cornerK: 1.00)
        }
    }

    public static func tier(for surface: FfiSurfaceKind) -> FfiGlassTierSpec {
        switch surface {
        case .chrome: return FfiGlassTierSpec(level: 1, lightAlpha: 0.32, darkAlpha: 0.32, blurPx: 8, saturation: 1.80)
        case .panel: return FfiGlassTierSpec(level: 2, lightAlpha: 0.28, darkAlpha: 0.30, blurPx: 10, saturation: 1.85)
        case .capsule: return FfiGlassTierSpec(level: 3, lightAlpha: 0.42, darkAlpha: 0.44, blurPx: 10, saturation: 1.85)
        case .dock: return FfiGlassTierSpec(level: 3, lightAlpha: 0.24, darkAlpha: 0.26, blurPx: 10, saturation: 1.85)
        case .menu: return FfiGlassTierSpec(level: 3, lightAlpha: 0.42, darkAlpha: 0.44, blurPx: 10, saturation: 1.80)
        case .toast: return FfiGlassTierSpec(level: 3, lightAlpha: 0.22, darkAlpha: 0.24, blurPx: 10, saturation: 1.85)
        case .sheet: return FfiGlassTierSpec(level: 4, lightAlpha: 0.50, darkAlpha: 0.52, blurPx: 14, saturation: 1.80)
        case .thumb: return FfiGlassTierSpec(level: 3, lightAlpha: 0.18, darkAlpha: 0.20, blurPx: 4, saturation: 1.35)
        }
    }

    public static func normalize(_ o: FfiGlassOptics) -> FfiGlassOptics {
        func clamp(_ v: Double, _ lo: Double, _ hi: Double) -> Double { min(max(v, lo), hi) }
        return FfiGlassOptics(
            band: clamp(o.band, 0, 240),
            amount: clamp(o.amount, 0, 120),
            depth: clamp(o.depth, 0, 1),
            dispersion: clamp(o.dispersion, 0, 1),
            vibrancy: clamp(o.vibrancy, 0, 4),
            coating: clamp(o.coating, 0, 1),
            strokeHalf: clamp(o.strokeHalf, 0, 20),
            strokeFeather: clamp(o.strokeFeather, 0, 20),
            strokeAlpha: clamp(o.strokeAlpha, 0, 1),
            bloom: clamp(o.bloom, 0, 1),
            falloff: clamp(o.falloff, 0.05, 20),
            light: (o.light.truncatingRemainder(dividingBy: 360) + 360).truncatingRemainder(dividingBy: 360),
            blurK: clamp(o.blurK, 0, 3),
            sheen: clamp(o.sheen, 0, 1),
            sheenDepth: clamp(o.sheenDepth, 0, 240),
            cornerGap: clamp(o.cornerGap, 0, 20),
            darkWidth: clamp(o.darkWidth, 0, 10),
            darkAlpha: clamp(o.darkAlpha, 0, 1),
            hlBottom: clamp(o.hlBottom, 0, 1),
            cornerK: clamp(o.cornerK, 0.5, 4)
        )
    }

    public static func displacementScale(for optics: FfiGlassOptics) -> CGFloat {
        (optics.amount > 0 && optics.band > 0) ? CGFloat(2.0 * optics.amount) : 0
    }

    public static func alpha(tier: FfiGlassTierSpec, isDark: Bool, intensity: Double) -> Double {
        let clamped = min(max(intensity, 0.0), 1.0)
        switch (tier.level, isDark) {
        case (1, _): return 0.16 + 0.16 * clamped
        case (3, false): return 0.24 + 0.18 * clamped
        case (3, true): return 0.26 + 0.18 * clamped
        case (4, false): return 0.30 + 0.20 * clamped
        case (4, true): return 0.32 + 0.20 * clamped
        default: return isDark ? tier.darkAlpha : tier.lightAlpha
        }
    }
}

// MARK: - Color, Localization, Icon, Input, Media, Navigation Engines

public enum GlassColorEngine {
    public static func parseHex(_ text: String) -> FfiRgba? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.hasPrefix("#") else { return nil }
        let body = String(trimmed.dropFirst())
        guard !body.isEmpty, body.allSatisfy(\.isHexDigit) else { return nil }
        let chars = Array(body)
        func hexVal(_ s: String) -> UInt8? { UInt8(s, radix: 16) }
        switch chars.count {
        case 3:
            guard let r = hexVal(String(chars[0])), let g = hexVal(String(chars[1])), let b = hexVal(String(chars[2])) else { return nil }
            return FfiRgba(r: r * 17, g: g * 17, b: b * 17, a: 1.0)
        case 6:
            guard let r = hexVal(String(chars[0...1])), let g = hexVal(String(chars[2...3])), let b = hexVal(String(chars[4...5])) else { return nil }
            return FfiRgba(r: r, g: g, b: b, a: 1.0)
        case 8:
            guard let r = hexVal(String(chars[0...1])), let g = hexVal(String(chars[2...3])), let b = hexVal(String(chars[4...5])), let a = hexVal(String(chars[6...7])) else { return nil }
            return FfiRgba(r: r, g: g, b: b, a: Double(a) / 255.0)
        default:
            return nil
        }
    }

    public static func normalizeHex(_ text: String) -> String {
        guard let c = parseHex(text) else { return text.trimmingCharacters(in: .whitespacesAndNewlines) }
        return String(format: "#%02x%02x%02x", c.r, c.g, c.b)
    }
}

public enum GlassLocalization {
    public static func strings(for locale: FfiLocale) -> FfiStrings {
        switch locale {
        case .en:
            return FfiStrings(
                emptyDefault: "No data",
                loading: "Loading…",
                close: "Close",
                pin: "Pin panel",
                unpin: "Unpin panel",
                cancel: "Cancel",
                confirm: "OK",
                clear: "Clear",
                retry: "Retry",
                searchPlaceholder: "Search",
                noResults: "No matches",
                themeLight: "Light",
                themeDark: "Dark",
                themeSystem: "System",
                themeCycleFmt: "Theme: {cur} (switch to {next})",
                removeFmt: "Remove {name}",
                selectPlaceholder: "Select…",
                suggestionsLabel: "Suggestions",
                enterToUse: "Press Enter to use this text",
                dropHint: "Drop files here",
                dropSubHint: "or click to choose",
                browse: "Browse…",
                selectedFilesLabel: "Selected files",
                filesSelectedFmt: "{n} files selected",
                fileUnsupportedFmt: "{name}: unsupported type",
                fileTooLargeFmt: "{name}: exceeds {size}",
                fileLimitFmt: "{name}: at most {limit} files",
                listSep: "; ",
                requiredFmt: "{name} is required",
                expandCardLabel: "Expanded card"
            )
        case .zhCn:
            return FfiStrings(
                emptyDefault: "没有数据",
                loading: "正在加载…",
                close: "关闭",
                pin: "固定面板",
                unpin: "取消固定",
                cancel: "取消",
                confirm: "确定",
                clear: "清除",
                retry: "重试",
                searchPlaceholder: "搜索",
                noResults: "没有匹配项",
                themeLight: "浅色",
                themeDark: "深色",
                themeSystem: "跟随系统",
                themeCycleFmt: "主题：{cur}（点击切换为{next}）",
                removeFmt: "移除 {name}",
                selectPlaceholder: "请选择",
                suggestionsLabel: "候选",
                enterToUse: "回车使用当前输入",
                dropHint: "把文件拖到这里",
                dropSubHint: "或点击选择文件",
                browse: "浏览…",
                selectedFilesLabel: "已选文件",
                filesSelectedFmt: "已选 {n} 个文件",
                fileUnsupportedFmt: "{name}：类型不支持",
                fileTooLargeFmt: "{name}：超过 {size}",
                fileLimitFmt: "{name}：最多 {limit} 个",
                listSep: "；",
                requiredFmt: "{name}不能为空",
                expandCardLabel: "扩展信息"
            )
        }
    }

    public static func format(_ template: String, _ replacements: [String: String]) -> String {
        var out = template
        for (k, v) in replacements {
            out = out.replacingOccurrences(of: "{\(k)}", with: v)
        }
        return out
    }
}

public enum GlassIconRegistry {
    public static var builtinCount: Int { 97 }
    public static func svgMarkup(for key: String) -> String? { nil }
}

public enum GlassInputEngine {
    public static func initials(for name: String) -> String {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "" }
        if trimmed.unicodeScalars.contains(where: { $0.value >= 0x3400 }) {
            return String(trimmed.prefix(1))
        }
        let parts = trimmed.split(whereSeparator: \.isWhitespace)
        if parts.count >= 2, let a = parts.first?.first, let b = parts.last?.first {
            return "\(a)\(b)".uppercased()
        }
        return String(trimmed.prefix(2)).uppercased()
    }
}

public enum GlassMediaEngine {
    public static func nextMode(_ mode: FfiPlayMode) -> FfiPlayMode {
        switch mode {
        case .sequential: return .loopList
        case .loopList: return .loopOne
        case .loopOne: return .shuffle
        case .shuffle: return .sequential
        }
    }

    public static func iconKey(for mode: FfiPlayMode) -> String {
        switch mode {
        case .sequential: return "media-sequential"
        case .loopList: return "media-repeat"
        case .loopOne: return "media-repeat-1"
        case .shuffle: return "shuffle"
        }
    }

    public static func formatDuration(ms: UInt64) -> String {
        let totalSecs = ms / 1000
        let h = totalSecs / 3600
        let m = (totalSecs % 3600) / 60
        let s = totalSecs % 60
        return h > 0 ? String(format: "%d:%02d:%02d", h, m, s) : String(format: "%02d:%02d", m, s)
    }

    public static func formatLyricTimestamp(ms: UInt64) -> String {
        let totalSecs = ms / 1000
        return String(format: "%02d:%02d", totalSecs / 60, totalSecs % 60)
    }

    public static func lyricLineState(index: Int, activeIndex: Int?) -> FfiLyricLineState {
        if let activeIndex {
            if index == activeIndex { return .active }
            if index < activeIndex { return .past }
        }
        return .future
    }

    public static func normalizeSpectrumBar(_ value: Float, active: Bool) -> CGFloat {
        guard active, value.isFinite else { return 0.06 }
        return CGFloat(min(max(value, 0.06), 1.0))
    }
}

public enum GlassNavigationEngine {
    public static func normalizeTabs(_ tabs: [FfiDocumentTab]) -> [FfiDocumentTab] {
        var seen = Set<String>()
        let unique = tabs.filter { seen.insert($0.id).inserted }
        return unique.filter(\.pinned) + unique.filter { !$0.pinned }
    }

    public static func nextTabAfterClosing(tabs: [FfiDocumentTab], closingId: String) -> String? {
        guard let idx = tabs.firstIndex(where: { $0.id == closingId }) else { return nil }
        if idx + 1 < tabs.count { return tabs[idx + 1].id }
        if idx > 0 { return tabs[idx - 1].id }
        return nil
    }

    public static func mergeToolbarFields(
        defaults: [FfiToolbarField],
        savedIds: [String],
        savedVisible: [Bool]
    ) -> [FfiToolbarField] {
        var byId = Dictionary(uniqueKeysWithValues: defaults.map { ($0.id, $0) })
        var merged: [FfiToolbarField] = []
        for (id, vis) in zip(savedIds, savedVisible) {
            if let item = byId.removeValue(forKey: id) {
                merged.append(FfiToolbarField(id: item.id, label: item.label, visible: item.locked ? true : vis, locked: item.locked))
            }
        }
        for d in defaults {
            if let item = byId.removeValue(forKey: d.id) {
                merged.append(FfiToolbarField(id: item.id, label: item.label, visible: item.locked ? true : item.visible, locked: item.locked))
            }
        }
        return merged
    }

    public static func sectionWaveWeights(count: Int, activeIndex: Int, trackHeight: CGFloat) -> [FfiWaveBarMetrics] {
        guard count > 0, trackHeight > 0 else { return [] }
        let sigma = 1.7
        let amp = 1.5
        let active = min(max(activeIndex, 0), count - 1)
        let mags = (0..<count).map { i -> Double in
            let d = Double(i - active)
            return 1.0 + amp * exp(-(d * d) / (2.0 * sigma * sigma))
        }
        let sum = mags.reduce(0, +)
        let unit = Double(trackHeight) / max(sum, 1e-6)
        return mags.map { mag in
            let t = (mag - 1.0) / amp
            return FfiWaveBarMetrics(height: unit * mag, width: 8.0 + (30.0 - 8.0) * t)
        }
    }

    public static func overflowRemovalOrder(actionIds: [String], priority: [String]) -> [String] {
        var out: [String] = []
        for id in priority where actionIds.contains(id) && !out.contains(id) {
            out.append(id)
        }
        for id in actionIds.reversed() where !out.contains(id) {
            out.append(id)
        }
        return out
    }

    public static func isStickyBarStuck(sentinelTop: CGFloat, containerTop: CGFloat, stickOffset: CGFloat) -> Bool {
        sentinelTop <= containerTop + stickOffset
    }
}

public struct FfiRangePair: Equatable, Hashable, Sendable {
    public let lo: Double
    public let hi: Double
}

public extension GlassInputEngine {
    static func quantize(_ value: Double, min lo: Double, max hi: Double, step: Double) -> Double {
        let upper = hi <= lo ? lo + 100.0 : hi
        let st = step <= 0 ? 1.0 : step
        let v = value.isFinite ? value : lo
        let q = Swift.min(Swift.max(lo + ((v - lo) / st).rounded() * st, lo), upper)
        return (q * 1_000_000.0).rounded() / 1_000_000.0
    }

    static func normalizeRange(_ a: Double, _ b: Double, min lo: Double, max hi: Double, step: Double) -> FfiRangePair {
        let qa = quantize(a, min: lo, max: hi, step: step)
        let qb = quantize(b, min: lo, max: hi, step: step)
        return qa <= qb ? FfiRangePair(lo: qa, hi: qb) : FfiRangePair(lo: qb, hi: qa)
    }

    static func sliderRefractionFactor(progress: Double) -> Double {
        let p = Swift.min(Swift.max(progress, 0.0), 1.0)
        return Swift.min(p * 12.0, (1.0 - p) * 12.0, 1.0)
    }

    static func splitTokens(_ raw: String) -> [String] {
        raw.components(separatedBy: CharacterSet(charactersIn: ",;，；\n\r"))
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
    }

    static func mergeTokens(existing: [String], raw: String, max: Int) -> [String] {
        var out = existing
        for part in splitTokens(raw) {
            if max > 0 && out.count >= max { break }
            if !out.contains(part) { out.append(part) }
        }
        return out
    }

    static func formatByteSize(_ bytes: Double) -> String {
        let b = Swift.max(0.0, bytes)
        let kb = 1024.0, mb = kb * 1024.0, gb = mb * 1024.0
        if b < kb { return String(format: "%.0f B", b) }
        if b < mb { return String(format: "%.1f KB", b / kb) }
        if b < gb { return String(format: "%.1f MB", b / mb) }
        return String(format: "%.1f GB", b / gb)
    }

    static func matchesAccept(fileName: String, mimeType: String, tokens: [String]) -> Bool {
        if tokens.isEmpty { return true }
        let n = fileName.lowercased(), m = mimeType.lowercased()
        return tokens.contains { raw in
            let t = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if t.hasPrefix(".") { return n.hasSuffix(t) }
            if t.hasSuffix("/*") { return m.hasPrefix(String(t.dropLast())) }
            if t == "*" || t == "*/*" { return true }
            return m == t
        }
    }
}

public enum FfiOverlayKind: Equatable, Hashable, Sendable {
    case menu, popover, dialog, sheet, drawer, expandCard
}

public struct FfiOverlayPushResult: Equatable, Hashable, Sendable {
    public let id: UInt32
    public let zIndex: UInt32
}

@MainActor
@Observable
public final class GlassOverlayStack {
    private struct Entry {
        let id: UInt32
        let kind: FfiOverlayKind
        let parentId: UInt32?
        var closing: Bool = false
    }
    private var entries: [Entry] = []
    private var nextId: UInt32 = 1
    public private(set) var revision: UInt64 = 0
    nonisolated public init() {}
    public var modalDepth: Int {
        _ = revision
        return entries.filter { !$0.closing && ($0.kind == .dialog || $0.kind == .sheet || $0.kind == .drawer) }.count
    }
    public var hasModal: Bool { modalDepth > 0 }
    public var topDismissTarget: UInt32? {
        _ = revision
        return entries.last(where: { !$0.closing })?.id
    }
    @discardableResult
    public func push(kind: FfiOverlayKind, parentId: UInt32? = nil) -> FfiOverlayPushResult {
        let id = nextId; nextId &+= 1
        entries.append(Entry(id: id, kind: kind, parentId: parentId))
        revision &+= 1
        return FfiOverlayPushResult(id: id, zIndex: UInt32(100 + entries.count))
    }
    @discardableResult
    public func markClosing(id: UInt32) -> Bool {
        guard let idx = entries.firstIndex(where: { $0.id == id && !$0.closing }) else { return false }
        entries[idx].closing = true; revision &+= 1; return true
    }
    @discardableResult
    public func remove(id: UInt32) -> Bool {
        let before = entries.count
        entries.removeAll { $0.id == id }
        if entries.count != before { revision &+= 1; return true }
        return false
    }
    public func isOpen(id: UInt32) -> Bool { _ = revision; return entries.contains { $0.id == id && !$0.closing } }
    public func isTop(id: UInt32) -> Bool { _ = revision; return entries.last(where: { !$0.closing })?.id == id }
    public func zIndex(id: UInt32) -> Int {
        _ = revision
        guard let idx = entries.firstIndex(where: { $0.id == id }) else { return 0 }
        return 100 + idx + 1
    }
    public func isDescendant(ancestor: UInt32, candidate: UInt32) -> Bool {
        _ = revision
        var cur: UInt32? = candidate
        while let id = cur {
            guard let e = entries.first(where: { $0.id == id }) else { return false }
            if e.parentId == ancestor { return true }
            cur = e.parentId
        }
        return false
    }
    public func hasActiveDescendant(ancestor: UInt32) -> Bool {
        _ = revision
        return entries.contains { !$0.closing && isDescendant(ancestor: ancestor, candidate: $0.id) }
    }
}
