import AppKit
import GlassDesign
import SwiftUI

/// Renders the Aria foreground glyph into a crisp Retina-ready menu bar `NSImage`.
@MainActor
enum AriaMenuBarIcon {
    private static let templateImage: NSImage = makeStatusImage(size: 18, template: true)
    private static let brandImage: NSImage = makeStatusImage(size: 18, template: false)

    static func statusImage(template: Bool) -> NSImage {
        template ? templateImage : brandImage
    }

    static func makeStatusImage(size: CGFloat = 18, template: Bool) -> NSImage {
        let img = NSImage(size: NSSize(width: size, height: size), flipped: true) { rect in
            let scale = min(rect.width, rect.height) / 300.0
            let shiftX = 6.0
            let strokeW = 24.0 * scale
            let color: NSColor = template
                ? .labelColor
                : NSColor(srgbRed: 0.96, green: 0.16, blue: 0.16, alpha: 1.0)
            color.setStroke()
            color.setFill()

            func pt(_ x: Double, _ y: Double) -> NSPoint {
                NSPoint(x: (x + shiftX) * scale, y: y * scale)
            }

            let dotR = 12.0 * scale
            let dotCenter = pt(46.0, 150.0)
            let dotRect = NSRect(
                x: dotCenter.x - dotR,
                y: dotCenter.y - dotR,
                width: dotR * 2,
                height: dotR * 2
            )
            NSBezierPath(ovalIn: dotRect).fill()

            let path = NSBezierPath()
            path.lineWidth = strokeW
            path.lineCapStyle = .round
            path.lineJoinStyle = .round
            path.move(to: pt(80.0, 126.0))
            path.line(to: pt(80.0, 174.0))
            path.move(to: pt(114.0, 92.0))
            path.line(to: pt(114.0, 208.0))
            path.move(to: pt(178.0, 214.0))
            path.line(to: pt(148.0, 244.0))
            path.line(to: pt(148.0, 56.0))
            path.line(to: pt(242.0, 150.0))
            path.line(to: pt(216.0, 176.0))
            path.move(to: pt(148.0, 162.0))
            path.line(to: pt(201.0, 109.0))
            path.stroke()
            return true
        }
        img.isTemplate = template
        return img
    }
}

struct MenuBarLabelView: View {
    @Environment(AriaAppState.self) private var state

    var body: some View {
        let useTemplate = state.settings.menuBarIconStyle != "brand"
        HStack(spacing: 4) {
            Image(nsImage: AriaMenuBarIcon.statusImage(template: useTemplate))
                .renderingMode(useTemplate ? .template : .original)
            if state.settings.menuBarShowTitle, let track = state.currentTrack {
                Text(track.name)
                    .lineLimit(1)
            }
        }
    }
}

