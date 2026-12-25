import CoreGraphics
import Foundation
import GlassDesign
import SwiftUI

/// Official minimalist monochrome brand silhouettes for Aria's four major music platforms
/// (`wy`, `tx`, `kg`, `kw`) plus `all` and `local` fallbacks.
///
/// Sources:
/// - `wy`: Remix Icon (`ri:netease-cloud-music-line`) / vuepress-theme-hope `163music.svg` (`viewBox="170 170 684 684"`)
/// - `tx`: Rhine-Music-Database `qq.svg` (`viewBox="0 0 24 24"`)
/// - `kg`: vuepress-theme-hope `kugou.svg` (`viewBox="335 310 365 385"`)
/// - `kw`: woshi32s/liziair `kuwo.svg` (`viewBox="10 10 1004 1004"`)
///
/// Monochrome by default (inherits `.foregroundStyle`); pass `branded: true` for
/// dark-mode-aware brand accents.
struct PlatformIconView: View {
    @Environment(\.glassTheme) private var theme

    enum Platform: String, CaseIterable, Sendable {
        case wy
        case tx
        case kg
        case kw
        case all
        case local

        static func normalize(_ raw: String) -> Platform {
            switch raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
            case "wy", "netease": return .wy
            case "tx", "qq": return .tx
            case "kg", "kugou": return .kg
            case "kw", "kuwo": return .kw
            case "local": return .local
            case "all": return .all
            default: return .all
            }
        }

        func brandColor(isDark: Bool) -> Color {
            switch self {
            case .wy:
                return isDark
                    ? Color(red: 0xFF / 255.0, green: 0x4D / 255.0, blue: 0x5E / 255.0) // #FF4D5E
                    : Color(red: 0xE6 / 255.0, green: 0x00 / 255.0, blue: 0x26 / 255.0) // #E60026
            case .tx:
                return isDark
                    ? Color(red: 0x31 / 255.0, green: 0xD6 / 255.0, blue: 0x7C / 255.0) // #31D67C
                    : Color(red: 0x00 / 255.0, green: 0xC1 / 255.0, blue: 0x60 / 255.0) // #00C160
            case .kg:
                return isDark
                    ? Color(red: 0x45 / 255.0, green: 0xA8 / 255.0, blue: 0xFF / 255.0) // #45A8FF
                    : Color(red: 0x00 / 255.0, green: 0x88 / 255.0, blue: 0xFF / 255.0) // #0088FF
            case .kw:
                return isDark
                    ? Color(red: 0xFF / 255.0, green: 0xD2 / 255.0, blue: 0x4A / 255.0) // #FFD24A
                    : Color(red: 0xF5 / 255.0, green: 0xA6 / 255.0, blue: 0x23 / 255.0) // #F5A623
            case .all, .local:
                return .primary
            }
        }
    }

    let source: String
    var size: CGFloat = 14
    var branded: Bool = false
    var color: Color? = nil

    private var platform: Platform {
        Platform.normalize(source)
    }

    private var resolvedColor: Color? {
        if let color { return color }
        if branded { return platform.brandColor(isDark: theme.colors.isDark) }
        return nil
    }

    var body: some View {
        Group {
            switch platform {
            case .all:
                GlassIcon(
                    systemName: "square.grid.2x2",
                    size: size,
                    weight: .medium,
                    color: resolvedColor
                )
            case .local:
                GlassIcon(
                    systemName: "internaldrive",
                    size: size,
                    weight: .medium,
                    color: resolvedColor
                )
            case .wy, .tx, .kg, .kw:
                let shapeView = PlatformVectorShape(platform: platform)
                    .fill(style: FillStyle(eoFill: false))
                    .frame(width: size, height: size)

                if let resolvedColor {
                    shapeView.foregroundStyle(resolvedColor)
                } else {
                    shapeView
                }
            }
        }
        .accessibilityHidden(true)
    }

    /// Canonical monochrome brand SVG markup for inspection, documentation, or export.
    static func svgMarkup(for source: String) -> String {
        switch Platform.normalize(source) {
        case .wy:
            return Self.buildSvg(
                viewBox: PlatformCanonicalGeometry.wy.viewBoxString,
                paths: PlatformCanonicalGeometry.wy.paths
            )
        case .tx:
            return Self.buildSvg(
                viewBox: PlatformCanonicalGeometry.tx.viewBoxString,
                paths: PlatformCanonicalGeometry.tx.paths
            )
        case .kg:
            return Self.buildSvg(
                viewBox: PlatformCanonicalGeometry.kg.viewBoxString,
                paths: PlatformCanonicalGeometry.kg.paths
            )
        case .kw:
            return Self.buildSvg(
                viewBox: PlatformCanonicalGeometry.kw.viewBoxString,
                paths: PlatformCanonicalGeometry.kw.paths
            )
        case .local:
            return """
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><rect x="3" y="5" width="18" height="14" rx="2"/><line x1="3" y1="13" x2="21" y2="13"/></svg>
            """
        case .all:
            return """
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/></svg>
            """
        }
    }

    private static func buildSvg(viewBox: String, paths: [String]) -> String {
        let body = paths.map { "<path d=\"\($0)\"/>" }.joined()
        return "<svg viewBox=\"\(viewBox)\" fill=\"currentColor\" xmlns=\"http://www.w3.org/2000/svg\">\(body)</svg>"
    }
}

