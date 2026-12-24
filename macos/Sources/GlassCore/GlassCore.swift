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
    public var level: UInt8
    public var lightAlpha: Double
    public var darkAlpha: Double
    public var blur: Double
    public var saturate: Double

    public var blurPx: Double { get { blur } set { blur = newValue } }
    public var saturation: Double { get { saturate } set { saturate = newValue } }

    public init(level: UInt8, lightAlpha: Double, darkAlpha: Double, blur: Double, saturate: Double) {
        self.level = level
        self.lightAlpha = lightAlpha
        self.darkAlpha = darkAlpha
        self.blur = blur
        self.saturate = saturate
    }
}

public struct FfiStrings: Equatable, Hashable, Sendable {
    public var emptyDefault: String
    public var emptyCollection: String
    public var emptyTree: String
    public var loading: String
    public var selectPlaceholder: String
    public var menuLabel: String
    public var dialogLabel: String
    public var popoverLabel: String
    public var expandCardLabel: String
    public var sheetLabel: String
    public var drawerLabel: String
    public var tableLabel: String
    public var collectionLabel: String
    public var treeLabel: String
    public var paginationLabel: String
    public var filePickerLabel: String
    public var close: String
    public var pin: String
    public var unpin: String
    public var cancel: String
    public var confirm: String
    public var today: String
    public var clear: String
    public var retry: String
    public var dragClose: String
    public var monthYearFmt: String
    public var dayLabelFmt: String
    public var weekdays: [String]
    public var prevMonth: String
    public var nextMonth: String
    public var dateLabel: String
    public var dateRangeLabel: String
    public var pickDate: String
    public var pickDateRange: String
    public var pickRangeBlank: String
    public var timeLabel: String
    public var timeRangeLabel: String
    public var startTime: String
    public var endTime: String
    public var crossesMidnight: String
    public var hour: String
    public var minute: String
    public var second: String
    public var meridiem: String
    public var am: String
    public var pm: String
    public var prevPage: String
    public var nextPage: String
    public var pageLabelFmt: String
    public var pagesLabel: String
    public var pageStatusFmt: String
    public var rowsStatusFmt: String
    public var selectedFmt: String
    public var rowsSelectedFmt: String
    public var editCellFmt: String
    public var resizeColumn: String
    public var searchPlaceholder: String
    public var suggestionsLabel: String
    public var noResults: String
    public var enterToUse: String
    public var dropHint: String
    public var dropSubHint: String
    public var browse: String
    public var selectedFilesLabel: String
    public var filesSelectedFmt: String
    public var removeFmt: String
    public var fileUnsupportedFmt: String
    public var fileTooLargeFmt: String
    public var fileLimitFmt: String
    public var listSep: String
    public var requiredFmt: String
    public var glassEffectsLabel: String
    public var glassEffectsAuto: String
    public var glassEffectsBlur: String
    public var glassEffectsSolid: String
    public var themeLight: String
    public var themeDark: String
    public var themeSystem: String
    public var themeCycleFmt: String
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
        case .chrome: return FfiGlassTierSpec(level: 1, lightAlpha: 0.32, darkAlpha: 0.32, blur: 8, saturate: 1.80)
        case .panel: return FfiGlassTierSpec(level: 2, lightAlpha: 0.28, darkAlpha: 0.30, blur: 10, saturate: 1.85)
        case .capsule: return FfiGlassTierSpec(level: 3, lightAlpha: 0.42, darkAlpha: 0.44, blur: 10, saturate: 1.85)
        case .dock: return FfiGlassTierSpec(level: 3, lightAlpha: 0.24, darkAlpha: 0.26, blur: 10, saturate: 1.85)
        case .menu: return FfiGlassTierSpec(level: 3, lightAlpha: 0.42, darkAlpha: 0.44, blur: 10, saturate: 1.80)
        case .toast: return FfiGlassTierSpec(level: 3, lightAlpha: 0.22, darkAlpha: 0.24, blur: 10, saturate: 1.85)
        case .sheet: return FfiGlassTierSpec(level: 4, lightAlpha: 0.50, darkAlpha: 0.52, blur: 14, saturate: 1.80)
        case .thumb: return FfiGlassTierSpec(level: 3, lightAlpha: 0.18, darkAlpha: 0.20, blur: 4, saturate: 1.35)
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
                emptyCollection: "No items",
                emptyTree: "No nodes",
                loading: "Loading…",
                selectPlaceholder: "Select…",
                menuLabel: "Menu",
                dialogLabel: "Dialog",
                popoverLabel: "Popover",
                expandCardLabel: "Expanded card",
                sheetLabel: "Sheet",
                drawerLabel: "Drawer",
                tableLabel: "Data table",
                collectionLabel: "Collection",
                treeLabel: "Tree",
                paginationLabel: "Pagination",
                filePickerLabel: "File picker",
                close: "Close",
                pin: "Pin panel",
                unpin: "Unpin panel",
                cancel: "Cancel",
                confirm: "OK",
                today: "Today",
                clear: "Clear",
                retry: "Retry",
                dragClose: "Drag to close",
                monthYearFmt: "{y}-{m}",
                dayLabelFmt: "{y}-{m}-{d}",
                weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                prevMonth: "Previous month",
                nextMonth: "Next month",
                dateLabel: "Date",
                dateRangeLabel: "Date range",
                pickDate: "Pick date",
                pickDateRange: "Pick date range",
                pickRangeBlank: "Select range",
                timeLabel: "Time",
                timeRangeLabel: "Time range",
                startTime: "Start time",
                endTime: "End time",
                crossesMidnight: "Crosses midnight",
                hour: "Hour",
                minute: "Minute",
                second: "Second",
                meridiem: "AM/PM",
                am: "AM",
                pm: "PM",
                prevPage: "Previous page",
                nextPage: "Next page",
                pageLabelFmt: "Page {n}",
                pagesLabel: "Pages",
                pageStatusFmt: "Page {cur} of {total}",
                rowsStatusFmt: "{n} rows",
                selectedFmt: "{n} selected",
                rowsSelectedFmt: "{n} rows selected",
                editCellFmt: "Edit {col}",
                resizeColumn: "Resize column",
                searchPlaceholder: "Search",
                suggestionsLabel: "Suggestions",
                noResults: "No matches",
                enterToUse: "Press Enter to use this text",
                dropHint: "Drop files here",
                dropSubHint: "or click to choose",
                browse: "Browse…",
                selectedFilesLabel: "Selected files",
                filesSelectedFmt: "{n} files selected",
                removeFmt: "Remove {name}",
                fileUnsupportedFmt: "{name}: unsupported type",
                fileTooLargeFmt: "{name}: exceeds {size}",
                fileLimitFmt: "{name}: at most {limit} files",
                listSep: "; ",
                requiredFmt: "{name} is required",
                glassEffectsLabel: "Glass effects",
                glassEffectsAuto: "Full",
                glassEffectsBlur: "Blur only",
                glassEffectsSolid: "Solid",
                themeLight: "Light",
                themeDark: "Dark",
                themeSystem: "System",
                themeCycleFmt: "Theme: {cur} (switch to {next})"
            )
        case .zhCn:
            return FfiStrings(
                emptyDefault: "没有数据",
                emptyCollection: "暂无项目",
                emptyTree: "暂无节点",
                loading: "正在加载…",
                selectPlaceholder: "请选择",
                menuLabel: "菜单",
                dialogLabel: "对话框",
                popoverLabel: "浮层",
                expandCardLabel: "扩展信息",
                sheetLabel: "面板",
                drawerLabel: "抽屉",
                tableLabel: "数据表格",
                collectionLabel: "集合",
                treeLabel: "树形列表",
                paginationLabel: "分页",
                filePickerLabel: "文件选择",
                close: "关闭",
                pin: "固定面板",
                unpin: "取消固定",
                cancel: "取消",
                confirm: "确定",
                today: "今天",
                clear: "清除",
                retry: "重试",
                dragClose: "拖拽关闭",
                monthYearFmt: "{y}年{m}月",
                dayLabelFmt: "{y}年{m}月{d}日",
                weekdays: ["一", "二", "三", "四", "五", "六", "日"],
                prevMonth: "上个月",
                nextMonth: "下个月",
                dateLabel: "日期",
                dateRangeLabel: "日期范围",
                pickDate: "选择日期",
                pickDateRange: "选择日期范围",
                pickRangeBlank: "请选择范围",
                timeLabel: "时间",
                timeRangeLabel: "时间范围",
                startTime: "开始时间",
                endTime: "结束时间",
                crossesMidnight: "次日",
                hour: "时",
                minute: "分",
                second: "秒",
                meridiem: "上午/下午",
                am: "上午",
                pm: "下午",
                prevPage: "上一页",
                nextPage: "下一页",
                pageLabelFmt: "第 {n} 页",
                pagesLabel: "页码",
                pageStatusFmt: "第 {cur} / {total} 页",
                rowsStatusFmt: "共 {n} 行",
                selectedFmt: "已选 {n} 项",
                rowsSelectedFmt: "已选 {n} 行",
                editCellFmt: "编辑 {col}",
                resizeColumn: "调整列宽",
                searchPlaceholder: "搜索",
                suggestionsLabel: "候选",
                noResults: "没有匹配项",
                enterToUse: "回车使用当前输入",
                dropHint: "把文件拖到这里",
                dropSubHint: "或点击选择文件",
                browse: "浏览…",
                selectedFilesLabel: "已选文件",
                filesSelectedFmt: "已选 {n} 个文件",
                removeFmt: "移除 {name}",
                fileUnsupportedFmt: "{name}：类型不支持",
                fileTooLargeFmt: "{name}：超过 {size}",
                fileLimitFmt: "{name}：最多 {limit} 个",
                listSep: "；",
                requiredFmt: "{name}不能为空",
                glassEffectsLabel: "玻璃效果",
                glassEffectsAuto: "完整效果",
                glassEffectsBlur: "仅模糊",
                glassEffectsSolid: "性能优先",
                themeLight: "浅色",
                themeDark: "深色",
                themeSystem: "跟随系统",
                themeCycleFmt: "主题：{cur}（点击切换为{next}）"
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

// MARK: - GlassDesign v1.0.0 Parity Additions (Calendar, Selection, Table, Tree, Color)

public struct FfiDate: Equatable, Hashable, Sendable {
    public var year: Int32
    public var month: UInt32
    public var day: UInt32

    public init(year: Int32, month: UInt32, day: UInt32) {
        self.year = year
        self.month = month
        self.day = day
    }
}

public struct FfiDatePair: Equatable, Hashable, Sendable {
    public var start: FfiDate
    public var end: FfiDate

    public init(start: FfiDate, end: FfiDate) {
        self.start = start
        self.end = end
    }
}

public struct FfiCalendarCell: Equatable, Hashable, Sendable, Identifiable {
    public var year: Int32
    public var month: UInt32
    public var day: UInt32
    public var key: String
    public var inMonth: Bool
    public var id: String { key }

    public init(year: Int32, month: UInt32, day: UInt32, key: String, inMonth: Bool) {
        self.year = year
        self.month = month
        self.day = day
        self.key = key
        self.inMonth = inMonth
    }
}

public enum FfiSelectionMode: Equatable, Hashable, Sendable {
    case none
    case single
    case multiple
}

public struct FfiSelectionResult: Equatable, Hashable, Sendable {
    public var selected: [String]
    public var anchor: String?
    public var changed: Bool

    public init(selected: [String], anchor: String?, changed: Bool) {
        self.selected = selected
        self.anchor = anchor
        self.changed = changed
    }
}

public enum FfiSortDir: Equatable, Hashable, Sendable {
    case asc
    case desc
}

public struct FfiSortSpec: Equatable, Hashable, Sendable {
    public var key: String
    public var dir: FfiSortDir

    public init(key: String, dir: FfiSortDir) {
        self.key = key
        self.dir = dir
    }
}

public struct FfiDataRow: Equatable, Hashable, Sendable {
    public var id: String
    public var cells: [String]

    public init(id: String, cells: [String]) {
        self.id = id
        self.cells = cells
    }
}

public struct FfiTreeInputNode: Equatable, Hashable, Sendable {
    public var id: String
    public var parentId: String?
    public var label: String
    public var icon: String?
    public var badge: String?
    public var disabled: Bool
    public var loading: Bool
    public var errorMessage: String?

    public init(id: String, parentId: String?, label: String, icon: String?, badge: String?, disabled: Bool, loading: Bool, errorMessage: String?) {
        self.id = id
        self.parentId = parentId
        self.label = label
        self.icon = icon
        self.badge = badge
        self.disabled = disabled
        self.loading = loading
        self.errorMessage = errorMessage
    }
}

public enum FfiTreeRowKind: Equatable, Hashable, Sendable {
    case node
    case loading
    case error(message: String)
}

public struct FfiFlatTreeRow: Equatable, Hashable, Sendable, Identifiable {
    public var key: String
    public var label: String
    public var icon: String?
    public var badge: String?
    public var disabled: Bool
    public var branch: Bool
    public var expanded: Bool
    public var depth: UInt32
    public var level: UInt32
    public var parent: String?
    public var firstChild: String?
    public var kind: FfiTreeRowKind
    public var id: String { key }

    public init(key: String, label: String, icon: String?, badge: String?, disabled: Bool, branch: Bool, expanded: Bool, depth: UInt32, level: UInt32, parent: String?, firstChild: String?, kind: FfiTreeRowKind) {
        self.key = key
        self.label = label
        self.icon = icon
        self.badge = badge
        self.disabled = disabled
        self.branch = branch
        self.expanded = expanded
        self.depth = depth
        self.level = level
        self.parent = parent
        self.firstChild = firstChild
        self.kind = kind
    }
}

public struct FfiColorResult: Equatable, Hashable, Sendable {
    public var h: Double
    public var s: Double
    public var v: Double
    public var a: Double
    public var rgba: FfiRgba
    public var hex: String
    public var hexRgb: String
    public var alphaPct: Int32

    public init(h: Double, s: Double, v: Double, a: Double, rgba: FfiRgba, hex: String, hexRgb: String, alphaPct: Int32) {
        self.h = h
        self.s = s
        self.v = v
        self.a = a
        self.rgba = rgba
        self.hex = hex
        self.hexRgb = hexRgb
        self.alphaPct = alphaPct
    }
}

public extension GlassColorEngine {
    static func fromHsv(h: Double, s: Double, v: Double, a: Double = 1.0) -> FfiColorResult {
        let hh = ((h.truncatingRemainder(dividingBy: 360.0)) + 360.0).truncatingRemainder(dividingBy: 360.0)
        let ss = min(max(s, 0.0), 1.0)
        let vv = min(max(v, 0.0), 1.0)
        let aa = min(max(a, 0.0), 1.0)
        let c = vv * ss
        let x = c * (1.0 - abs(((hh / 60.0).truncatingRemainder(dividingBy: 2.0)) - 1.0))
        let m = vv - c
        let (r1, g1, b1): (Double, Double, Double)
        switch hh {
        case 0..<60: (r1, g1, b1) = (c, x, 0)
        case 60..<120: (r1, g1, b1) = (x, c, 0)
        case 120..<180: (r1, g1, b1) = (0, c, x)
        case 180..<240: (r1, g1, b1) = (0, x, c)
        case 240..<300: (r1, g1, b1) = (x, 0, c)
        default: (r1, g1, b1) = (c, 0, x)
        }
        let r = UInt8(((r1 + m) * 255.0).rounded().clamped(to: 0...255))
        let g = UInt8(((g1 + m) * 255.0).rounded().clamped(to: 0...255))
        let b = UInt8(((b1 + m) * 255.0).rounded().clamped(to: 0...255))
        let aByte = UInt8((aa * 255.0).rounded().clamped(to: 0...255))
        let hexRgb = String(format: "#%02x%02x%02x", r, g, b)
        let hex = aByte == 255 ? hexRgb : String(format: "#%02x%02x%02x%02x", r, g, b, aByte)
        return FfiColorResult(
            h: hh,
            s: ss,
            v: vv,
            a: aa,
            rgba: FfiRgba(r: r, g: g, b: b, a: aa),
            hex: hex,
            hexRgb: hexRgb,
            alphaPct: Int32((aa * 100.0).rounded())
        )
    }

    static func fromHex(_ text: String) -> FfiColorResult? {
        guard let rgba = parseHex(text) else { return nil }
        let r = Double(rgba.r) / 255.0
        let g = Double(rgba.g) / 255.0
        let b = Double(rgba.b) / 255.0
        let maxV = max(r, g, b)
        let minV = min(r, g, b)
        let delta = maxV - minV
        var h: Double = 0
        if delta > 1e-6 {
            if maxV == r {
                h = 60.0 * (((g - b) / delta).truncatingRemainder(dividingBy: 6.0))
            } else if maxV == g {
                h = 60.0 * (((b - r) / delta) + 2.0)
            } else {
                h = 60.0 * (((r - g) / delta) + 4.0)
            }
            if h < 0 { h += 360.0 }
        }
        let s = maxV <= 1e-6 ? 0.0 : delta / maxV
        let aByte = UInt8((rgba.a * 255.0).rounded().clamped(to: 0...255))
        let hexRgb = String(format: "#%02x%02x%02x", rgba.r, rgba.g, rgba.b)
        let hex = aByte == 255 ? hexRgb : String(format: "#%02x%02x%02x%02x", rgba.r, rgba.g, rgba.b, aByte)
        return FfiColorResult(
            h: h,
            s: s,
            v: maxV,
            a: rgba.a,
            rgba: rgba,
            hex: hex,
            hexRgb: hexRgb,
            alphaPct: Int32((rgba.a * 100.0).rounded())
        )
    }
}

private extension Double {
    func clamped(to range: ClosedRange<Double>) -> Double {
        Swift.min(Swift.max(self, range.lowerBound), range.upperBound)
    }
}

public enum GlassCalendarEngine {
    public static func isLeapYear(_ year: Int) -> Bool {
        (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
    }

    public static func daysInMonth(year: Int, month: Int) -> Int {
        switch month {
        case 1, 3, 5, 7, 8, 10, 12: return 31
        case 4, 6, 9, 11: return 30
        case 2: return isLeapYear(year) ? 29 : 28
        default: return 30
        }
    }

    private static func daysFromCivil(year y0: Int, month m0: Int, day d: Int) -> Int64 {
        let y = Int64(y0) - (m0 <= 2 ? 1 : 0)
        let era = (y >= 0 ? y : y - 399) / 400
        let yoe = y - era * 400
        let m = Int64(m0)
        let doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + Int64(d) - 1
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        return era * 146097 + doe - 719468
    }

    private static func civilFromDays(_ z0: Int64) -> FfiDate {
        let z = z0 + 719468
        let era = (z >= 0 ? z : z - 146096) / 146097
        let doe = z - era * 146097
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
        var y = yoe + era * 400
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
        let mp = (5 * doy + 2) / 153
        let d = doy - (153 * mp + 2) / 5 + 1
        let m = mp + (mp < 10 ? 3 : -9)
        if m <= 2 { y += 1 }
        return FfiDate(year: Int32(y), month: UInt32(m), day: UInt32(d))
    }

    public static func addDays(to date: FfiDate, delta: Int) -> FfiDate {
        let days = daysFromCivil(year: Int(date.year), month: Int(date.month), day: Int(date.day))
        return civilFromDays(days + Int64(delta))
    }

    public static func addMonths(to date: FfiDate, delta: Int) -> FfiDate {
        let total = Int(date.year) * 12 + (Int(date.month) - 1) + delta
        let y = total >= 0 ? total / 12 : ((total - 11) / 12)
        let m = ((total % 12) + 12) % 12 + 1
        let d = min(Int(date.day), daysInMonth(year: y, month: m))
        return FfiDate(year: Int32(y), month: UInt32(m), day: UInt32(d))
    }

    public static func weekdayMonday(_ date: FfiDate) -> Int {
        let days = daysFromCivil(year: Int(date.year), month: Int(date.month), day: Int(date.day))
        return Int(((days + 3) % 7 + 7) % 7)
    }

    public static func parseDate(_ raw: String) -> FfiDate? {
        let parts = raw.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: "-")
        guard parts.count == 3,
              let y = Int(parts[0]),
              let m = Int(parts[1]), (1...12).contains(m),
              let d = Int(parts[2]), (1...daysInMonth(year: y, month: m)).contains(d) else {
            return nil
        }
        return FfiDate(year: Int32(y), month: UInt32(m), day: UInt32(d))
    }

    public static func formatDate(_ date: FfiDate) -> String {
        String(format: "%04d-%02d-%02d", date.year, date.month, date.day)
    }

    public static func grid42(year: Int, month: Int) -> [FfiCalendarCell] {
        let clampedMonth = max(1, min(12, month))
        let first = FfiDate(year: Int32(year), month: UInt32(clampedMonth), day: 1)
        let leading = weekdayMonday(first)
        let start = addDays(to: first, delta: -leading)
        return (0..<42).map { i in
            let d = addDays(to: start, delta: i)
            return FfiCalendarCell(
                year: d.year,
                month: d.month,
                day: d.day,
                key: formatDate(d),
                inMonth: Int(d.year) == year && Int(d.month) == clampedMonth
            )
        }
    }

    public static func orderedPair(_ a: FfiDate, _ b: FfiDate) -> FfiDatePair {
        let da = (Int(a.year), Int(a.month), Int(a.day))
        let db = (Int(b.year), Int(b.month), Int(b.day))
        return da <= db ? FfiDatePair(start: a, end: b) : FfiDatePair(start: b, end: a)
    }

    public static func parseTime(_ raw: String) -> UInt32? {
        let parts = raw.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ":")
        guard parts.count == 2 || parts.count == 3,
              let h = Int(parts[0]), (0...23).contains(h),
              let m = Int(parts[1]), (0...59).contains(m) else {
            return nil
        }
        let s: Int
        if parts.count == 3 {
            guard let sv = Int(parts[2]), (0...59).contains(sv) else { return nil }
            s = sv
        } else {
            s = 0
        }
        return UInt32(h * 3600 + m * 60 + s)
    }

    public static func formatTime(seconds: UInt32, showSeconds: Bool) -> String {
        let clamped = seconds % 86400
        let h = clamped / 3600
        let m = (clamped % 3600) / 60
        let s = clamped % 60
        return showSeconds ? String(format: "%02u:%02u:%02u", h, m, s) : String(format: "%02u:%02u", h, m)
    }

    public static func snapTime(seconds: UInt32, stepSeconds: UInt32) -> UInt32 {
        let step = max(1, stepSeconds)
        let rounded = ((Double(seconds) / Double(step)).rounded()) * Double(step)
        return UInt32(max(0, min(86399, Int(rounded))))
    }

    public static func crossesMidnight(start: String, end: String) -> Bool {
        guard let s = parseTime(start), let e = parseTime(end) else { return false }
        return e < s
    }
}

