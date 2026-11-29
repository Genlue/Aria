import SwiftUI

struct MainWindowView: View {
    @Environment(AriaAppState.self) private var state

    var body: some View {
        @Bindable var bindable = state

        ZStack {
            NavigationSplitView {
                sidebar
            } detail: {
                VStack(spacing: 0) {
                    detailContent
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    PlayerBarView()
                }
                .navigationTitle(state.selectedPage.title)
                .toolbar {
                    ToolbarItemGroup(placement: .navigation) {
                        Button {
                            state.goBack()
                        } label: {
                            Image(systemName: "chevron.left")
                        }
                        .disabled(!state.canGoBack)
                        .help("后退")

                        Button {
                            state.goForward()
                        } label: {
                            Image(systemName: "chevron.right")
                        }
                        .disabled(!state.canGoForward)
                        .help("前进")
                    }
                }
            }
            .searchable(text: $bindable.searchQuery, placement: .toolbar, prompt: "搜索歌曲、歌手或专辑")
            .onSubmit(of: .search) {
                state.performSearch()
            }

            if state.nowPlayingOpen {
                NowPlayingView()
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                    .zIndex(10)
            }

            if let toast = state.toastMessage {
                VStack {
                    Spacer()
                    Text(toast)
                        .font(.callout.weight(.medium))
                        .padding(.horizontal, 18)
                        .padding(.vertical, 10)
                        .background(.ultraThinMaterial, in: Capsule())
                        .overlay(
                            Capsule()
                                .strokeBorder(Color.primary.opacity(0.08), lineWidth: 1)
                        )
                        .shadow(color: .black.opacity(0.18), radius: 12, y: 4)
                        .padding(.bottom, 96)
                }
                .allowsHitTesting(false)
                .transition(.opacity.combined(with: .move(edge: .bottom)))
                .zIndex(20)
            }
        }
        .animation(.spring(response: 0.34, dampingFraction: 0.88), value: state.nowPlayingOpen)
        .animation(.spring(response: 0.3, dampingFraction: 0.85), value: state.toastMessage)
        .sheet(item: $bindable.playlistPickerTrack) { track in
            PlaylistPickerSheet(track: track)
                .environment(state)
        }
        .sheet(item: $bindable.fallbackPickerTrack) { track in
            FallbackPickerSheet(track: track)
                .environment(state)
        }
    }

    private var quickPlaylists: [UserPlaylist] {
        Array(state.playlists.sorted { $0.pinned && !$1.pinned }.prefix(8))
    }

    private var sidebar: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                sidebarSection("音乐") {
                    sidebarRow(.discover)
                    sidebarRow(.search)
                }
                sidebarSection("我的音乐库") {
                    sidebarRow(.favorites)
                    sidebarRow(.playlists)
                    sidebarRow(.stats)
                    sidebarRow(.local)
                }
                if !quickPlaylists.isEmpty {
                    sidebarSection("快捷歌单") {
                        ForEach(quickPlaylists) { pl in
                            let isActive = state.selectedPage == .playlists && state.selectedPlaylistId == pl.id
                            SidebarNavItem(
                                title: pl.name,
                                systemImage: pl.pinned ? "pin.fill" : "music.note.list",
                                badge: "\(pl.tracks.count)",
                                isSelected: isActive,
                                accentColor: state.accentSwiftColor
                            ) {
                                state.navigateTo(.playlists, playlistId: pl.id)
                            }
                        }
                    }
                }
                sidebarSection("系统") {
                    sidebarRow(.sources)
                    sidebarRow(.settings)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 12)
        }
        .background(
            state.settings.navBgStyle == "accent"
                ? state.accentSwiftColor.opacity(0.06)
                : Color.clear
        )
        .safeAreaInset(edge: .bottom) {
            if let info = state.updateInfo, info.hasUpdate {
                Button {
                    state.navigateTo(.settings)
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "arrow.down.circle.fill")
                            .foregroundStyle(state.accentSwiftColor)
                        Text("有新版本 v\(info.latestVersion)")
                            .font(.caption.weight(.medium))
                            .lineLimit(1)
                        Spacer(minLength: 4)
                        Image(systemName: "chevron.right")
                            .font(.caption2)
                            .foregroundStyle(.tertiary)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 7)
                    .background(
                        state.accentSwiftColor.opacity(0.12),
                        in: RoundedRectangle(cornerRadius: 8, style: .continuous)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .strokeBorder(state.accentSwiftColor.opacity(0.24), lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
            }
        }
        .navigationSplitViewColumnWidth(min: 190, ideal: 220, max: 260)
    }

    private func sidebarSection<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 10)
                .padding(.bottom, 4)
            content()
        }
    }

    private func sidebarRow(_ page: AppSidebarPage) -> some View {
        let isSelected = state.selectedPage == page && (page != .playlists || state.selectedPlaylistId == nil || !quickPlaylists.contains(where: { $0.id == state.selectedPlaylistId }))
        return SidebarNavItem(
            title: page.title,
            systemImage: page.systemImage,
            badge: nil,
            isSelected: isSelected,
            accentColor: state.accentSwiftColor
        ) {
            state.navigateTo(page)
        }
    }

    @ViewBuilder
    private var detailContent: some View {
        switch state.selectedPage {
        case .discover: DiscoverView()
        case .search: SearchView()
        case .favorites: FavoritesView()
        case .playlists: PlaylistsView()
        case .stats: StatsAndHistoryView()
        case .local: LocalAndDownloadsView()
        case .sources: SourcesView()
        case .settings: SettingsView()
        }
    }
}