// MARK: - Canonical Official Brand Vector Data & Cached Path Geometry

private enum PlatformCanonicalGeometry {
    struct Spec: Sendable {
        let viewBox: CGRect
        let viewBoxString: String
        let paths: [String]
    }

    static let wy = Spec(
        viewBox: CGRect(x: 170, y: 170, width: 684, height: 684),
        viewBoxString: "170 170 684 684",
        paths: [
            "M605 206c5 0 12 2 17 4 21 5 41 14 58 28 11 9 16 21 13 35-4 12-11 21-23 24-13 4-23 0-32-7-12-8-26-15-42-14-14 2-26 16-26 28l3 18 9 30c0 1 2 3 4 3 36 2 70 14 100 35 29 21 52 48 70 81 12 24 19 49 21 75 1 35-2 70-16 102-33 75-89 124-170 147a281 281 0 0 1-354-221c-14-86 7-163 65-228 31-36 70-63 115-80 16-5 34 0 42 12 9 14 7 32-5 42-3 4-7 5-12 7-70 28-116 77-133 147-18 69-2 132 43 188 47 58 121 86 195 74 70-11 129-59 154-125 11-33 11-68-1-101-18-41-52-72-95-85h-4l6 23 14 54c10 39 0 74-27 102-26 26-57 39-94 35-42-3-70-26-90-61-10-19-14-39-15-60-2-33 7-65 26-91 21-30 51-49 84-61l9-4-6-21c-1-9-5-19-7-28-3-28 6-52 25-73 16-18 35-29 60-30 1 0 5 0 7-2 5-2 8-2 12-2m-74 218c-21 7-38 15-51 31a82 82 0 0 0-15 72c3 14 10 25 21 33 15 11 35 11 51 0 15-10 22-28 19-45l-16-60c-3-10-5-21-9-31"
        ]
    )

    static let tx = Spec(
        viewBox: CGRect(x: 0, y: 0, width: 24, height: 24),
        viewBoxString: "0 0 24 24",
        paths: [
            "M13.77 14.09C13.52 13.72 13.27 13.38 13.03 13.05C12.09 11.75 11.15 10.45 10.21 9.16C9.61 8.33 9.02 7.51 8.41 6.69C8.23 6.45 8.21 6.19 8.29 5.91C8.46 5.33 8.87 4.93 9.35 4.60C10.22 4.00 11.21 3.69 12.25 3.50C13.15 3.35 14.04 3.16 14.83 2.66C15.05 2.52 15.23 2.34 15.42 2.18C15.47 2.14 15.52 2.09 15.62 2.00C15.69 2.32 15.75 2.58 15.80 2.85C15.93 3.63 15.88 4.40 15.53 5.12C15.05 6.10 14.26 6.71 13.23 7.02C12.61 7.22 11.96 7.27 11.30 7.27C11.25 7.27 11.20 7.28 11.12 7.29C11.28 7.57 11.43 7.84 11.58 8.09C12.21 9.13 12.85 10.16 13.47 11.20L15.54 14.62C15.72 14.92 15.91 15.21 16.08 15.52C16.49 16.21 16.78 16.94 16.72 17.78C16.67 18.60 16.37 19.31 15.86 19.94C15.03 20.96 13.95 21.56 12.66 21.79C11.44 22.00 10.28 21.87 9.21 21.25C8.00 20.56 7.22 19.31 7.40 17.82C7.52 16.84 8.01 16.03 8.73 15.36C9.49 14.66 10.41 14.23 11.42 14.03C12.17 13.88 12.92 13.89 13.66 14.09C13.68 14.09 13.71 14.09 13.77 14.09Z"
        ]
    )

