import GlassDesign
import SwiftUI

private struct BgEffectOption: Identifiable {
    let id: String
    let name: String
    let desc: String
}

private let bgEffectOptions: [BgEffectOption] = [
    .init(id: "fluid", name: "流体弥散", desc: "多层色彩游走融合"),
    .init(id: "aurora", name: "极光潮汐", desc: "光幕流转与呼吸"),
    .init(id: "vortex", name: "星云旋涡", desc: "封面星云双轨盘旋"),
    .init(id: "pulse", name: "声波律动", desc: "随播放节奏脉冲扩散"),
    .init(id: "prism", name: "棱镜折光", desc: "对角光影色散漂移"),
]

struct NowPlayingView: View {
    @Environment(AriaAppState.self) private var state
    var onMorphDragChanged: ((CGFloat) -> Void)? = nil
    var onMorphDragEnded: ((CGFloat, CGFloat) -> Void)? = nil

    @State private var baseVinylAngle: Double = 0
    @State private var vinylPlayStartDate: Date? = nil
    @State private var isScrubbing = false
    @State private var scrubMs: Double = 0
    @State private var showRemainingTime = true
    @State private var dismissDragY: CGFloat = 0

    // Capsule toolbar & stage toggles (parity with Windows version)
    @State private var showLyrics = true
    @State private var showSpectrum = true
    @State private var showLyricPopover = false
    @State private var showBgPopover = false
    @State private var showEqPopover = false
    @State private var showVolumePopover = false
    @State private var showQueuePopover = false

    private var displayedMs: Double {
        isScrubbing ? scrubMs : Double(state.currentMs)
    }

    private var isVinylMode: Bool {
        state.settings.npCoverMode == "vinyl"
    }

    private var hasTranslation: Bool {
        state.lyrics.contains { line in
            if let t = line.translation?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty {
                return true
            }
            return false
        }
    }