public enum GlassSelectionEngine {
    public static func click(
        mode: FfiSelectionMode,
        selected: [String],
        anchor: String?,
        id: String,
        order: [String],
        toggle: Bool,
        range: Bool
    ) -> FfiSelectionResult {
        switch mode {
        case .none:
            return FfiSelectionResult(selected: selected, anchor: anchor, changed: false)
        case .single:
            if toggle && selected.contains(id) {
                return FfiSelectionResult(selected: [], anchor: nil, changed: true)
            }
            let changed = selected != [id]
            return FfiSelectionResult(selected: [id], anchor: id, changed: changed)
        case .multiple:
            if range, let anchor, let aIdx = order.firstIndex(of: anchor), let bIdx = order.firstIndex(of: id) {
                let lo = min(aIdx, bIdx)
                let hi = max(aIdx, bIdx)
                let next = Array(order[lo...hi])
                return FfiSelectionResult(selected: next, anchor: anchor, changed: next != selected)
            }
            if toggle {
                var next = selected
                if let idx = next.firstIndex(of: id) {
                    next.remove(at: idx)
                } else {
                    next.append(id)
                }
                return FfiSelectionResult(selected: next, anchor: id, changed: true)
            }
            return FfiSelectionResult(selected: [id], anchor: id, changed: selected != [id])
        }
    }