    static let kg = Spec(
        viewBox: CGRect(x: 335, y: 310, width: 365, height: 385),
        viewBoxString: "335 310 365 385",
        paths: [
            "M554 530l101 129h-92l-77-111a77 77 0 0 1-16-45l-14 156h-69l27-291h69l-12 131c1-13 10-19 10-19l111-112h85L558 488c-21 21-4 42-4 42"
        ]
    )

    static let kw = Spec(
        viewBox: CGRect(x: 10, y: 10, width: 1004, height: 1004),
        viewBoxString: "10 10 1004 1004",
        paths: [
            "M154.01256 137.260106l68.760073 68.270001s7.391083 23.41343-6.901011 32.284729c0 0-39.925849 34.004981-28.344152 74.920975 0 0 4.680686 31.794657 50.027328 45.096606 0 0 24.393573 1.480217 30.314441-2.710397 0 0 44.856571-25.87379 50.027328-60.628881 0 0 5.420794-17.002491-6.901011-41.156029L210.450828 147.121551s34.995126-13.061913 46.576823-48.797148c0 0 9.361371-38.935703-4.930723-57.668448 0 0-4.44065-5.910866-11.33166 0 0 0-28.834224 26.613899-44.356497 29.324296 0 0-8.381228 3.700542-14.052059 2.46036 0 0-12.571842 0-25.633755 12.571842 0 0-22.923358 27.604044-2.710397 52.247653z",
            "M95.353968 331.768599s-25.133682 66.729775-30.804513 153.972554c0 0-5.060741 133.329531 11.091625 196.168736 0 0 23.993515 99.314548 50.027328 134.309674 0 0 46.826859 72.70065 94.633863 98.824477 0 0 79.111589 47.316931 135.049783 56.18823 0 0 46.576823 11.581697 89.213068 13.31195h150.582058s126.178483-20.703033 146.631479-34.995126c0 0 111.146281-45.596679 153.292455-123.958158 0 0 56.438267-92.663574 62.839205-184.096967 0 0 12.321805-122.477941 2.960434-174.975631 0 0-13.551985-119.527509-39.185741-161.913718 0 0-37.705523-98.684456-138.750324-153.092426 0 0-84.042311-47.756996-185.577184-52.687718 0 0-182.366714-17.252527-275.030288 21.443141 0 0-12.321805 6.220911-13.061913 18.732744 0 0-0.830122 12.071768 9.811437 21.193105 0 0 8.181198 5.670831 18.77275 4.190614 0 0 80.831841-22.183249 116.317038-19.712888 0 0 176.205811-5.170757 213.421263 13.802022 0 0 87.732851 23.41343 127.408664 58.898628 0 0 60.128808 46.826859 86.752707 116.817111 0 0 27.844079 57.058358 32.034693 158.653241 0 0 3.700542 120.327626-5.420794 152.85239 0 0-13.802022 82.312057-35.735235 122.477941 0 0-31.294584 77.631372-119.527509 122.978015 0 0-30.554476 24.503589-144.171118 41.706109 0 0-97.594296 13.852029-187.547473 0 0 0-102.525018-4.000586-187.297436-67.329863 0 0-69.720213-41.116023-103.995234-165.114186 0 0-26.863935-106.855653-17.252527-189.217718 0 0 1.070157-94.193798 19.962924-140.280549l9.121336-27.354007s1.720252-18.732744-18.232671-25.87379c0 0-20.943068-3.830561-28.344152 14.102066z",
            "M496.872784 407.179645l-69.750217 69.570191s-25.173688 16.902476-24.633609 74.61093c0 0-0.150022 24.993661 27.974098 56.628295l66.409728 65.799639s2.340343 60.768902-61.489007 86.472666c0 0-60.048796 27.684055-112.716511-29.664345 0 0-16.542423-14.022054-20.853055-47.636978V395.19789s14.20208-67.839937 77.721385-78.621517c0 0 50.067334-8.151194 83.522235 20.13295 0 0 40.405919 35.955267 33.814953 70.470322z",
            "M443.66499 507.814387l163.353929-162.483801s42.776266-36.435337 100.254686-12.221791c0 0 34.385037 12.461825 53.237798 49.377233 0 0 20.292973 38.355618 1.84027 80.781834 0 0-8.631264 18.212668-17.742599 27.564037l-49.587264 48.927167 53.31781 54.147932s28.144123 31.4046 20.472999 74.550921c0 0-0.960141 41.466074-47.937022 72.390604 0 0-33.074845 23.733477-87.252781 9.35137 0 0-2.880422-0.720105-23.013371-13.421967L450.726024 580.014963s-27.324003-26.673907-7.071035-72.190575z"
        ]
    )