struct MenuBarExtraView: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.glassTheme) private var theme
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismiss) private var dismiss

    @State private var isScrubbing = false
    @State private var scrubMs: Double = 0

    private var displayedMs: Double {
        isScrubbing ? scrubMs : Double(state.currentMs)
    }

    private var quickPlaylists: [UserPlaylist] {
        state.playlists.filter(\.pinned)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: GlassSpacing.s6) {
            trackHeader

            if state.currentTrack != nil {
                progressSection
            }

            transportRow

            volumeRow

            if !quickPlaylists.isEmpty {
                GlassDivider()
                quickPlaylistsSection
            }

            GlassDivider()
            footerActions
        }
        .padding(GlassSpacing.s7)
        .frame(width: 312)
        .onAppear {
            scrubMs = Double(state.currentMs)
        }
        .onChange(of: state.currentMs) { _, newValue in
            if !isScrubbing {
                scrubMs = Double(newValue)
            }
        }
    }

    private var trackHeader: some View {
        HStack(spacing: GlassSpacing.s5) {
            if let track = state.currentTrack {
                CoverArtView(url: track.coverUrl, size: 44, cornerRadius: theme.radii.xs)
                VStack(alignment: .leading, spacing: GlassSpacing.s1) {
                    Text(track.name)
                        .font(GlassTypography.subheadline.weight(.semibold))
                        .foregroundStyle(theme.colors.textPrimary)
                        .lineLimit(1)
                    Text(track.artist)
                        .font(GlassTypography.caption)
                        .foregroundStyle(theme.colors.textSecondary)
                        .lineLimit(1)
                    HStack(spacing: GlassSpacing.s2) {
                        PlatformSourceBadge(source: track.source, branded: true, highlighted: true)
                        if let q = state.activeQualityLabel {
                            GlassBadge(q, variant: .default)
                        }
                    }
                }
                Spacer(minLength: GlassSpacing.s2)
                Button {
                    state.toggleFavorite(track)
                } label: {
                    GlassIcon(
                        state.isFavorite(track)
                            ? GlassGeneratedTokens.MediaIconKey.heartFilled
                            : GlassGeneratedTokens.IconKey.heart,
                        size: 14,
                        color: state.isFavorite(track) ? .pink : theme.colors.textSecondary
                    )
                    .frame(width: 28, height: 28)
                    .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")
            } else {
                AriaBrandMarkView(size: 40)
                VStack(alignment: .leading, spacing: GlassSpacing.s1) {
                    Text("Aria")
                        .font(GlassTypography.subheadline.weight(.semibold))
                        .foregroundStyle(theme.colors.textPrimary)
                    Text("未在播放")
                        .font(GlassTypography.caption)
                        .foregroundStyle(theme.colors.textSecondary)
                }
                Spacer(minLength: 0)
            }
        }
    }

    private var progressSection: some View {
        VStack(spacing: 4) {
            Slider(
                value: Binding(
                    get: { displayedMs },
                    set: { scrubMs = $0 }
                ),
                in: 0...Double(max(state.durationMs, 1)),
                onEditingChanged: { editing in
                    isScrubbing = editing
                    if !editing {
                        state.seek(ms: UInt64(max(0, scrubMs)))
                    }
                }
            )
            .controlSize(.small)
            .disabled(state.durationMs == 0)

            HStack {
                Text(AriaFormatting.formatDuration(UInt64(max(0, displayedMs))))
                Spacer()
                Text(AriaFormatting.formatDuration(state.durationMs))
            }
            .font(.caption2.monospacedDigit())
            .foregroundStyle(.secondary)
        }
    }

    private var transportRow: some View {
        HStack(spacing: 0) {
            Button {
                state.cyclePlayMode()
            } label: {
                Image(systemName: state.playMode.systemImage)
                    .font(.callout)
                    .foregroundStyle(theme.colors.textSecondary)
                    .frame(width: 28, height: 28)
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .help(state.playMode.label)

            Spacer()

            HStack(spacing: GlassSpacing.s7) {
                Button {
                    state.playPrev()
                } label: {
                    GlassIcon(GlassGeneratedTokens.MediaIconKey.skipBack, size: 15, color: theme.colors.textPrimary)
                        .frame(width: 28, height: 28)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help("上一首")

                Button {
                    state.togglePlay()
                } label: {
                    ZStack {
                        Circle()
                            .fill(theme.colors.accent)
                        if state.isLoadingStream {
                            GlassSpinner(size: 14)
                        } else {
                            GlassIcon(
                                state.isPlaying
                                    ? GlassGeneratedTokens.IconKey.pause
                                    : GlassGeneratedTokens.IconKey.play,
                                size: 15,
                                color: theme.colors.textOnAccent
                            )
                        }
                    }
                    .frame(width: 34, height: 34)
                    .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help(state.isPlaying ? "暂停" : "播放")

                Button {
                    state.playNext()
                } label: {
                    GlassIcon(GlassGeneratedTokens.MediaIconKey.skipForward, size: 15, color: theme.colors.textPrimary)
                        .frame(width: 28, height: 28)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help("下一首")
            }

            Spacer()

            Button {
                openMainWindow(openNowPlaying: state.currentTrack != nil)
            } label: {
                GlassIcon(GlassGeneratedTokens.IconKey.maximize, size: 13, color: theme.colors.textSecondary)
                    .frame(width: 28, height: 28)
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .help("打开沉浸播放")
        }
    }

    private var volumeRow: some View {
        HStack(spacing: GlassSpacing.s4) {
            Button {
                state.toggleMute()
            } label: {
                GlassIcon(
                    state.isMuted || state.volume == 0
                        ? GlassGeneratedTokens.IconKey.volumeX
                        : GlassGeneratedTokens.IconKey.volume2,
                    size: 13,
                    color: state.isMuted ? theme.colors.accent : theme.colors.textSecondary
                )
                .frame(width: 22, height: 22)
                .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .help(state.isMuted ? "取消静音" : "静音")

            GlassSlider(
                value: Binding(
                    get: { state.isMuted ? 0.0 : state.volume },
                    set: { state.setVolume($0) }
                ),
                min: 0,
                max: 1,
                step: 0.02,
                label: "音量"
            )

            Text("\(Int((state.isMuted ? 0 : state.volume) * 100))%")
                .font(GlassTypography.caption)
                .monospacedDigit()
                .foregroundStyle(theme.colors.textSecondary)
                .frame(width: 34, alignment: .trailing)
        }
    }

    private var quickPlaylistsSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("快捷歌单")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)

            ForEach(quickPlaylists.prefix(4)) { pl in
                HStack(spacing: 8) {
                    Button {
                        openMainWindow(openNowPlaying: false)
                        state.navigateTo(.playlists, playlistId: pl.id)
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: "pin.fill")
                                .font(.caption2)
                                .foregroundStyle(state.accentSwiftColor)
                            Text(pl.name)
                                .font(.caption)
                                .lineLimit(1)
                            Spacer(minLength: 4)
                            Text("\(pl.tracks.count) 首")
                                .font(.caption2.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)

                    Button {
                        state.playTracks(pl.tracks, startAt: 0)
                    } label: {
                        Image(systemName: "play.fill")
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.borderless)
                    .disabled(pl.tracks.isEmpty)
                    .help("播放「\(pl.name)」")
                }
            }
        }
    }

    private var footerActions: some View {
        HStack {
            Button("打开主窗口") {
                openMainWindow(openNowPlaying: false)
            }
            .buttonStyle(.borderless)
            .font(.callout)

            Spacer()

            Button("设置…") {
                openMainWindow(openNowPlaying: false)
                state.navigateTo(.settings)
            }
            .buttonStyle(.borderless)
            .font(.callout)

            Text("·")
                .foregroundStyle(.tertiary)

            Button("退出") {
                NSApplication.shared.terminate(nil)
            }
            .buttonStyle(.borderless)
            .font(.callout)
            .foregroundStyle(.secondary)
        }
    }

    private func openMainWindow(openNowPlaying: Bool) {
        dismiss()
        if openNowPlaying {
            state.nowPlayingOpen = true
        } else {
            state.nowPlayingOpen = false
        }
        openWindow(id: "main")
        for win in NSApp.windows where win.canBecomeMain {
            if win.isMiniaturized {
                win.deminiaturize(nil)
            }
            win.makeKeyAndOrderFront(nil)
        }
        NSApp.activate(ignoringOtherApps: true)
    }
}