// MARK: - Bottom Player Bar

struct PlayerBarView: View {
    @Environment(AriaAppState.self) private var state
    @State private var isScrubbing = false
    @State private var scrubMs: Double = 0
    @State private var isHoveringCover = false

    private var displayedMs: Double {
        isScrubbing ? scrubMs : Double(state.currentMs)
    }

    var body: some View {
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 12) {
                // Left Zone: Track Info & Cover
                HStack(spacing: 10) {
                    ZStack {
                        CoverArtView(url: state.currentTrack?.coverUrl, size: 46, cornerRadius: 8)
                        if state.currentTrack != nil && isHoveringCover {
                            RoundedRectangle(cornerRadius: 8, style: .continuous)
                                .fill(Color.black.opacity(0.42))
                            Image(systemName: "chevron.up")
                                .font(.caption.weight(.bold))
                                .foregroundStyle(.white)
                        }
                    }
                    .frame(width: 46, height: 46)
                    .contentShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                    .onHover { isHoveringCover = $0 }
                    .onTapGesture {
                        if state.currentTrack != nil {
                            state.nowPlayingOpen = true
                        }
                    }
                    .help(state.currentTrack != nil ? "打开沉浸播放页 (Cmd+L)" : "")

                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 5) {
                            Text(state.currentTrack?.name ?? "Aria 音乐")
                                .font(.subheadline.weight(.semibold))
                                .lineLimit(1)
                                .truncationMode(.tail)

                            if let sourceLabel = state.activeSourceLabel, state.currentTrack != nil {
                                Text(sourceLabel)
                                    .font(.caption2.weight(.medium))
                                    .padding(.horizontal, 5)
                                    .padding(.vertical, 1.5)
                                    .background(state.accentSwiftColor.opacity(0.14), in: Capsule())
                                    .foregroundStyle(state.accentSwiftColor)
                                    .layoutPriority(1)
                            }

                            if let qualityLabel = state.activeQualityLabel, state.currentTrack != nil {
                                Text(qualityLabel)
                                    .font(.caption2.weight(.semibold))
                                    .padding(.horizontal, 5)
                                    .padding(.vertical, 1.5)
                                    .background(.quaternary, in: Capsule())
                                    .foregroundStyle(.secondary)
                                    .layoutPriority(1)
                            }
                        }
                        Text(state.currentTrack?.artist ?? "选择一首歌曲开始聆听")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    }
                    .contentShape(Rectangle())
                    .onTapGesture {
                        if state.currentTrack != nil {
                            state.nowPlayingOpen = true
                        }
                    }