    static func spec(for platform: PlatformIconView.Platform) -> Spec? {
        switch platform {
        case .wy: return wy
        case .tx: return tx
        case .kg: return kg
        case .kw: return kw
        case .all, .local: return nil
        }
    }

    private static let lock = NSLock()
    private static var cache: [PlatformIconView.Platform: Path] = [:]

    static func cachedPath(for platform: PlatformIconView.Platform) -> Path? {
        guard let spec = spec(for: platform) else { return nil }
        lock.lock()
        if let existing = cache[platform] {
            lock.unlock()
            return existing
        }
        lock.unlock()

        var combined = Path()
        for d in spec.paths {
            combined.addPath(PlatformSvgPathParser.parse(d))
        }

        lock.lock()
        cache[platform] = combined
        lock.unlock()
        return combined
    }
}

private struct PlatformVectorShape: Shape {
    let platform: PlatformIconView.Platform

    func path(in rect: CGRect) -> Path {
        guard let spec = PlatformCanonicalGeometry.spec(for: platform),
              let raw = PlatformCanonicalGeometry.cachedPath(for: platform),
              rect.width > 0, rect.height > 0 else {
            return Path()
        }
        let vb = spec.viewBox
        let scale = min(rect.width / vb.width, rect.height / vb.height)
        let tx = rect.midX - vb.midX * scale
        let ty = rect.midY - vb.midY * scale
        let transform = CGAffineTransform(translationX: tx, y: ty).scaledBy(x: scale, y: scale)
        return raw.applying(transform)
    }
}

// MARK: - Self-Contained SVG Path Parser (M/L/H/V/C/S/Q/T/A/Z)