    public static func selectAll(order: [String], anchor: String? = nil) -> FfiSelectionResult {
        FfiSelectionResult(selected: order, anchor: anchor ?? order.last, changed: true)
    }
}

public enum GlassTableEngine {
    public static func cycleSort(current: FfiSortSpec?, key: String, server: Bool) -> FfiSortSpec? {
        guard let cur = current, cur.key == key else {
            return FfiSortSpec(key: key, dir: .asc)
        }
        switch cur.dir {
        case .asc: return FfiSortSpec(key: key, dir: .desc)
        case .desc: return server ? FfiSortSpec(key: key, dir: .asc) : nil
        }
    }

    public static func sortedIndices(
        rows: [FfiDataRow],
        columnKeys: [String],
        spec: FfiSortSpec?
    ) -> [Int] {
        let indices = Array(rows.indices)
        guard let spec, let colIdx = columnKeys.firstIndex(of: spec.key) else {
            return indices
        }
        return indices.sorted { ia, ib in
            let a = colIdx < rows[ia].cells.count ? rows[ia].cells[colIdx] : ""
            let b = colIdx < rows[ib].cells.count ? rows[ib].cells[colIdx] : ""
            let ord: ComparisonResult
            if let na = Double(a), let nb = Double(b) {
                ord = na < nb ? .orderedAscending : (na > nb ? .orderedDescending : .orderedSame)
            } else {
                ord = a.localizedStandardCompare(b)
            }
            if ord == .orderedSame { return ia < ib }
            return spec.dir == .asc ? (ord == .orderedAscending) : (ord == .orderedDescending)
        }
    }
}