                    if let track = state.currentTrack {
                        Button {
                            state.toggleFavorite(track)
                        } label: {
                            Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                                .foregroundStyle(state.isFavorite(track) ? .pink : .secondary)
                        }
                        .buttonStyle(.borderless)
                        .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                // Center Zone: Playback Controls + Progress Slider
                VStack(spacing: 4) {
                    HStack(spacing: 16) {
                        Button { state.cyclePlayMode() } label: {
                            Image(systemName: state.playMode.systemImage)
                                .font(.callout)
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.borderless)
                        .help(state.playMode.label)

                        Button { state.playPrev() } label: {
                            Image(systemName: "backward.fill")
                                .font(.title3)
                        }
                        .buttonStyle(.borderless)
                        .help("上一首 (Cmd+←)")

                        Button { state.togglePlay() } label: {
                            Group {
                                if state.isLoadingStream {
                                    ProgressView()
                                        .controlSize(.small)
                                } else {
                                    Image(systemName: state.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                                        .font(.system(size: 30))
                                        .foregroundStyle(state.currentTrack != nil ? state.accentSwiftColor : .primary)
                                }
                            }
                            .frame(width: 32, height: 32)
                        }
                        .buttonStyle(.borderless)
                        .help("播放 / 暂停 (Space)")

                        Button { state.playNext() } label: {
                            Image(systemName: "forward.fill")
                                .font(.title3)
                        }
                        .buttonStyle(.borderless)
                        .help("下一首 (Cmd+→)")

                        Button {
                            if state.currentTrack != nil { state.nowPlayingOpen = true }
                        } label: {
                            Image(systemName: "quote.bubble")
                                .font(.callout)
                                .foregroundStyle(state.nowPlayingOpen ? state.accentSwiftColor : .secondary)
                        }
                        .buttonStyle(.borderless)
                        .disabled(state.currentTrack == nil)
                        .help("沉浸播放与歌词 (Cmd+L)")
                    }

                    HStack(spacing: 6) {
                        Text(AriaFormatting.formatDuration(UInt64(max(0, displayedMs))))
                            .font(.caption2.monospacedDigit())
                            .foregroundStyle(.secondary)
                            .frame(width: 38, alignment: .trailing)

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
                        .controlSize(.mini)
                        .frame(width: 240)
                        .disabled(state.currentTrack == nil || state.durationMs == 0)

                        Text(AriaFormatting.formatDuration(state.durationMs))
                            .font(.caption2.monospacedDigit())
                            .foregroundStyle(.secondary)
                            .frame(width: 38, alignment: .leading)
                    }
                }
                .fixedSize(horizontal: true, vertical: false)

                // Right Zone: Volume + Queue
                HStack(spacing: 8) {
                    Button { state.toggleMute() } label: {
                        Image(systemName: state.isMuted || state.volume == 0 ? "speaker.slash.fill" : "speaker.wave.2.fill")
                            .font(.callout)
                            .foregroundStyle(state.isMuted ? state.accentSwiftColor : .secondary)
                            .frame(width: 18)
                    }
                    .buttonStyle(.borderless)
                    .help(state.isMuted ? "取消静音 (Cmd+M)" : "静音 (Cmd+M)")

                    Slider(
                        value: Binding(
                            get: { state.isMuted ? 0 : state.volume },
                            set: { state.setVolume($0) }
                        ),
                        in: 0...1
                    )
                    .controlSize(.mini)
                    .frame(width: 78)

                    Button {
                        state.queuePopoverOpen.toggle()
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "list.bullet")
                                .font(.callout)
                            if !state.queue.isEmpty {
                                Text("\(state.queue.count)")
                                    .font(.caption2.monospacedDigit().weight(.semibold))
                                    .padding(.horizontal, 5)
                                    .padding(.vertical, 1)
                                    .background(
                                        state.queuePopoverOpen
                                            ? state.accentSwiftColor.opacity(0.22)
                                            : Color.primary.opacity(0.08),
                                        in: Capsule()
                                    )
                            }
                        }
                        .foregroundStyle(state.queuePopoverOpen ? state.accentSwiftColor : .secondary)
                    }
                    .buttonStyle(.borderless)
                    .help("播放队列")
                    .popover(isPresented: Binding(get: { state.queuePopoverOpen }, set: { state.queuePopoverOpen = $0 })) {
                        QueuePopoverView().environment(state)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 9)
            .background(.ultraThinMaterial)
        }
        .onAppear {
            scrubMs = Double(state.currentMs)
        }
        .onChange(of: state.currentMs) { _, newValue in
            if !isScrubbing {
                scrubMs = Double(newValue)
            }
        }
    }
}

// MARK: - Shared Reusable Views

struct CoverArtView: View {
    let url: String?
    let size: CGFloat
    var cornerRadius: CGFloat = 8

    var body: some View {
        Group {
            if let urlStr = url, let u = URL(string: urlStr) {
                AsyncImage(url: u) { phase in
                    switch phase {
                    case .success(let image):
                        image.resizable().scaledToFill()
                    default:
                        placeholder
                    }
                }
            } else {
                placeholder
            }
        }
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
    }

    private var placeholder: some View {
        ZStack {
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .fill(.quaternary)
            Image(systemName: "music.note")
                .font(.system(size: size * 0.36))
                .foregroundStyle(.secondary)
        }
    }
}

struct TrackRowView: View {
    @Environment(AriaAppState.self) private var state
    let track: Track
    let index: Int?
    let onPlay: () -> Void
    var playlistId: String? = nil
    var trailingBadge: String? = nil

    @State private var isHovering = false

    private var isCurrent: Bool { state.currentTrack?.key == track.key }
    private var activeLxSources: [LxSourceMeta] {
        let activeIds = Set(state.settings.effectiveLxSourceIds)
        return state.lxSources.filter { activeIds.contains($0.id) }
    }