/// Converts SVG path data strings (including implicit repeated commands, compact negative/decimal
/// tokenization, and W3C SVG F.6.5/F.6.6 elliptical arc conversion) into SwiftUI `Path`.
private enum PlatformSvgPathParser {
    static func parse(_ d: String) -> Path {
        var path = Path()
        var scanner = Scanner(d)

        var current = CGPoint.zero
        var subpathStart = CGPoint.zero
        var lastCubicControl: CGPoint?
        var lastQuadControl: CGPoint?
        var activeCommand: Character?

        while true {
            if let cmd = scanner.nextCommand() {
                activeCommand = cmd
            } else if activeCommand == nil || !scanner.hasMoreNumberLike {
                break
            }

            guard let cmd = activeCommand else { break }

            switch cmd {
            case "M", "m":
                guard let x = scanner.nextNumber(), let y = scanner.nextNumber() else {
                    activeCommand = nil
                    continue
                }
                let pt = cmd == "m" ? CGPoint(x: current.x + x, y: current.y + y) : CGPoint(x: x, y: y)
                path.move(to: pt)
                current = pt
                subpathStart = pt
                lastCubicControl = nil
                lastQuadControl = nil
                // Subsequent coordinate pairs after M/m are implicit L/l.
                activeCommand = (cmd == "m") ? "l" : "L"

            case "L", "l":
                guard let x = scanner.nextNumber(), let y = scanner.nextNumber() else {
                    activeCommand = nil
                    continue
                }
                let pt = cmd == "l" ? CGPoint(x: current.x + x, y: current.y + y) : CGPoint(x: x, y: y)
                path.addLine(to: pt)
                current = pt
                lastCubicControl = nil
                lastQuadControl = nil

            case "H", "h":
                guard let x = scanner.nextNumber() else {
                    activeCommand = nil
                    continue
                }
                let pt = CGPoint(x: cmd == "h" ? current.x + x : x, y: current.y)
                path.addLine(to: pt)
                current = pt
                lastCubicControl = nil
                lastQuadControl = nil

            case "V", "v":
                guard let y = scanner.nextNumber() else {
                    activeCommand = nil
                    continue
                }
                let pt = CGPoint(x: current.x, y: cmd == "v" ? current.y + y : y)
                path.addLine(to: pt)
                current = pt
                lastCubicControl = nil
                lastQuadControl = nil

            case "C", "c":
                guard
                    let x1 = scanner.nextNumber(), let y1 = scanner.nextNumber(),
                    let x2 = scanner.nextNumber(), let y2 = scanner.nextNumber(),
                    let x = scanner.nextNumber(), let y = scanner.nextNumber()
                else {
                    activeCommand = nil
                    continue
                }
                let ox = (cmd == "c") ? current.x : 0
                let oy = (cmd == "c") ? current.y : 0
                let c1 = CGPoint(x: ox + x1, y: oy + y1)
                let c2 = CGPoint(x: ox + x2, y: oy + y2)
                let end = CGPoint(x: ox + x, y: oy + y)
                path.addCurve(to: end, control1: c1, control2: c2)
                current = end
                lastCubicControl = c2
                lastQuadControl = nil

            case "S", "s":
                guard
                    let x2 = scanner.nextNumber(), let y2 = scanner.nextNumber(),
                    let x = scanner.nextNumber(), let y = scanner.nextNumber()
                else {
                    activeCommand = nil
                    continue
                }
                let ox = (cmd == "s") ? current.x : 0
                let oy = (cmd == "s") ? current.y : 0
                let c1: CGPoint = if let prev = lastCubicControl {
                    CGPoint(x: 2 * current.x - prev.x, y: 2 * current.y - prev.y)
                } else {
                    current
                }
                let c2 = CGPoint(x: ox + x2, y: oy + y2)
                let end = CGPoint(x: ox + x, y: oy + y)
                path.addCurve(to: end, control1: c1, control2: c2)
                current = end
                lastCubicControl = c2
                lastQuadControl = nil

            case "Q", "q":
                guard
                    let x1 = scanner.nextNumber(), let y1 = scanner.nextNumber(),
                    let x = scanner.nextNumber(), let y = scanner.nextNumber()
                else {
                    activeCommand = nil
                    continue
                }
                let ox = (cmd == "q") ? current.x : 0
                let oy = (cmd == "q") ? current.y : 0
                let c1 = CGPoint(x: ox + x1, y: oy + y1)
                let end = CGPoint(x: ox + x, y: oy + y)
                path.addQuadCurve(to: end, control: c1)
                current = end
                lastQuadControl = c1
                lastCubicControl = nil

            case "T", "t":
                guard let x = scanner.nextNumber(), let y = scanner.nextNumber() else {
                    activeCommand = nil
                    continue
                }
                let ox = (cmd == "t") ? current.x : 0
                let oy = (cmd == "t") ? current.y : 0
                let c1: CGPoint = if let prev = lastQuadControl {
                    CGPoint(x: 2 * current.x - prev.x, y: 2 * current.y - prev.y)
                } else {
                    current
                }
                let end = CGPoint(x: ox + x, y: oy + y)
                path.addQuadCurve(to: end, control: c1)
                current = end
                lastQuadControl = c1
                lastCubicControl = nil

            case "A", "a":
                guard
                    let rx = scanner.nextNumber(),
                    let ry = scanner.nextNumber(),
                    let xAxisRotation = scanner.nextNumber(),
                    let largeArc = scanner.nextFlag(),
                    let sweep = scanner.nextFlag(),
                    let x = scanner.nextNumber(),
                    let y = scanner.nextNumber()
                else {
                    activeCommand = nil
                    continue
                }
                let ox = (cmd == "a") ? current.x : 0
                let oy = (cmd == "a") ? current.y : 0
                let end = CGPoint(x: ox + x, y: oy + y)
                addSvgArc(
                    to: &path,
                    from: current,
                    to: end,
                    rx: rx,
                    ry: ry,
                    xAxisRotationDegrees: xAxisRotation,
                    largeArc: largeArc,
                    sweep: sweep
                )
                current = end
                lastCubicControl = nil
                lastQuadControl = nil

            case "Z", "z":
                path.closeSubpath()
                current = subpathStart
                lastCubicControl = nil
                lastQuadControl = nil
                activeCommand = nil

            default:
                activeCommand = nil
            }
        }

        return path
    }

