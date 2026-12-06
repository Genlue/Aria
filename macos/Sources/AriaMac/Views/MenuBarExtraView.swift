import AppKit
import SwiftUI

/// Renders the Aria foreground glyph from `AriaLogo.svg` into a crisp Retina-ready menu bar `NSImage`.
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
                : NSColor(srgbRed: 1.0, green: 0.0, blue: 0.0, alpha: 1.0)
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
        VStack(alignment: .leading, spacing: 12) {
            trackHeader

            if state.currentTrack != nil {
                progressSection
            }

            transportRow

            volumeRow

            if !quickPlaylists.isEmpty {
                Divider()
                quickPlaylistsSection
            }

            Divider()
            footerActions
        }
        .padding(14)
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
        HStack(spacing: 10) {
            if let track = state.currentTrack {
                CoverArtView(url: track.coverUrl, size: 44, cornerRadius: 8)
                VStack(alignment: .leading, spacing: 2) {
                    Text(track.name)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                    Text(track.artist)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                    if state.activeSourceLabel != nil || state.activeQualityLabel != nil {
                        HStack(spacing: 4) {
                            if let src = state.activeSourceLabel {
                                Text(src)
                                    .font(.caption2)
                                    .foregroundStyle(state.accentSwiftColor)
                            }
                            if let q = state.activeQualityLabel {
                                Text(q)
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
                Spacer(minLength: 4)
                Button {
                    state.toggleFavorite(track)
                } label: {
                    Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                        .font(.body)
                        .foregroundStyle(state.isFavorite(track) ? .pink : .secondary)
                }
                .buttonStyle(.borderless)
                .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")
            } else {
                AriaBrandMarkView(size: 40)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Aria")
                        .font(.subheadline.weight(.semibold))
                    Text("未在播放")
                        .font(.caption)
                        .foregroundStyle(.secondary)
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
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.borderless)
            .help(state.playMode.label)

            Spacer()

            HStack(spacing: 20) {
                Button {
                    state.playPrev()
                } label: {
                    Image(systemName: "backward.fill")
                        .font(.title3)
                }
                .buttonStyle(.borderless)
                .help("上一首")

                Button {
                    state.togglePlay()
                } label: {
                    if state.isLoadingStream {
                        ProgressView()
                            .controlSize(.small)
                            .frame(width: 30, height: 30)
                    } else {
                        Image(systemName: state.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                            .font(.system(size: 30))
                    }
                }
                .buttonStyle(.borderless)
                .help(state.isPlaying ? "暂停" : "播放")

                Button {
                    state.playNext()
                } label: {
                    Image(systemName: "forward.fill")
                        .font(.title3)
                }
                .buttonStyle(.borderless)
                .help("下一首")
            }

            Spacer()

            Button {
                openMainWindow(openNowPlaying: state.currentTrack != nil)
            } label: {
                Image(systemName: "arrow.up.left.and.arrow.down.right")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.borderless)
            .help("打开沉浸播放")
        }
    }

    private var volumeRow: some View {
        HStack(spacing: 8) {
            Button {
                state.toggleMute()
            } label: {
                Image(systemName: state.isMuted || state.volume == 0 ? "speaker.slash.fill" : "speaker.wave.2.fill")
                    .font(.caption)
                    .foregroundStyle(state.isMuted ? state.accentSwiftColor : .secondary)
                    .frame(width: 16)
            }
            .buttonStyle(.borderless)
            .help(state.isMuted ? "取消静音" : "静音")

            Slider(
                value: Binding(
                    get: { state.isMuted ? 0.0 : state.volume },
                    set: { state.setVolume($0) }
                ),
                in: 0...1
            )
            .controlSize(.small)

            Text("\(Int((state.isMuted ? 0 : state.volume) * 100))%")
                .font(.caption2.monospacedDigit())
                .foregroundStyle(.secondary)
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