    var body: some View {
        HStack(spacing: 12) {
            if let index {
                Text("\(index + 1)")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(isCurrent ? state.accentSwiftColor : .secondary)
                    .frame(width: 26, alignment: .trailing)
            }

            ZStack {
                CoverArtView(url: track.coverUrl, size: 40, cornerRadius: 6)
                if isHovering {
                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                        .fill(Color.black.opacity(0.45))
                    Image(systemName: (isCurrent && state.isPlaying) ? "pause.fill" : "play.fill")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(.white)
                }
            }
            .frame(width: 40, height: 40)
            .contentShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            .onTapGesture {
                if isCurrent {
                    state.togglePlay()
                } else {
                    onPlay()
                }
            }

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(track.name)
                        .font(.body.weight(isCurrent ? .semibold : .regular))
                        .foregroundStyle(isCurrent ? state.accentSwiftColor : .primary)
                        .lineLimit(1)
                        .truncationMode(.tail)

                    Text(AriaFormatting.sourceLabel(track.source))
                        .font(.caption2)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 4, style: .continuous))
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: true, vertical: false)
                        .layoutPriority(1)
                }
                Text(track.album.isEmpty ? track.artist : "\(track.artist) · \(track.album)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }

            Spacer(minLength: 8)

            if let trailingBadge {
                Text(trailingBadge)
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 2)
                    .background(.quaternary, in: Capsule())
                    .layoutPriority(1)
            }

            Text(track.durationMs > 0 ? AriaFormatting.formatDuration(track.durationMs) : "--:--")
                .font(.caption.monospacedDigit())
                .foregroundStyle(.secondary)
                .layoutPriority(1)

            Button { state.toggleFavorite(track) } label: {
                Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                    .foregroundStyle(state.isFavorite(track) ? .pink : .secondary)
            }
            .buttonStyle(.borderless)
            .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 5)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(Color.primary.opacity(isHovering ? 0.05 : 0))
        )
        .contentShape(Rectangle())
        .onHover { isHovering = $0 }
        .onTapGesture(count: 2) { onPlay() }
        .contextMenu {
            Button("播放") { onPlay() }
            Button("下一首播放") { state.enqueueNext(track) }
            Button("添加到队列末尾") { state.addToQueue(track) }

            Menu("指定音源播放") {
                Button("自动匹配") {
                    state.playWithSourceOverride(track, override: .auto)
                }
                Button("仅内置音源") {
                    state.playWithSourceOverride(track, override: .builtinOnly)
                }
                if !activeLxSources.isEmpty {
                    Divider()
                    ForEach(activeLxSources) { src in
                        Button(src.name) {
                            state.playWithSourceOverride(track, override: .lxSource(src.id))
                        }
                    }
                }
            }

            Divider()

            Button(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢") {
                state.toggleFavorite(track)
            }
            Button("添加到歌单…") {
                state.playlistPickerTrack = track
            }

            if track.source != "local" {
                Divider()
                Button("跨源换源匹配…") {
                    state.openFallbackPicker(for: track)
                }
                Button("搜索歌手") {
                    state.searchQuery = track.artist
                    state.performSearch()
                }
                Button("下载到本地") {
                    state.downloadTrack(track)
                }
            }

            if let playlistId {
                Divider()
                Button("从当前歌单移除", role: .destructive) {
                    state.removeTrack(key: track.key, fromPlaylistId: playlistId)
                }
            }
        }
    }
}

private struct SidebarNavItem: View {
    let title: String
    let systemImage: String
    let badge: String?
    let isSelected: Bool
    let accentColor: Color
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 9) {
                Image(systemName: systemImage)
                    .font(.system(size: 13.5, weight: .medium))
                    .foregroundStyle(isSelected ? .white : accentColor)
                    .frame(width: 18)

                Text(title)
                    .font(.system(size: 13, weight: isSelected ? .semibold : .regular))
                    .foregroundStyle(isSelected ? .white : .primary)
                    .lineLimit(1)

                Spacer(minLength: 4)

                if let badge {
                    Text(badge)
                        .font(.caption2.monospacedDigit())
                        .foregroundStyle(isSelected ? AnyShapeStyle(.white.opacity(0.85)) : AnyShapeStyle(.secondary))
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6.5)
            .background(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(
                        isSelected
                            ? AnyShapeStyle(accentColor)
                            : (isHovering ? AnyShapeStyle(Color.primary.opacity(0.06)) : AnyShapeStyle(Color.clear))
                    )
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { isHovering = $0 }
    }
}