    private var normalizedBgEffect: String {
        switch state.settings.npBgEffect.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "aurora": return "aurora"
        case "vortex": return "vortex"
        case "pulse": return "pulse"
        case "prism": return "prism"
        default: return "fluid"
        }
    }

    var body: some View {
        HStack(spacing: showLyrics ? 48 : 0) {
            leftDeck
                .frame(maxWidth: showLyrics ? 420 : 480)

            if showLyrics {
                lyricsPanel
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .transition(.opacity.combined(with: .move(edge: .trailing)))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .center)
        .padding(.horizontal, 48)
        .padding(.bottom, 28)
        .animation(.spring(response: 0.36, dampingFraction: 0.86), value: showLyrics)
        .background {
            GeometryReader { geo in
                ambientBackground(size: geo.size)
                    .frame(width: geo.size.width, height: geo.size.height)
                    .clipped()
            }
            .ignoresSafeArea()
        }
        .navigationTitle("")
        .toolbar {
            ToolbarItem(placement: .navigation) {
                Button {
                    state.nowPlayingOpen = false
                } label: {
                    Image(systemName: "chevron.down")
                }
                .keyboardShortcut(.escape, modifiers: [])
                .help("收起沉浸播放 (Esc)")
            }

            ToolbarItemGroup(placement: .primaryAction) {
                Button {
                    var s = state.settings
                    s.npCoverMode = isVinylMode ? "square" : "vinyl"
                    state.saveSettings(s)
                } label: {
                    Image(systemName: "opticaldisc")
                        .foregroundStyle(isVinylMode ? state.accentSwiftColor : .primary)
                }
                .help(isVinylMode ? "切换为封面模式" : "切换为黑胶唱片模式")

                Button {
                    withAnimation(.spring(response: 0.34, dampingFraction: 0.86)) {
                        showLyrics.toggle()
                    }
                } label: {
                    Image(systemName: "quote.bubble")
                        .foregroundStyle(showLyrics ? state.accentSwiftColor : .primary)
                }
                .help(showLyrics ? "隐藏歌词（纯享封面）" : "显示逐行歌词")

                if showLyrics {
                    Button {
                        var s = state.settings
                        s.showTranslation.toggle()
                        state.saveSettings(s)
                    } label: {
                        Text("译")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(state.settings.showTranslation ? state.accentSwiftColor : .primary)
                    }
                    .help(translationTooltip)

                    Button {
                        showBgPopover = false
                        showEqPopover = false
                        showVolumePopover = false
                        showQueuePopover = false
                        showLyricPopover.toggle()
                    } label: {
                        Text("Aa")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(showLyricPopover ? state.accentSwiftColor : .primary)
                    }
                    .help("歌词排版与景深")
                    .popover(isPresented: $showLyricPopover, arrowEdge: .bottom) {
                        lyricStylePopover
                            .tint(state.accentSwiftColor)
                    }
                }

                Button {
                    showLyricPopover = false
                    showEqPopover = false
                    showVolumePopover = false
                    showQueuePopover = false
                    showBgPopover.toggle()
                } label: {
                    Image(systemName: "water.waves")
                        .foregroundStyle((state.settings.npBgFlow || showBgPopover) ? state.accentSwiftColor : .primary)
                }
                .help(state.settings.npBgFlow ? "流动背景动效（已开启）" : "流动背景动效（已关闭）")
                .popover(isPresented: $showBgPopover, arrowEdge: .bottom) {
                    bgEffectPopover
                        .tint(state.accentSwiftColor)
                }

                Button {
                    withAnimation(.easeInOut(duration: 0.22)) {
                        showSpectrum.toggle()
                    }
                } label: {
                    Image(systemName: "sparkles")
                        .foregroundStyle(showSpectrum ? state.accentSwiftColor : .primary)
                }
                .help(showSpectrum ? "隐藏频谱氛围" : "显示频谱氛围")

                Button {
                    showLyricPopover = false
                    showBgPopover = false
                    showVolumePopover = false
                    showQueuePopover = false
                    showEqPopover.toggle()
                } label: {
                    Image(systemName: "slider.horizontal.3")
                        .foregroundStyle((showEqPopover || state.eqPreset != "flat") ? state.accentSwiftColor : .primary)
                }
                .help("调音器 / 均衡器")
                .popover(isPresented: $showEqPopover, arrowEdge: .bottom) {
                    EqPopoverView()
                        .environment(state)
                        .tint(state.accentSwiftColor)
                }

                Button {
                    showLyricPopover = false
                    showBgPopover = false
                    showEqPopover = false
                    showQueuePopover = false
                    showVolumePopover.toggle()
                } label: {
                    Image(systemName: state.isMuted || state.volume == 0 ? "speaker.slash.fill" : "speaker.wave.2.fill")
                        .foregroundStyle((showVolumePopover || state.isMuted) ? state.accentSwiftColor : .primary)
                }
                .help("音量调节")
                .popover(isPresented: $showVolumePopover, arrowEdge: .bottom) {
                    volumePopover
                        .tint(state.accentSwiftColor)
                }

                Button {
                    showLyricPopover = false
                    showBgPopover = false
                    showEqPopover = false
                    showVolumePopover = false
                    showQueuePopover.toggle()
                } label: {
                    Image(systemName: "list.bullet")
                        .foregroundStyle(showQueuePopover ? state.accentSwiftColor : .primary)
                }
                .help("播放队列 (\(state.queue.count))")
                .popover(isPresented: $showQueuePopover, arrowEdge: .bottom) {
                    QueuePopoverView()
                        .environment(state)
                        .tint(state.accentSwiftColor)
                }
            }
        }
        .modifier(ImmersiveToolbarBackgroundModifier())
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .offset(y: dismissDragY)
        .opacity(max(0.55, 1.0 - dismissDragY / 700.0))
        .gesture(dismissDragGesture)
        .onAppear {
            dismissDragY = 0
            scrubMs = Double(state.currentMs)
            if state.isPlaying {
                vinylPlayStartDate = Date()
            }
        }
        .onChange(of: state.currentMs) { _, newValue in
            if !isScrubbing {
                scrubMs = Double(newValue)
            }
        }
        .onChange(of: state.currentTrack?.key) { _, _ in
            isScrubbing = false
            scrubMs = 0
        }
        .onChange(of: state.isPlaying) { _, playing in
            if playing {
                vinylPlayStartDate = Date()
            } else {
                if let start = vinylPlayStartDate {
                    let elapsed = max(0, Date().timeIntervalSince(start))
                    baseVinylAngle = (baseVinylAngle + elapsed * 12.0).truncatingRemainder(dividingBy: 360)
                }
                vinylPlayStartDate = nil
            }
        }
    }

    private var dismissDragGesture: some Gesture {
        DragGesture(minimumDistance: 12)
            .onChanged { value in
                let dy = value.translation.height
                if let onMorphDragChanged {
                    if dy > 0 && dy > abs(value.translation.width) * 1.1 {
                        onMorphDragChanged(dy)
                    }
                } else {
                    if dy > 0 && dy > abs(value.translation.width) * 1.15 {
                        dismissDragY = dy
                    } else if dismissDragY > 0 {
                        dismissDragY = max(0, dy)
                    }
                }
            }
            .onEnded { value in
                let dy = value.translation.height
                let predictedDy = value.predictedEndTranslation.height
                if let onMorphDragEnded {
                    onMorphDragEnded(dy, predictedDy)
                } else {
                    let shouldDismiss = (dy > 80 || predictedDy > 150) && dy > abs(value.translation.width) * 1.15
                    if shouldDismiss {
                        state.nowPlayingOpen = false
                        dismissDragY = 0
                    } else {
                        withAnimation(.spring(response: 0.355, dampingFraction: 0.85)) {
                            dismissDragY = 0
                        }
                    }
                }
            }
    }

    private var translationTooltip: String {
        let on = state.settings.showTranslation
        if !state.lyrics.isEmpty && !hasTranslation {
            return on ? "双语翻译已开启（当前曲目暂无译文）" : "开启双语翻译（当前曲目暂无译文）"
        }
        return on ? "隐藏双语歌词翻译" : "显示双语歌词翻译"
    }

    // MARK: - Left Deck (Artwork + Meta + Progress + Controls + Spectrum)

    private var leftDeck: some View {
        VStack(spacing: 20) {
            Spacer(minLength: 12)

            artworkView

            VStack(spacing: 6) {
                Text(state.currentTrack?.name ?? "未在播放")
                    .font(.title.bold())
                    .lineLimit(1)
                Text(state.currentTrack?.artist ?? "选择一首歌曲开始聆听")
                    .font(.title3)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)

                if let track = state.currentTrack {
                    HStack(spacing: GlassSpacing.s3) {
                        PlatformSourceBadge(
                            source: track.source,
                            branded: false,
                            highlighted: true,
                            onDark: true
                        )
                        if let q = state.activeQualityLabel {
                            Text(q)
                                .font(GlassTypography.caption.weight(.semibold))
                                .padding(.horizontal, GlassSpacing.s3)
                                .padding(.vertical, 2)
                                .background(.white.opacity(0.14), in: Capsule(style: .circular))
                        }
                    }
                    .padding(.top, GlassSpacing.s1)
                }
            }

            // Progress Slider + Clickable Duration / Remaining Time
            VStack(spacing: 6) {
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
                .disabled(state.currentTrack == nil || state.durationMs == 0)

                HStack {
                    Text(AriaFormatting.formatDuration(UInt64(max(0, displayedMs))))
                    Spacer()
                    Button {
                        showRemainingTime.toggle()
                    } label: {
                        if showRemainingTime && state.durationMs > 0 {
                            let cur = UInt64(max(0, displayedMs))
                            let rem = state.durationMs > cur ? state.durationMs - cur : 0
                            Text("-\(AriaFormatting.formatDuration(rem))")
                        } else {
                            Text(AriaFormatting.formatDuration(state.durationMs))
                        }
                    }
                    .buttonStyle(.plain)
                    .help("点击切换剩余时间 / 总时长")
                }
                .font(.caption.monospacedDigit())
                .foregroundStyle(.secondary)
            }
            .frame(maxWidth: 360)

            // Playback Controls Row (strictly circular 1:1 controls, centered with artwork/slider)
            HStack(spacing: 0) {
                HStack(spacing: 0) {
                    Button { state.cyclePlayMode() } label: {
                        Image(systemName: state.playMode.systemImage)
                            .font(.title3)
                            .foregroundStyle(.secondary)
                            .frame(width: 36, height: 36)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help(state.playMode.label)
                    Spacer(minLength: 0)
                }
                .frame(maxWidth: .infinity)

                HStack(spacing: GlassSpacing.s8) {
                    Button { state.playPrev() } label: {
                        GlassIcon(GlassGeneratedTokens.MediaIconKey.skipBack, size: 22, color: .white)
                            .frame(width: 40, height: 40)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help("上一首 (Cmd+←)")

                    Button { state.togglePlay() } label: {
                        ZStack {
                            Circle()
                                .fill(Color.white.opacity(0.96))
                            if state.isLoadingStream {
                                ProgressView()
                                    .controlSize(.regular)
                                    .tint(.black)
                            } else {
                                GlassIcon(
                                    state.isPlaying
                                        ? GlassGeneratedTokens.IconKey.pause
                                        : GlassGeneratedTokens.IconKey.play,
                                    size: 24,
                                    color: .black
                                )
                            }
                        }
                        .frame(width: 58, height: 58)
                        .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help("播放 / 暂停 (Space)")

                    Button { state.playNext() } label: {
                        GlassIcon(GlassGeneratedTokens.MediaIconKey.skipForward, size: 22, color: .white)
                            .frame(width: 40, height: 40)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help("下一首 (Cmd+→)")
                }

                HStack(spacing: GlassSpacing.s4) {
                    Spacer(minLength: 0)
                    if let track = state.currentTrack {
                        Button { state.toggleFavorite(track) } label: {
                            GlassIcon(
                                state.isFavorite(track)
                                    ? GlassGeneratedTokens.MediaIconKey.heartFilled
                                    : GlassGeneratedTokens.IconKey.heart,
                                size: 18,
                                color: state.isFavorite(track) ? .pink : .white.opacity(0.75)
                            )
                            .frame(width: 34, height: 34)
                            .contentShape(Circle())
                        }
                        .buttonStyle(.plain)
                        .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")

                        Button { state.playlistPickerTrack = track } label: {
                            GlassIcon(
                                GlassGeneratedTokens.IconKey.plusCircle,
                                size: 18,
                                color: .white.opacity(0.75)
                            )
                            .frame(width: 34, height: 34)
                            .contentShape(Circle())
                        }
                        .buttonStyle(.plain)
                        .help("添加到歌单")
                    } else {
                        GlassIcon(GlassGeneratedTokens.IconKey.heart, size: 18, color: .white.opacity(0.32))
                            .frame(width: 34, height: 34)
                        GlassIcon(GlassGeneratedTokens.IconKey.plusCircle, size: 18, color: .white.opacity(0.32))
                            .frame(width: 34, height: 34)
                    }
                }
                .frame(maxWidth: .infinity)
            }
            .frame(maxWidth: 360)

            // Soft Ambient Audio Spectrum Bar (hidden when paused/idle)
            if showSpectrum && state.isPlaying {
                AmbientSpectrumBar(isPlaying: state.isPlaying, accentColor: state.accentSwiftColor)
                    .frame(maxWidth: 300, maxHeight: 22)
                    .padding(.top, 2)
                    .transition(.opacity.combined(with: .scale(scale: 0.94)))
            }

            Spacer(minLength: 12)
        }
    }

    // MARK: - Ambient Background (5 Flowing Modes)

    @ViewBuilder
    private func ambientBackground(size: CGSize) -> some View {
        let intensity = max(0.2, min(1.8, state.settings.npBgIntensity))
        let speed = max(0.4, min(2.5, state.settings.npBgSpeed))
        let coverOpacity = min(0.85, 0.46 * intensity)
        let accentOpacity = min(0.68, 0.32 * intensity)
        let effect = normalizedBgEffect

        ZStack {
            Color.black

            if let urlStr = state.currentTrack?.coverUrl, let u = URL(string: urlStr) {
                AsyncImage(url: u) { phase in
                    if case .success(let img) = phase {
                        img.resizable()
                            .scaledToFill()
                            .frame(width: size.width, height: size.height)
                            .blur(radius: 76)
                            .scaleEffect(1.28)
                            .opacity(coverOpacity)
                    }
                }
            }

            if state.settings.npBgFlow {
                TimelineView(.animation(minimumInterval: 1.0 / 20.0, paused: !state.isPlaying)) { context in
                    let t = context.date.timeIntervalSinceReferenceDate * speed
                    ambientFlowOverlay(effect: effect, t: t, accentOpacity: accentOpacity, size: size)
                }
            } else {
                LinearGradient(
                    colors: [state.accentSwiftColor.opacity(accentOpacity), .black.opacity(0.68)],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
            }

            Color.black.opacity(0.32)
        }
    }

    @ViewBuilder
    private func ambientFlowOverlay(effect: String, t: Double, accentOpacity: Double, size: CGSize) -> some View {
        let maxDim = max(size.width, size.height)
        switch effect {
        case "aurora":
            let shift = CGFloat(sin(t * 0.22) * 0.18)
            ZStack {
                LinearGradient(
                    colors: [
                        state.accentSwiftColor.opacity(accentOpacity * 0.9),
                        Color.cyan.opacity(accentOpacity * 0.45),
                        Color.purple.opacity(accentOpacity * 0.55),
                        .clear
                    ],
                    startPoint: UnitPoint(x: 0.1 + shift, y: 0.0),
                    endPoint: UnitPoint(x: 0.9 - shift, y: 0.85)
                )
                RadialGradient(
                    colors: [Color.teal.opacity(accentOpacity * 0.45), .clear],
                    center: UnitPoint(x: 0.5 - shift, y: 0.22),
                    startRadius: 20,
                    endRadius: maxDim * 0.55
                )
            }

        case "vortex":
            let angle = t * 14.0
            ZStack {
                AngularGradient(
                    colors: [
                        state.accentSwiftColor.opacity(accentOpacity * 0.85),
                        .clear,
                        state.accentSwiftColor.opacity(accentOpacity * 0.5),
                        .clear,
                        state.accentSwiftColor.opacity(accentOpacity * 0.85)
                    ],
                    center: .center,
                    angle: .degrees(angle)
                )
                .blur(radius: 60)
                RadialGradient(
                    colors: [state.accentSwiftColor.opacity(accentOpacity * 0.45), .clear],
                    center: .center,
                    startRadius: 40,
                    endRadius: maxDim * 0.5
                )
            }

        case "pulse":
            let beat = 0.5 + 0.5 * sin(t * 2.2)
            let radius = maxDim * CGFloat(0.28 + 0.22 * beat)
            ZStack {
                RadialGradient(
                    colors: [state.accentSwiftColor.opacity(accentOpacity * (0.55 + 0.45 * beat)), .clear],
                    center: UnitPoint(x: 0.34, y: 0.5),
                    startRadius: 16,
                    endRadius: radius
                )
                RadialGradient(
                    colors: [Color.indigo.opacity(accentOpacity * (0.4 + 0.35 * (1 - beat))), .clear],
                    center: UnitPoint(x: 0.72, y: 0.48),
                    startRadius: 24,
                    endRadius: maxDim * 0.48
                )
            }

        case "prism":
            let drift = CGFloat(sin(t * 0.26) * 0.16)
            ZStack {
                LinearGradient(
                    colors: [
                        Color.pink.opacity(accentOpacity * 0.5),
                        state.accentSwiftColor.opacity(accentOpacity * 0.75),
                        Color.cyan.opacity(accentOpacity * 0.45),
                        .clear
                    ],
                    startPoint: UnitPoint(x: 0.0, y: 0.2 + drift),
                    endPoint: UnitPoint(x: 1.0, y: 0.8 - drift)
                )
                RadialGradient(
                    colors: [Color.white.opacity(accentOpacity * 0.18), .clear],
                    center: UnitPoint(x: 0.5 + drift, y: 0.5 - drift),
                    startRadius: 10,
                    endRadius: maxDim * 0.45
                )
            }

        default: // "fluid"
            let dx1 = CGFloat(sin(t * 0.25) * 0.14)
            let dy1 = CGFloat(cos(t * 0.19) * 0.12)
            let dx2 = CGFloat(cos(t * 0.21) * 0.14)
            let dy2 = CGFloat(sin(t * 0.27) * 0.12)
            ZStack {
                RadialGradient(
                    colors: [state.accentSwiftColor.opacity(accentOpacity), .clear],
                    center: UnitPoint(x: 0.28 + dx1, y: 0.28 + dy1),
                    startRadius: 20,
                    endRadius: maxDim * 0.48
                )
                RadialGradient(
                    colors: [state.accentSwiftColor.opacity(accentOpacity * 0.65), .clear],
                    center: UnitPoint(x: 0.72 + dx2, y: 0.72 + dy2),
                    startRadius: 30,
                    endRadius: maxDim * 0.52
                )
            }
        }
    }

    // MARK: - Artwork

    @ViewBuilder
    private var artworkView: some View {
        if isVinylMode {
            TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: !state.isPlaying)) { context in
                let extra: Double = {
                    guard state.isPlaying, let start = vinylPlayStartDate else { return 0 }
                    return max(0, context.date.timeIntervalSince(start)) * 12.0
                }()
                let angle = (baseVinylAngle + extra).truncatingRemainder(dividingBy: 360)

                ZStack {
                    Circle()
                        .fill(
                            RadialGradient(
                                colors: [.black, Color(white: 0.16), .black],
                                center: .center,
                                startRadius: 30,
                                endRadius: 165
                            )
                        )
                        .frame(width: 304, height: 304)
                        .overlay(
                            Circle()
                                .strokeBorder(.white.opacity(0.10), lineWidth: 1)
                        )
                        .shadow(color: .black.opacity(0.55), radius: 24, y: 12)

                    CoverArtView(url: state.currentTrack?.coverUrl, size: 192, isCircular: true)
                }
                .rotationEffect(.degrees(angle))
            }
        } else {
            CoverArtView(url: state.currentTrack?.coverUrl, size: 296, cornerRadius: GlassGeneratedTokens.Radii.lg)
                .shadow(color: .black.opacity(0.42), radius: 26, y: 12)
        }
    }

    // MARK: - Lyrics Panel

    private var lyricHAlignment: HorizontalAlignment {
        switch state.settings.lyricAlign {
        case "center": return .center
        case "right": return .trailing
        default: return .leading
        }
    }

    private var lyricTextAlignment: TextAlignment {
        switch state.settings.lyricAlign {
        case "center": return .center
        case "right": return .trailing
        default: return .leading
        }
    }

    private var lyricFrameAlignment: Alignment {
        switch state.settings.lyricAlign {
        case "center": return .center
        case "right": return .trailing
        default: return .leading
        }
    }

    private var lyricScaleAnchor: UnitPoint {
        switch state.settings.lyricAlign {
        case "center": return .center
        case "right": return .trailing
        default: return .leading
        }
    }

    private var lyricScrollAnchor: UnitPoint {
        let y = min(0.75, max(0.18, 0.44 + state.settings.lyricAnchorOffset))
        return UnitPoint(x: 0.5, y: y)
    }

    private var inactiveLyricOpacity: Double {
        let dim = max(0.0, min(1.5, state.settings.lyricDimStrength))
        return max(0.16, 0.72 - dim * 0.34)
    }

    private func blurRadiusForLine(at idx: Int) -> CGFloat {
        let strength = max(0.0, state.settings.lyricBlurStrength)
        guard strength > 0, let activeIdx = state.activeLyricIndex else { return 0 }
        let dist = abs(idx - activeIdx)
        if dist == 0 { return 0 }
        return CGFloat(min(4.0, Double(dist) * 0.6) * strength)
    }

    @ViewBuilder
    private var lyricsPanel: some View {
        if state.lyrics.isEmpty {
            VStack(spacing: 10) {
                Image(systemName: "text.quote")
                    .font(.system(size: 32))
                    .foregroundStyle(.secondary)
                Text("暂无歌词 · 纯享音乐时光")
                    .font(.title3.weight(.medium))
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            ScrollViewReader { proxy in
                ScrollView(showsIndicators: false) {
                    LazyVStack(alignment: lyricHAlignment, spacing: min(44, max(8, state.settings.lyricLineGap))) {
                        Spacer().frame(height: 140)

                        ForEach(Array(state.lyrics.enumerated()), id: \.offset) { idx, line in
                            let isActive = state.activeLyricIndex == idx
                            let blurRadius = blurRadiusForLine(at: idx)
                            let activeScale = max(1.0, min(1.36, state.settings.lyricActiveScale))

                            VStack(alignment: lyricHAlignment, spacing: 5) {
                                Text(line.text)
                                    .font(.system(
                                        size: min(40, max(16, state.settings.lyricFontSize)),
                                        weight: isActive ? .bold : .medium
                                    ))
                                    .foregroundStyle(isActive ? .white : .white.opacity(inactiveLyricOpacity))
                                    .multilineTextAlignment(lyricTextAlignment)

                                if state.settings.showTranslation,
                                   let trans = line.translation,
                                   !trans.isEmpty {
                                    Text(trans)
                                        .font(.system(size: max(13, min(40, max(16, state.settings.lyricFontSize)) * 0.62)))
                                        .foregroundStyle(
                                            isActive
                                                ? .white.opacity(0.84)
                                                : .white.opacity(max(0.14, inactiveLyricOpacity * 0.78))
                                        )
                                        .multilineTextAlignment(lyricTextAlignment)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: lyricFrameAlignment)
                            .scaleEffect(isActive ? activeScale : 1.0, anchor: lyricScaleAnchor)
                            .blur(radius: blurRadius)
                            .id(idx)
                            .contentShape(Rectangle())
                            .onTapGesture { state.seek(ms: line.timeMs) }
                            .animation(.easeOut(duration: 0.22), value: state.activeLyricIndex)
                        }

                        Spacer().frame(height: 200)
                    }
                    .padding(.horizontal, 24)
                }
                .mask(
                    LinearGradient(
                        stops: [
                            .init(color: .clear, location: 0.0),
                            .init(color: .black, location: 0.10),
                            .init(color: .black, location: 0.88),
                            .init(color: .clear, location: 1.0),
                        ],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                )
                .onChange(of: state.activeLyricIndex) { _, newIdx in
                    if let newIdx {
                        withAnimation(.easeInOut(duration: 0.35)) {
                            proxy.scrollTo(newIdx, anchor: lyricScrollAnchor)
                        }
                    }
                }
                .onChange(of: state.settings.lyricAnchorOffset) { _, _ in
                    if let idx = state.activeLyricIndex {
                        withAnimation(.easeInOut(duration: 0.25)) {
                            proxy.scrollTo(idx, anchor: lyricScrollAnchor)
                        }
                    }
                }
            }
        }
    }

    // MARK: - Popovers (Parity with Windows Capsule Popovers)

    private var lyricStylePopover: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("歌词排版与景深")
                    .font(.headline)
                Spacer()
                Button("恢复默认") {
                    let defaults = AppSettings()
                    var s = state.settings
                    s.lyricFontSize = defaults.lyricFontSize
                    s.lyricLineGap = defaults.lyricLineGap
                    s.lyricBlurStrength = defaults.lyricBlurStrength
                    s.lyricAlign = defaults.lyricAlign
                    s.lyricAnchorOffset = defaults.lyricAnchorOffset
                    s.lyricActiveScale = defaults.lyricActiveScale
                    s.lyricDimStrength = defaults.lyricDimStrength
                    state.saveSettings(s)
                }
                .buttonStyle(.borderless)
                .font(.caption)
                .foregroundStyle(.secondary)
            }

            popoverSliderRow(
                title: "歌词字号",
                valueText: "\(Int(state.settings.lyricFontSize)) pt",
                value: Binding(
                    get: { state.settings.lyricFontSize },
                    set: { var s = state.settings; s.lyricFontSize = $0; state.saveSettings(s) }
                ),
                range: 16...40,
                step: 1
            )

            popoverSliderRow(
                title: "行间距",
                valueText: "\(Int(state.settings.lyricLineGap)) pt",
                value: Binding(
                    get: { state.settings.lyricLineGap },
                    set: { var s = state.settings; s.lyricLineGap = $0; state.saveSettings(s) }
                ),
                range: 8...44,
                step: 2
            )

            popoverSliderRow(
                title: "当前行放大",
                valueText: state.settings.lyricActiveScale <= 1.005 ? "关闭 (1.00×)" : String(format: "%.2f×", state.settings.lyricActiveScale),
                value: Binding(
                    get: { state.settings.lyricActiveScale },
                    set: { var s = state.settings; s.lyricActiveScale = $0; state.saveSettings(s) }
                ),
                range: 1.0...1.36,
                step: 0.02
            )

            popoverSliderRow(
                title: "非当前行压暗",
                valueText: state.settings.lyricDimStrength <= 0.01 ? "关闭" : "\(Int(state.settings.lyricDimStrength * 100))%",
                value: Binding(
                    get: { state.settings.lyricDimStrength },
                    set: { var s = state.settings; s.lyricDimStrength = $0; state.saveSettings(s) }
                ),
                range: 0.0...1.5,
                step: 0.05
            )

            popoverSliderRow(
                title: "远景柔焦",
                valueText: state.settings.lyricBlurStrength <= 0.01 ? "关闭" : "\(Int(state.settings.lyricBlurStrength * 100))%",
                value: Binding(
                    get: { state.settings.lyricBlurStrength },
                    set: { var s = state.settings; s.lyricBlurStrength = $0; state.saveSettings(s) }
                ),
                range: 0.0...1.5,
                step: 0.05
            )

            popoverSliderRow(
                title: "当前行高度",
                valueText: {
                    let off = state.settings.lyricAnchorOffset
                    if abs(off) < 0.005 { return "封面中心" }
                    return off < 0 ? "偏高 -\(Int(abs(off) * 100))%" : "偏低 +\(Int(off * 100))%"
                }(),
                value: Binding(
                    get: { state.settings.lyricAnchorOffset },
                    set: { var s = state.settings; s.lyricAnchorOffset = $0; state.saveSettings(s) }
                ),
                range: -0.20...0.30,
                step: 0.02
            )

            Divider()

            HStack {
                Text("对齐方式")
                    .font(GlassTypography.subheadline)
                Spacer()
                GlassSegmented(
                    options: [
                        GlassSegmentedOption(id: "left", label: "左对齐"),
                        GlassSegmentedOption(id: "center", label: "居中"),
                    ],
                    selection: Binding(
                        get: { state.settings.lyricAlign == "center" ? "center" : "left" },
                        set: { var s = state.settings; s.lyricAlign = $0; state.saveSettings(s) }
                    ),
                    size: .sm
                )
            }

            Toggle("显示双语翻译", isOn: Binding(
                get: { state.settings.showTranslation },
                set: { var s = state.settings; s.showTranslation = $0; state.saveSettings(s) }
            ))
            .font(.subheadline)
        }
        .padding(16)
        .frame(width: 300)
    }

    private var bgEffectPopover: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("流动背景动效")
                    .font(.headline)
                Spacer()
                Button("默认流光") {
                    let defaults = AppSettings()
                    var s = state.settings
                    s.npBgFlow = true
                    s.npBgEffect = defaults.npBgEffect
                    s.npBgIntensity = defaults.npBgIntensity
                    s.npBgSpeed = defaults.npBgSpeed
                    state.saveSettings(s)
                }
                .buttonStyle(.borderless)
                .font(.caption)
                .foregroundStyle(.secondary)
            }

            Toggle("流动模式（随播放持续流动）", isOn: Binding(
                get: { state.settings.npBgFlow },
                set: { var s = state.settings; s.npBgFlow = $0; state.saveSettings(s) }
            ))
            .font(.subheadline)

            LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)], spacing: 8) {
                ForEach(bgEffectOptions) { opt in
                    let isSelected = state.settings.npBgFlow && normalizedBgEffect == opt.id
                    Button {
                        var s = state.settings
                        s.npBgFlow = true
                        s.npBgEffect = opt.id
                        state.saveSettings(s)
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(opt.name)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(isSelected ? state.accentSwiftColor : .primary)
                            Text(opt.desc)
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, GlassSpacing.s5)
                        .padding(.vertical, GlassSpacing.s4)
                        .background(
                            RoundedRectangle(cornerRadius: GlassGeneratedTokens.Radii.xs, style: .continuous)
                                .fill(isSelected ? state.accentSwiftColor.opacity(0.18) : Color.primary.opacity(0.06))
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: GlassGeneratedTokens.Radii.xs, style: .continuous)
                                .strokeBorder(isSelected ? state.accentSwiftColor.opacity(0.55) : Color.primary.opacity(0.08), lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }

            popoverSliderRow(
                title: "动效强度",
                valueText: "\(Int(state.settings.npBgIntensity * 100))%",
                value: Binding(
                    get: { state.settings.npBgIntensity },
                    set: { var s = state.settings; s.npBgIntensity = $0; state.saveSettings(s) }
                ),
                range: 0.2...1.8,
                step: 0.05
            )

            popoverSliderRow(
                title: "流动速度",
                valueText: String(format: "%.1f×", state.settings.npBgSpeed),
                value: Binding(
                    get: { state.settings.npBgSpeed },
                    set: { var s = state.settings; s.npBgSpeed = $0; state.saveSettings(s) }
                ),
                range: 0.4...2.5,
                step: 0.1
            )
        }
        .padding(16)
        .frame(width: 310)
    }

    private var volumePopover: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("音量")
                    .font(.headline)
                Spacer()
                Button(state.isMuted ? "取消静音" : "静音") {
                    state.toggleMute()
                }
                .buttonStyle(.borderless)
                .font(.caption)
            }
            HStack(spacing: GlassSpacing.s4) {
                GlassIcon(
                    state.isMuted || state.volume == 0
                        ? GlassGeneratedTokens.IconKey.volumeX
                        : GlassGeneratedTokens.IconKey.volume2,
                    size: 14,
                    color: .secondary
                )
                GlassSlider(
                    value: Binding(
                        get: { state.isMuted ? 0 : state.volume },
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
                    .foregroundStyle(.secondary)
                    .frame(width: 36, alignment: .trailing)
            }
        }
        .padding(14)
        .frame(width: 240)
    }

    private func popoverSliderRow(
        title: String,
        valueText: String,
        value: Binding<Double>,
        range: ClosedRange<Double>,
        step: Double
    ) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack {
                Text(title)
                    .font(.subheadline)
                Spacer()
                Text(valueText)
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
            }
            Slider(value: value, in: range, step: step)
                .controlSize(.small)
        }
    }
}