    private static func addSvgArc(
        to path: inout Path,
        from p1: CGPoint,
        to p2: CGPoint,
        rx rawRx: Double,
        ry rawRy: Double,
        xAxisRotationDegrees: Double,
        largeArc: Bool,
        sweep: Bool
    ) {
        if abs(p1.x - p2.x) < 1e-9, abs(p1.y - p2.y) < 1e-9 {
            return
        }
        var rx = abs(rawRx)
        var ry = abs(rawRy)
        if rx < 1e-9 || ry < 1e-9 {
            path.addLine(to: p2)
            return
        }

        let phi = xAxisRotationDegrees * .pi / 180.0
        let cosPhi = cos(phi)
        let sinPhi = sin(phi)

        let dx2 = (p1.x - p2.x) / 2.0
        let dy2 = (p1.y - p2.y) / 2.0
        let x1p = cosPhi * dx2 + sinPhi * dy2
        let y1p = -sinPhi * dx2 + cosPhi * dy2

        let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry)
        if lambda > 1.0 {
            let scale = sqrt(lambda)
            rx *= scale
            ry *= scale
        }

        let rxSq = rx * rx
        let rySq = ry * ry
        let x1pSq = x1p * x1p
        let y1pSq = y1p * y1p

        let num = max(0.0, rxSq * rySq - rxSq * y1pSq - rySq * x1pSq)
        let den = rxSq * y1pSq + rySq * x1pSq
        let factor = den > 1e-12 ? sqrt(num / den) : 0.0
        let sign = (largeArc == sweep) ? -1.0 : 1.0

        let cxp = sign * factor * (rx * y1p / ry)
        let cyp = sign * factor * (-ry * x1p / rx)

        let cx = cosPhi * cxp - sinPhi * cyp + (p1.x + p2.x) / 2.0
        let cy = sinPhi * cxp + cosPhi * cyp + (p1.y + p2.y) / 2.0

        func vectorAngle(ux: Double, uy: Double, vx: Double, vy: Double) -> Double {
            let dot = ux * vx + uy * vy
            let mag = sqrt((ux * ux + uy * uy) * (vx * vx + vy * vy))
            guard mag > 1e-12 else { return 0 }
            let clamped = min(1.0, max(-1.0, dot / mag))
            let angle = acos(clamped)
            return (ux * vy - uy * vx) < 0 ? -angle : angle
        }

        let theta1 = vectorAngle(ux: 1.0, uy: 0.0, vx: (x1p - cxp) / rx, vy: (y1p - cyp) / ry)
        var dTheta = vectorAngle(
            ux: (x1p - cxp) / rx,
            uy: (y1p - cyp) / ry,
            vx: (-x1p - cxp) / rx,
            vy: (-y1p - cyp) / ry
        )