public enum GlassTreeEngine {
    public static func flatten(
        nodes: [FfiTreeInputNode],
        expandedIds: Set<String>,
        loadingLabel: String
    ) -> [FfiFlatTreeRow] {
        var childrenByParent: [String?: [FfiTreeInputNode]] = [:]
        for n in nodes {
            childrenByParent[n.parentId, default: []].append(n)
        }
        var out: [FfiFlatTreeRow] = []
        func visit(_ list: [FfiTreeInputNode], depth: UInt32) {
            for n in list {
                let kids = childrenByParent[n.id] ?? []
                let isBranch = !kids.isEmpty || n.loading || n.errorMessage != nil
                let isExpanded = expandedIds.contains(n.id)
                out.append(FfiFlatTreeRow(
                    key: n.id,
                    label: n.label,
                    icon: n.icon,
                    badge: n.badge,
                    disabled: n.disabled,
                    branch: isBranch,
                    expanded: isExpanded,
                    depth: depth,
                    level: depth + 1,
                    parent: n.parentId,
                    firstChild: kids.first?.id,
                    kind: .node
                ))
                if isExpanded {
                    if n.loading {
                        out.append(FfiFlatTreeRow(
                            key: "\(n.id)::loading",
                            label: loadingLabel,
                            icon: nil,
                            badge: nil,
                            disabled: true,
                            branch: false,
                            expanded: false,
                            depth: depth + 1,
                            level: depth + 2,
                            parent: n.id,
                            firstChild: nil,
                            kind: .loading
                        ))
                    } else if let err = n.errorMessage {
                        out.append(FfiFlatTreeRow(
                            key: "\(n.id)::error",
                            label: err,
                            icon: nil,
                            badge: nil,
                            disabled: true,
                            branch: false,
                            expanded: false,
                            depth: depth + 1,
                            level: depth + 2,
                            parent: n.id,
                            firstChild: nil,
                            kind: .error(message: err)
                        ))
                    } else {
                        visit(kids, depth: depth + 1)
                    }
                }
            }
        }
        visit(childrenByParent[nil] ?? [], depth: 0)
        return out
    }
}

public enum GlassPaginationEngine {
    public static func pageWindow(current: Int, total: Int) -> [Int?] {
        guard total > 0 else { return [] }
        if total <= 7 {
            return (1...total).map { Optional($0) }
        }
        let cur = min(max(current, 1), total)
        var pages: [Int?] = [1]
        let start = max(2, cur - 1)
        let end = min(total - 1, cur + 1)
        if start > 2 { pages.append(nil) }
        for p in start...end { pages.append(p) }
        if end < total - 1 { pages.append(nil) }
        pages.append(total)
        return pages
    }
}