// MARK: - Native SwiftUI Transparent Toolbar Background

private struct ImmersiveToolbarBackgroundModifier: ViewModifier {
    func body(content: Content) -> some View {
        if #available(macOS 15.0, *) {
            content.toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        } else {
            content.toolbarBackground(.hidden, for: .windowToolbar)
        }
    }
}

// MARK: - Soft Ambient Spectrum Bar

private struct AmbientSpectrumBar: View {
    let isPlaying: Bool
    let accentColor: Color
    private let barCount = 24

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 24.0, paused: !isPlaying)) { context in
            let t = context.date.timeIntervalSinceReferenceDate
            HStack(alignment: .center, spacing: 4) {
                ForEach(0..<barCount, id: \.self) { i in
                    let norm = barLevel(index: i, time: t)
                    Capsule()
                        .fill(
                            LinearGradient(
                                colors: [.white.opacity(0.85), accentColor.opacity(0.75)],
                                startPoint: .top,
                                endPoint: .bottom
                            )
                        )
                        .frame(width: 3.5, height: max(3, norm * 20))
                        .opacity(isPlaying ? 0.78 : 0.28)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func barLevel(index: Int, time: Double) -> CGFloat {
        guard isPlaying else { return 0.16 }
        let centerDist = abs(Double(index) - Double(barCount - 1) / 2.0) / (Double(barCount) / 2.0)
        let envelope = max(0.22, 1.0 - centerDist * 0.68)
        let wave1 = sin(time * 4.2 + Double(index) * 0.65)
        let wave2 = cos(time * 6.7 - Double(index) * 0.92)
        let combined = 0.5 + 0.3 * wave1 + 0.2 * wave2
        return CGFloat(max(0.14, min(1.0, combined * envelope)))
    }
}