        if !sweep, dTheta > 0 {
            dTheta -= 2.0 * .pi
        } else if sweep, dTheta < 0 {
            dTheta += 2.0 * .pi
        }

        let segments = max(1, Int(ceil(abs(dTheta) / (.pi / 2.0))))
        let delta = dTheta / Double(segments)
        let alpha = (4.0 / 3.0) * tan(delta / 4.0)

        for i in 0..<segments {
            let t1 = theta1 + Double(i) * delta
            let t2 = t1 + delta

            let cosT1 = cos(t1), sinT1 = sin(t1)
            let cosT2 = cos(t2), sinT2 = sin(t2)

            let e1x = cosT1 - alpha * sinT1
            let e1y = sinT1 + alpha * cosT1
            let e2x = cosT2 + alpha * sinT2
            let e2y = sinT2 - alpha * cosT2

            func mapPoint(_ px: Double, _ py: Double) -> CGPoint {
                CGPoint(
                    x: cx + cosPhi * (rx * px) - sinPhi * (ry * py),
                    y: cy + sinPhi * (rx * px) + cosPhi * (ry * py)
                )
            }

            let c1 = mapPoint(e1x, e1y)
            let c2 = mapPoint(e2x, e2y)
            let endPt = (i == segments - 1) ? p2 : mapPoint(cosT2, sinT2)
            path.addCurve(to: endPt, control1: c1, control2: c2)
        }
    }

    private struct Scanner {
        private let chars: [Character]
        private var idx: Int = 0

        init(_ text: String) {
            self.chars = Array(text)
        }

        var hasMoreNumberLike: Bool {
            var j = idx
            skipSeparators(from: &j)
            guard j < chars.count else { return false }
            let ch = chars[j]
            return ch.isNumber || ch == "+" || ch == "-" || ch == "."
        }

        mutating func nextCommand() -> Character? {
            skipSeparators(from: &idx)
            guard idx < chars.count else { return nil }
            let ch = chars[idx]
            if ch.isLetter {
                idx += 1
                return ch
            }
            return nil
        }

        mutating func nextFlag() -> Bool? {
            skipSeparators(from: &idx)
            guard idx < chars.count else { return nil }
            let ch = chars[idx]
            if ch == "0" || ch == "1" {
                idx += 1
                return ch == "1"
            }
            return nil
        }

        mutating func nextNumber() -> Double? {
            skipSeparators(from: &idx)
            guard idx < chars.count else { return nil }

            let start = idx
            if chars[idx] == "+" || chars[idx] == "-" {
                idx += 1
            }

            var hasDigits = false
            while idx < chars.count, chars[idx].isNumber {
                hasDigits = true
                idx += 1
            }

            if idx < chars.count, chars[idx] == "." {
                idx += 1
                while idx < chars.count, chars[idx].isNumber {
                    hasDigits = true
                    idx += 1
                }
            }

            guard hasDigits else {
                idx = start
                return nil
            }

            if idx < chars.count, chars[idx] == "e" || chars[idx] == "E" {
                let expPos = idx
                idx += 1
                if idx < chars.count, chars[idx] == "+" || chars[idx] == "-" {
                    idx += 1
                }
                var expDigits = false
                while idx < chars.count, chars[idx].isNumber {
                    expDigits = true
                    idx += 1
                }
                if !expDigits {
                    idx = expPos
                }
            }

            return Double(String(chars[start..<idx]))
        }

        private func skipSeparators(from pointer: inout Int) {
            while pointer < chars.count {
                let ch = chars[pointer]
                if ch.isWhitespace || ch == "," {
                    pointer += 1
                } else {
                    break
                }
            }
        }
    }
}

// MARK: - Platform Badges & Segmented Picker

/// Compact pill badge pairing `PlatformIconView` with a localized platform label.
struct PlatformSourceBadge: View {
    @Environment(\.glassTheme) private var theme
    let source: String
    var branded: Bool = false
    var showsLabel: Bool = true
    var highlighted: Bool = false
    var onDark: Bool = false

