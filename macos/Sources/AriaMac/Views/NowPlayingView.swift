import SwiftUI

struct NowPlayingView: View {
    @Environment(AriaAppState.self) private var state

    @State private var baseVinylAngle: Double = 0
    @State private var vinylPlayStartDate: Date? = nil
    @State private var isScrubbing = false
    @State private var scrubMs: Double = 0
    @State private var showRemainingTime = false
    @State private var showAppearancePopover = false
    @State private var showQueuePopover = false
    @State private var showVolumePopover = false

    private var displayedMs: Double {
        isScrubbing ? scrubMs : Double(state.currentMs)
    }

    var body: some View {
        ZStack {
            ambientBackground

            VStack(spacing: 0) {
                topBar

                HStack(spacing: 48) {
                    // Left: Artwork + Track Meta + Seek + Playback Controls
                    VStack(spacing: 22) {
                        Spacer()

                        artworkView

                        VStack(spacing: 6) {
                            Text(state.currentTrack?.name ?? "未在播放")
                                .font(.title.bold())
                                .lineLimit(1)
                            Text(state.currentTrack?.artist ?? "选择一首歌曲开始聆听")
                                .font(.title3)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)

                            if state.currentTrack != nil,
                               (state.activeSourceLabel != nil || state.activeQualityLabel != nil) {
                                HStack(spacing: 6) {
                                    if let src = state.activeSourceLabel {
                                        Text(src)
                                            .font(.caption2.weight(.medium))
                                            .padding(.horizontal, 7)
                                            .padding(.vertical, 2)
                                            .background(state.accentSwiftColor.opacity(0.24), in: Capsule())
                                    }
                                    if let q = state.activeQualityLabel {
                                        Text(q)
                                            .font(.caption2.weight(.semibold))
                                            .padding(.horizontal, 7)
                                            .padding(.vertical, 2)
                                            .background(.white.opacity(0.12), in: Capsule())
                                    }
                                }
                                .padding(.top, 2)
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
                                    if showRemainingTime {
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

                        // Playback Controls Row
                        HStack(spacing: 24) {
                            Button { state.cyclePlayMode() } label: {
                                Image(systemName: state.playMode.systemImage)
                                    .font(.title3)
                                    .foregroundStyle(.secondary)
                            }
                            .buttonStyle(.borderless)
                            .help(state.playMode.label)

                            Button { state.playPrev() } label: {
                                Image(systemName: "backward.fill")
                                    .font(.title)
                            }
                            .buttonStyle(.borderless)
                            .help("上一首 (Cmd+←)")

                            Button { state.togglePlay() } label: {
                                Group {
                                    if state.isLoadingStream {
                                        ProgressView()
                                            .controlSize(.regular)
                                    } else {
                                        Image(systemName: state.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                                            .font(.system(size: 56))
                                    }
                                }
                                .frame(width: 60, height: 60)
                            }
                            .buttonStyle(.borderless)
                            .help("播放 / 暂停 (Space)")

                            Button { state.playNext() } label: {
                                Image(systemName: "forward.fill")
                                    .font(.title)
                            }
                            .buttonStyle(.borderless)
                            .help("下一首 (Cmd+→)")

                            HStack(spacing: 14) {
                                if let track = state.currentTrack {
                                    Button { state.toggleFavorite(track) } label: {
                                        Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                                            .font(.title3)
                                            .foregroundStyle(state.isFavorite(track) ? .pink : .secondary)
                                    }
                                    .buttonStyle(.borderless)
                                    .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")

                                    Button { state.playlistPickerTrack = track } label: {
                                        Image(systemName: "plus.circle")
                                            .font(.title3)
                                            .foregroundStyle(.secondary)
                                    }
                                    .buttonStyle(.borderless)
                                    .help("添加到歌单")
                                } else {
                                    Image(systemName: "heart")
                                        .font(.title3)
                                        .foregroundStyle(.tertiary)
                                    Image(systemName: "plus.circle")
                                        .font(.title3)
                                        .foregroundStyle(.tertiary)
                                }
                            }
                        }

                        Spacer()
                    }
                    .frame(maxWidth: 420)

                    // Right: Synced Lyrics
                    lyricsPanel
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                .padding(.horizontal, 48)
                .padding(.bottom, 32)
            }
        }
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .onAppear {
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

    // MARK: - Top Bar

    private var topBar: some View {
        HStack(spacing: 12) {
            Button {
                state.nowPlayingOpen = false
            } label: {
                Image(systemName: "chevron.down")
                    .font(.title3.weight(.semibold))
                    .padding(8)
                    .background(.white.opacity(0.08), in: Circle())
            }
            .buttonStyle(.borderless)
            .help("收起 (Esc)")

            Spacer()

            HStack(spacing: 10) {
                Button {
                    showAppearancePopover.toggle()
                } label: {
                    Label("歌词与视觉", systemImage: "slider.horizontal.3")
                }
                .buttonStyle(.bordered)
                .popover(isPresented: $showAppearancePopover) {
                    appearancePopover
                }

                Button {
                    var s = state.settings
                    s.npCoverMode = s.npCoverMode == "vinyl" ? "square" : "vinyl"
                    state.saveSettings(s)
                } label: {
                    Label(
                        state.settings.npCoverMode == "vinyl" ? "方形封面" : "黑胶模式",
                        systemImage: state.settings.npCoverMode == "vinyl" ? "square" : "record.circle"
                    )
                }
                .buttonStyle(.bordered)

                Button {
                    showVolumePopover.toggle()
                } label: {
                    Image(systemName: state.isMuted || state.volume == 0 ? "speaker.slash.fill" : "speaker.wave.2.fill")
                }
                .buttonStyle(.bordered)
                .help("音量调节")
                .popover(isPresented: $showVolumePopover) {
                    volumePopover
                }

                Button {
                    showQueuePopover.toggle()
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: "list.bullet")
                        if !state.queue.isEmpty {
                            Text("\(state.queue.count)")
                                .font(.caption.monospacedDigit())
                        }
                    }
                }
                .buttonStyle(.bordered)
                .help("播放队列")
                .popover(isPresented: $showQueuePopover) {
                    QueuePopoverView().environment(state)
                }
            }
        }
        .padding(.horizontal, 28)
        .padding(.top, 36)
        .padding(.bottom, 8)
    }

    // MARK: - Ambient Background

    @ViewBuilder
    private var ambientBackground: some View {
        let intensity = max(0.2, min(1.5, state.settings.npBgIntensity))
        let coverOpacity = min(0.85, 0.48 * intensity)
        let accentOpacity = min(0.65, 0.30 * intensity)

        ZStack {
            Color.black

            if let urlStr = state.currentTrack?.coverUrl, let u = URL(string: urlStr) {
                AsyncImage(url: u) { phase in
                    if case .success(let img) = phase {
                        img.resizable()
                            .scaledToFill()
                            .blur(radius: 76)
                            .scaleEffect(1.28)
                            .opacity(coverOpacity)
                    }
                }
            }

            if state.settings.npBgFlow {
                TimelineView(.animation(minimumInterval: 1.0 / 15.0, paused: !state.isPlaying)) { context in
                    let t = context.date.timeIntervalSinceReferenceDate * max(0.2, state.settings.npBgSpeed)
                    let dx1 = CGFloat(sin(t * 0.25) * 0.14)
                    let dy1 = CGFloat(cos(t * 0.19) * 0.12)
                    let dx2 = CGFloat(cos(t * 0.21) * 0.14)
                    let dy2 = CGFloat(sin(t * 0.27) * 0.12)

                    ZStack {
                        RadialGradient(
                            colors: [state.accentSwiftColor.opacity(accentOpacity), .clear],
                            center: UnitPoint(x: 0.28 + dx1, y: 0.28 + dy1),
                            startRadius: 20,
                            endRadius: 520
                        )
                        RadialGradient(
                            colors: [state.accentSwiftColor.opacity(accentOpacity * 0.65), .clear],
                            center: UnitPoint(x: 0.72 + dx2, y: 0.72 + dy2),
                            startRadius: 30,
                            endRadius: 560
                        )
                    }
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
        .ignoresSafeArea()
    }

    // MARK: - Artwork

    @ViewBuilder
    private var artworkView: some View {
        if state.settings.npCoverMode == "vinyl" {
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
                        .frame(width: 310, height: 310)
                        .overlay(
                            Circle()
                                .strokeBorder(.white.opacity(0.10), lineWidth: 1)
                        )
                        .shadow(color: .black.opacity(0.55), radius: 24, y: 12)

                    CoverArtView(url: state.currentTrack?.coverUrl, size: 196, cornerRadius: 98)
                }
                .rotationEffect(.degrees(angle))
            }
        } else {
            CoverArtView(url: state.currentTrack?.coverUrl, size: 300, cornerRadius: 20)
                .shadow(color: .black.opacity(0.45), radius: 28, y: 14)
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

    private var inactiveLyricOpacity: Double {
        let dim = max(0.0, min(1.5, state.settings.lyricDimStrength))
        return max(0.18, 0.65 - dim * 0.28)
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
                Text("暂无歌词")
                    .font(.title3.weight(.medium))
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            ScrollViewReader { proxy in
                ScrollView(showsIndicators: false) {
                    LazyVStack(alignment: lyricHAlignment, spacing: state.settings.lyricLineGap) {
                        Spacer().frame(height: 120)

                        ForEach(Array(state.lyrics.enumerated()), id: \.offset) { idx, line in
                            let isActive = state.activeLyricIndex == idx
                            let blurRadius = blurRadiusForLine(at: idx)
                            let activeScale = max(1.0, min(1.25, state.settings.lyricActiveScale))

                            VStack(alignment: lyricHAlignment, spacing: 5) {
                                Text(line.text)
                                    .font(.system(
                                        size: state.settings.lyricFontSize,
                                        weight: isActive ? .bold : .medium
                                    ))
                                    .foregroundStyle(isActive ? .white : .white.opacity(inactiveLyricOpacity))
                                    .multilineTextAlignment(lyricTextAlignment)

                                if state.settings.showTranslation,
                                   let trans = line.translation,
                                   !trans.isEmpty {
                                    Text(trans)
                                        .font(.system(size: max(13, state.settings.lyricFontSize * 0.62)))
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

                        Spacer().frame(height: 160)
                    }
                    .padding(.horizontal, 20)
                }
                .onChange(of: state.activeLyricIndex) { _, newIdx in
                    if let newIdx {
                        withAnimation(.easeInOut(duration: 0.35)) {
                            proxy.scrollTo(newIdx, anchor: .center)
                        }
                    }
                }
            }
        }
    }

    // MARK: - Popovers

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
            HStack(spacing: 8) {
                Image(systemName: state.isMuted || state.volume == 0 ? "speaker.slash.fill" : "speaker.wave.2.fill")
                    .foregroundStyle(.secondary)
                Slider(
                    value: Binding(
                        get: { state.isMuted ? 0 : state.volume },
                        set: { state.setVolume($0) }
                    ),
                    in: 0...1
                )
                Text("\(Int((state.isMuted ? 0 : state.volume) * 100))%")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
                    .frame(width: 36, alignment: .trailing)
            }
        }
        .padding(14)
        .frame(width: 240)
    }

    private var appearancePopover: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("歌词与视觉设置")
                .font(.headline)

            Picker("封面样式", selection: Binding(
                get: { state.settings.npCoverMode },
                set: { var s = state.settings; s.npCoverMode = $0; state.saveSettings(s) }
            )) {
                Text("方形封面").tag("square")
                Text("黑胶唱片").tag("vinyl")
            }
            .pickerStyle(.segmented)

            Picker("歌词对齐", selection: Binding(
                get: { state.settings.lyricAlign },
                set: { var s = state.settings; s.lyricAlign = $0; state.saveSettings(s) }
            )) {
                Text("左对齐").tag("left")
                Text("居中").tag("center")
                Text("右对齐").tag("right")
            }
            .pickerStyle(.segmented)

            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("歌词字号")
                    Spacer()
                    Text("\(Int(state.settings.lyricFontSize)) pt")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                Slider(
                    value: Binding(
                        get: { state.settings.lyricFontSize },
                        set: { var s = state.settings; s.lyricFontSize = $0; state.saveSettings(s) }
                    ),
                    in: 18...38,
                    step: 1
                )
            }

            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("歌词行距")
                    Spacer()
                    Text("\(Int(state.settings.lyricLineGap)) pt")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                Slider(
                    value: Binding(
                        get: { state.settings.lyricLineGap },
                        set: { var s = state.settings; s.lyricLineGap = $0; state.saveSettings(s) }
                    ),
                    in: 10...40,
                    step: 2
                )
            }

            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("当前行缩放")
                    Spacer()
                    Text(String(format: "%.2fx", state.settings.lyricActiveScale))
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                Slider(
                    value: Binding(
                        get: { state.settings.lyricActiveScale },
                        set: { var s = state.settings; s.lyricActiveScale = $0; state.saveSettings(s) }
                    ),
                    in: 1.0...1.20,
                    step: 0.02
                )
            }

            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("失焦模糊")
                    Spacer()
                    Text(String(format: "%.2f", state.settings.lyricBlurStrength))
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                Slider(
                    value: Binding(
                        get: { state.settings.lyricBlurStrength },
                        set: { var s = state.settings; s.lyricBlurStrength = $0; state.saveSettings(s) }
                    ),
                    in: 0.0...1.5,
                    step: 0.05
                )
            }

            Divider()

            Toggle("显示翻译歌词", isOn: Binding(
                get: { state.settings.showTranslation },
                set: { var s = state.settings; s.showTranslation = $0; state.saveSettings(s) }
            ))

            Toggle("动态流光背景", isOn: Binding(
                get: { state.settings.npBgFlow },
                set: { var s = state.settings; s.npBgFlow = $0; state.saveSettings(s) }
            ))

            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("背景氛围强度")
                    Spacer()
                    Text("\(Int(state.settings.npBgIntensity * 100))%")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                Slider(
                    value: Binding(
                        get: { state.settings.npBgIntensity },
                        set: { var s = state.settings; s.npBgIntensity = $0; state.saveSettings(s) }
                    ),
                    in: 0.3...1.5,
                    step: 0.05
                )
            }
        }
        .padding(16)
        .frame(width: 290)
    }
}