    var body: some View {
        let fg: Color = if onDark {
            Color.white.opacity(0.92)
        } else if highlighted {
            theme.colors.accent
        } else {
            theme.colors.textSecondary
        }

        let bg: Color = if onDark {
            highlighted ? theme.colors.accent.opacity(0.32) : Color.white.opacity(0.14)
        } else if highlighted {
            theme.colors.accentSoft
        } else {
            theme.colors.surfaceControl
        }

        HStack(spacing: GlassSpacing.s1 + 1) {
            PlatformIconView(
                source: source,
                size: 11,
                branded: branded && !onDark,
                color: branded && !onDark ? nil : fg
            )
            if showsLabel {
                Text(AriaFormatting.sourceLabel(source))
                    .font(GlassTypography.caption.weight(highlighted ? .medium : .regular))
                    .foregroundStyle(fg)
                    .lineLimit(1)
            }
        }
        .padding(.horizontal, GlassSpacing.s3)
        .padding(.vertical, 2)
        .background(bg, in: Capsule(style: .circular))
        .fixedSize(horizontal: true, vertical: false)
    }
}

struct PlatformSourceOption: Identifiable, Hashable, Sendable {
    let id: String
    let label: String
    var count: Int? = nil
}

/// Capsule segmented picker with `PlatformIconView` vector marks and smooth GlassDesign selection pill.
/// Unselected items show dark-mode-aware platform accents when `branded` is true; the active item
/// switches to high-contrast `textOnAccent` monochrome tint over the accent capsule for crisp legibility.
struct PlatformSourceSegmented: View {
    @Environment(\.glassTheme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Namespace private var indicatorNamespace

    let options: [PlatformSourceOption]
    @Binding var selection: String
    var size: GlassControlSize = .md
    var branded: Bool = false

    var body: some View {
        let colors = theme.colors

        GlassEffectGroup(spacing: 2) {
            HStack(spacing: GlassSpacing.s1) {
                ForEach(options) { option in
                    let isSelected = selection == option.id
                    let fg = isSelected ? colors.textOnAccent : colors.textSecondary
                    let iconColor: Color? = isSelected ? colors.textOnAccent : (branded ? nil : fg)

                    Button {
                        withAnimation(GlassMotion.quick(reduceMotion: reduceMotion)) {
                            selection = option.id
                        }
                    } label: {
                        HStack(spacing: GlassSpacing.s2) {
                            PlatformIconView(
                                source: option.id,
                                size: size == .sm ? 12 : 13,
                                branded: branded && !isSelected,
                                color: iconColor
                            )
                            Text(option.label)
                                .font((size == .sm ? GlassTypography.caption : GlassTypography.callout).weight(isSelected ? .semibold : .regular))
                                .foregroundStyle(fg)
                                .lineLimit(1)
                            if let count = option.count, (count > 0 || option.id == "all") {
                                Text("\(count)")
                                    .font(GlassTypography.caption)
                                    .monospacedDigit()
                                    .foregroundStyle(isSelected ? colors.textOnAccent.opacity(0.85) : colors.textTertiary)
                            }
                        }
                        .padding(.horizontal, size == .sm ? GlassSpacing.s4 : GlassSpacing.s5)
                        .frame(height: size.height - 4)
                        .zIndex(1)
                        .background {
                            if isSelected {
                                Capsule(style: .circular)
                                    .fill(colors.accent.opacity(0.92))
                                    .matchedGeometryEffect(id: "platform-seg-active", in: indicatorNamespace)
                                    .zIndex(0)
                            }
                        }
                        .contentShape(Capsule(style: .circular))
                    }
                    .buttonStyle(.plain)
                    .focusEffectDisabled()
                    .accessibilityAddTraits(isSelected ? .isSelected : [])
                }
            }
            .padding(GlassSpacing.s1)
            .background(colors.surfaceWell, in: Capsule(style: .circular))
            .overlay(Capsule(style: .circular).strokeBorder(colors.lineSoft, lineWidth: GlassMetrics.hairline))
        }
    }
}
