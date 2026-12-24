import AppKit
import GlassCore
import GlassDesign
import SwiftUI

struct MainWindowView: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.glassTheme) private var theme
    @State private var editingSidebarPlaylist: UserPlaylist? = nil
    @State private var deletingSidebarPlaylist: UserPlaylist? = nil
    @State private var commandPalettePresented = false
    @State private var columnVisibility: NavigationSplitViewVisibility = .all

    // B 的非线性 + A 的弹跳融合弹簧（.spring(response: 0.355, dampingFraction: 0.85)）
    @State private var morphProgress: CGFloat = 0
    @State private var showNowPlayingLayer = false
    @State private var isDraggingMorph = false
    @State private var dragBaseProgress: CGFloat = 0
    @State private var rootSize: CGSize = CGSize(width: 1200, height: 800)
    @State private var playerBarFrame: CGRect = .zero
    @State private var collapseCleanupTask: Task<Void, Never>? = nil

    private let morphSpring = Animation.spring(response: 0.355, dampingFraction: 0.85)

    private enum SidebarSelection: Hashable {
        case page(AppSidebarPage)
        case playlist(String)
    }

    var body: some View {
        @Bindable var bindable = state

        ZStack {
            GlassFrameworkApp(
                title: state.nowPlayingOpen ? "" : state.selectedPage.title,
                theme: theme,
                columnVisibility: $columnVisibility,
                sidebar: {
                    sidebar
                },
                detail: {
                    ZStack(alignment: .bottom) {
                        detailContent
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                            .background(theme.colors.surfaceWindow)
                            .glassScrollEdgeStyle(.soft, for: .top)
                            .safeAreaInset(edge: .bottom, spacing: 0) {
                                Color.clear
                                    .frame(height: 92)
                                    .allowsHitTesting(false)
                            }
                            .modifier(ImmersiveBackgroundDepthModifier(progress: morphProgress))

                        PlayerBarView(
                            morphProgress: morphProgress,
                            onDragChanged: { dy in
                                handleMorphDragChanged(deltaY: dy, startFromOpen: false, rootHeight: rootSize.height)
                            },
                            onDragEnded: { dy, predictedDy in
                                handleMorphDragEnded(deltaY: dy, predictedDeltaY: predictedDy, startFromOpen: false, rootHeight: rootSize.height)
                            }
                        )
                        .background(
                            GeometryReader { barGeo in
                                Color.clear.preference(
                                    key: PlayerBarFramePreferenceKey.self,
                                    value: barGeo.frame(in: .named("ariaRootSpace"))
                                )
                            }
                        )
                        .padding(.horizontal, GlassSpacing.s8)
                        .padding(.bottom, GlassSpacing.s6)
                    }
                },
                toolbar: {
                    GlassToolbarGroup(placement: .navigation, sharedBackgroundVisible: true) {
                        if !state.nowPlayingOpen {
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
                    GlassToolbarGroup(placement: .primaryAction, sharedBackgroundVisible: true) {
                        if !state.nowPlayingOpen {
                            ToolbarItem(placement: .primaryAction) {
                                Button {
                                    commandPalettePresented = true
                                } label: {
                                    Image(systemName: "sparkles")
                                }
                                .help("命令面板 (⌘K)")
                            }
                        }
                    }
                }
            )
            .searchable(text: $bindable.searchQuery, placement: .toolbar, prompt: "搜索歌曲、歌手或专辑")
            .onSubmit(of: .search) {
                state.performSearch()
            }
            .allowsHitTesting(!state.nowPlayingOpen && !isDraggingMorph)

            if morphProgress > 0.002 {
                Color.black
                    .opacity(0.42 * min(1, max(0, morphProgress)))
                    .ignoresSafeArea()
                    .allowsHitTesting(false)
                    .zIndex(5)
            }

            if showNowPlayingLayer {
                NowPlayingView(
                    onMorphDragChanged: { dy in
                        handleMorphDragChanged(deltaY: dy, startFromOpen: true, rootHeight: rootSize.height)
                    },
                    onMorphDragEnded: { dy, predictedDy in
                        handleMorphDragEnded(deltaY: dy, predictedDeltaY: predictedDy, startFromOpen: true, rootHeight: rootSize.height)
                    }
                )
                .ignoresSafeArea()
                .modifier(
                    ImmersiveMorphOverlayModifier(
                        progress: morphProgress,
                        sourceFrame: playerBarFrame,
                        rootSize: rootSize
                    )
                )
                .allowsHitTesting(state.nowPlayingOpen || isDraggingMorph)
                .zIndex(10)
            }

            if let toast = state.toastMessage {
                VStack {
                    Spacer()
                    Text(toast)
                        .font(GlassTypography.bodyMedium)
                        .foregroundStyle(theme.colors.textPrimary)
                        .padding(.horizontal, GlassSpacing.s7)
                        .padding(.vertical, GlassSpacing.s5)
                        .glassSurface(.toast, in: Capsule())
                        .padding(.bottom, 108)
                }
                .allowsHitTesting(false)
                .transition(.opacity.combined(with: .move(edge: .bottom)))
                .zIndex(20)
            }
        }
        .background(
            GeometryReader { rootGeo in
                Color.clear.preference(key: RootSizePreferenceKey.self, value: rootGeo.size)
            }
            .ignoresSafeArea()
        )
        .coordinateSpace(name: "ariaRootSpace")
        .onPreferenceChange(RootSizePreferenceKey.self) { size in
            if size.width > 100 && size.height > 100 {
                rootSize = size
            }
        }
        .onPreferenceChange(PlayerBarFramePreferenceKey.self) { frame in
            if frame.width > 40 && frame.height > 20 {
                playerBarFrame = frame
            }
        }
        .onAppear {
            if state.nowPlayingOpen {
                showNowPlayingLayer = true
                morphProgress = 1
            }
        }
        .onChange(of: state.nowPlayingOpen) { _, open in
            guard !isDraggingMorph else { return }
            animateMorph(to: open)
        }
        .animation(.spring(response: 0.3, dampingFraction: 0.85), value: state.toastMessage)
        .glassCommandPalette(
            isPresented: $commandPalettePresented,
            actions: commandPaletteActions,
            placeholder: "输入命令或页面名称 (⌘K)…",
            onExecute: executeCommand
        )
        .sheet(item: $bindable.playlistPickerTrack) { track in
            PlaylistPickerSheet(track: track)
                .environment(state)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
        }
        .sheet(item: $bindable.fallbackPickerTrack) { track in
            FallbackPickerSheet(track: track)
                .environment(state)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
        }
        .sheet(item: $editingSidebarPlaylist) { pl in
            EditPlaylistSheet(playlist: pl)
                .environment(state)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
        }
        .alert("删除歌单？", isPresented: Binding(
            get: { deletingSidebarPlaylist != nil },
            set: { if !$0 { deletingSidebarPlaylist = nil } }
        )) {
            Button("删除", role: .destructive) {
                if let pl = deletingSidebarPlaylist {
                    state.deletePlaylist(id: pl.id)
                }
                deletingSidebarPlaylist = nil
            }
            Button("取消", role: .cancel) { deletingSidebarPlaylist = nil }
        } message: {
            Text("确定要永久删除歌单「\(deletingSidebarPlaylist?.name ?? "")」吗？此操作不可撤销。")
        }
    }

    private func animateMorph(to open: Bool) {
        collapseCleanupTask?.cancel()
        collapseCleanupTask = nil
        if open {
            showNowPlayingLayer = true
            withAnimation(morphSpring) {
                morphProgress = 1
            }
        } else {
            withAnimation(morphSpring) {
                morphProgress = 0
            }
            collapseCleanupTask = Task { @MainActor in
                try? await Task.sleep(nanoseconds: 520_000_000)
                if !Task.isCancelled && !state.nowPlayingOpen && !isDraggingMorph {
                    showNowPlayingLayer = false
                }
            }
        }
    }

    private func handleMorphDragChanged(deltaY: CGFloat, startFromOpen: Bool, rootHeight: CGFloat) {
        guard state.currentTrack != nil else { return }
        if !isDraggingMorph {
            collapseCleanupTask?.cancel()
            collapseCleanupTask = nil
            isDraggingMorph = true
            showNowPlayingLayer = true
            dragBaseProgress = startFromOpen ? 1 : 0
        }
        let travel = max(360, rootHeight * 0.68)
        let raw = dragBaseProgress - deltaY / travel
        let next: CGFloat
        if raw > 1 {
            next = 1 + min(0.08, (raw - 1) * 0.14)
        } else if raw < 0 {
            next = max(-0.08, raw * 0.14)
        } else {
            next = raw
        }
        var tx = Transaction()
        tx.disablesAnimations = true
        withTransaction(tx) {
            morphProgress = next
        }
    }

    private func handleMorphDragEnded(deltaY: CGFloat, predictedDeltaY: CGFloat, startFromOpen: Bool, rootHeight: CGFloat) {
        guard isDraggingMorph else { return }
        let travel = max(360, rootHeight * 0.68)
        let predictedProgress = dragBaseProgress - predictedDeltaY / travel
        let shouldOpen = predictedProgress > 0.42 || (morphProgress > 0.36 && (predictedDeltaY - deltaY) <= 40)
        isDraggingMorph = false
        state.nowPlayingOpen = shouldOpen
        animateMorph(to: shouldOpen)
    }

    private var commandPaletteActions: [GlassCommandAction] {
        [
            GlassCommandAction(id: "nav:discover", title: "前往发现音乐", systemImage: "safari"),
            GlassCommandAction(id: "nav:search", title: "前往搜索", systemImage: "magnifyingglass"),
            GlassCommandAction(id: "nav:favorites", title: "前往我的收藏", systemImage: "heart"),
            GlassCommandAction(id: "nav:playlists", title: "前往自建歌单", systemImage: "music.note.list"),
            GlassCommandAction(id: "nav:local", title: "前往本地与下载", systemImage: "internaldrive"),
            GlassCommandAction(id: "nav:sources", title: "前往音源管理", systemImage: "puzzlepiece.extension"),
            GlassCommandAction(id: "nav:settings", title: "前往设置", systemImage: "gearshape"),
            GlassCommandAction(id: "play:toggle", title: state.isPlaying ? "暂停播放" : "开始播放", shortcut: "Space", systemImage: state.isPlaying ? "pause.fill" : "play.fill"),
            GlassCommandAction(id: "play:prev", title: "上一首", shortcut: "⌘←", systemImage: "backward.fill"),
            GlassCommandAction(id: "play:next", title: "下一首", shortcut: "⌘→", systemImage: "forward.fill"),
            GlassCommandAction(id: "ui:now_playing", title: "切换沉浸播放", systemImage: "music.note"),
        ]
    }

    private func executeCommand(_ id: String) {
        switch id {
        case "nav:discover": state.navigateTo(.discover)
        case "nav:search": state.navigateTo(.search)
        case "nav:favorites": state.navigateTo(.favorites)
        case "nav:playlists": state.navigateTo(.playlists)
        case "nav:local": state.navigateTo(.local)
        case "nav:sources": state.navigateTo(.sources)
        case "nav:settings": state.navigateTo(.settings)
        case "play:toggle": state.togglePlay()
        case "play:prev": state.playPrev()
        case "play:next": state.playNext()
        case "ui:now_playing": state.nowPlayingOpen.toggle()
        default: break
        }
    }

    private var quickPlaylists: [UserPlaylist] {
        state.playlists.filter(\.pinned)
    }

    private var activeSidebarSelection: SidebarSelection {
        if state.selectedPage == .playlists,
           let pid = state.selectedPlaylistId,
           quickPlaylists.contains(where: { $0.id == pid }) {
            return .playlist(pid)
        }
        return .page(state.selectedPage)
    }

    private var sidebar: some View {
        List {
            Section {
                Button {
                    state.navigateTo(.discover)
                } label: {
                    HStack(spacing: 10) {
                        AriaBrandMarkView(size: 32)
                        VStack(alignment: .leading, spacing: 1) {
                            Text("Aria")
                                .font(.headline.weight(.bold))
                                .foregroundStyle(.primary)
                            Text("v\(AriaAppInfo.currentVersion)")
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 2)
                }
                .buttonStyle(.plain)
            }

            Section("音乐") {
                sidebarRow(.discover)
                sidebarRow(.search)
            }
            Section("我的音乐库") {
                sidebarRow(.favorites)
                sidebarRow(.playlists)
                sidebarRow(.stats)
                sidebarRow(.local)
            }
            if !quickPlaylists.isEmpty {
                Section("快捷歌单") {
                    ForEach(quickPlaylists) { pl in
                        let isSelected = activeSidebarSelection == .playlist(pl.id)
                        Button {
                            state.navigateTo(.playlists, playlistId: pl.id)
                        } label: {
                            HStack(spacing: 6) {
                                Label {
                                    Text(pl.name)
                                        .fontWeight(isSelected ? .semibold : .regular)
                                        .foregroundStyle(isSelected ? state.accentSwiftColor : .primary)
                                        .lineLimit(1)
                                } icon: {
                                    Image(systemName: "pin.fill")
                                        .foregroundStyle(state.accentSwiftColor)
                                }
                                Spacer(minLength: 4)
                                Text("\(pl.tracks.count)")
                                    .font(.caption2.monospacedDigit())
                                    .foregroundStyle(isSelected ? state.accentSwiftColor.opacity(0.85) : .secondary)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 4)
                            .padding(.vertical, 3)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .listRowBackground(
                            RoundedRectangle(cornerRadius: 8, style: .continuous)
                                .fill(isSelected ? state.accentSwiftColor.opacity(0.16) : Color.clear)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 1)
                        )
                        .contextMenu {
                            Button("播放全部") {
                                state.playTracks(pl.tracks, startAt: 0)
                            }
                            .disabled(pl.tracks.isEmpty)
                            Button("移出快捷歌单") {
                                state.updatePlaylist(id: pl.id, pinned: false)
                            }
                            Button("编辑歌单信息…") {
                                editingSidebarPlaylist = pl
                            }
                            Button("复制歌单") {
                                state.duplicatePlaylist(id: pl.id)
                            }
                            Divider()
                            Button("删除歌单", role: .destructive) {
                                deletingSidebarPlaylist = pl
                            }
                        }
                    }
                }
                .collapsible(false)
            }
            Section("系统") {
                sidebarRow(.sources)
                sidebarRow(.settings)
            }
        }
        .listStyle(.sidebar)
        .tint(state.accentSwiftColor)
        .accentColor(state.accentSwiftColor)
        .safeAreaInset(edge: .bottom) {
            if let info = state.updateInfo, info.hasUpdate {
                sidebarUpdateBanner(info: info)
            }
        }
        .navigationSplitViewColumnWidth(min: 190, ideal: 220, max: 260)
    }

    @ViewBuilder
    private func sidebarUpdateBanner(info: UpdateInfo) -> some View {
        let content = HStack(spacing: 6) {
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

        Button {
            state.navigateTo(.settings)
        } label: {
            content
                .glassSurface(.capsule, cornerRadius: theme.radii.sm, interactive: true)
        }
        .buttonStyle(.plain)
        .padding(.horizontal, GlassSpacing.s6)
        .padding(.vertical, GlassSpacing.s4)
    }

    private func sidebarRow(_ page: AppSidebarPage) -> some View {
        let isSelected = activeSidebarSelection == .page(page)
        return Button {
            if page == .playlists {
                state.selectedPlaylistId = nil
            }
            state.navigateTo(page)
        } label: {
            Label {
                Text(page.title)
                    .fontWeight(isSelected ? .semibold : .regular)
                    .foregroundStyle(isSelected ? state.accentSwiftColor : .primary)
            } icon: {
                Image(systemName: page.systemImage)
                    .foregroundStyle(state.accentSwiftColor)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .padding(.vertical, 3)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .listRowBackground(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(isSelected ? state.accentSwiftColor.opacity(0.16) : Color.clear)
                .padding(.horizontal, 10)
                .padding(.vertical, 1)
        )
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

// MARK: - Bottom Floating Liquid Glass Player Bar

struct PlayerBarView: View {
    @Environment(AriaAppState.self) private var state
    var morphProgress: CGFloat = 0
    var onDragChanged: ((CGFloat) -> Void)? = nil
    var onDragEnded: ((CGFloat, CGFloat) -> Void)? = nil
    @State private var isScrubbing = false
    @State private var scrubMs: Double = 0
    @State private var isHoveringCover = false
    @State private var dragOffsetY: CGFloat = 0

    private let barShape = RoundedRectangle(cornerRadius: 24, style: .continuous)

    private var displayedMs: Double {
        isScrubbing ? scrubMs : Double(state.currentMs)
    }

    var body: some View {
        HStack(spacing: 12) {
            // Left Zone: Track Info & Cover
            HStack(spacing: 10) {
                ZStack {
                    CoverArtView(url: state.currentTrack?.coverUrl, size: 46, cornerRadius: 12)
                        .shadow(color: .black.opacity(0.16), radius: 4, x: 0, y: 2)
                    if state.currentTrack != nil && isHoveringCover {
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .fill(Color.black.opacity(0.42))
                        Image(systemName: "chevron.up")
                            .font(.caption.weight(.bold))
                            .foregroundStyle(.white)
                    }
                }
                .frame(width: 46, height: 46)
                .contentShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                .onHover { isHoveringCover = $0 }
                .onTapGesture { openNowPlaying() }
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
                .onTapGesture { openNowPlaying() }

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

                Spacer(minLength: 0)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
            .onTapGesture { openNowPlaying() }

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

                    Button { openNowPlaying() } label: {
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

            // Right Zone: EQ + Volume + Queue
            HStack(spacing: 8) {
                Spacer(minLength: 0)

                Button {
                    state.eqPopoverOpen.toggle()
                } label: {
                    Image(systemName: "slider.horizontal.3")
                        .font(.callout)
                        .foregroundStyle((state.eqPopoverOpen || state.eqPreset != "flat") ? state.accentSwiftColor : .secondary)
                        .frame(width: 18)
                }
                .buttonStyle(.borderless)
                .help("调音器 / 均衡器")
                .popover(isPresented: Binding(get: { state.eqPopoverOpen }, set: { state.eqPopoverOpen = $0 })) {
                    EqPopoverView()
                        .environment(state)
                        .tint(state.accentSwiftColor)
                        .accentColor(state.accentSwiftColor)
                }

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
                    QueuePopoverView()
                        .environment(state)
                        .tint(state.accentSwiftColor)
                        .accentColor(state.accentSwiftColor)
                }
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
            .contentShape(Rectangle())
            .onTapGesture { openNowPlaying() }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
        .background {
            Color.clear
                .contentShape(barShape)
                .onTapGesture { openNowPlaying() }
                .gesture(expandDragGesture)
        }
        .frame(maxWidth: 980)
        .contentShape(barShape)
        .floatingLiquidGlass(in: barShape)
        .modifier(PlayerBarMorphFadeModifier(progress: morphProgress))
        .offset(y: dragOffsetY)
        .onAppear {
            scrubMs = Double(state.currentMs)
            dragOffsetY = 0
        }
        .onChange(of: state.currentMs) { _, newValue in
            if !isScrubbing {
                scrubMs = Double(newValue)
            }
        }
    }

    private func openNowPlaying() {
        guard state.currentTrack != nil else { return }
        withAnimation(.spring(response: 0.355, dampingFraction: 0.85)) {
            state.nowPlayingOpen = true
        }
    }

    private var expandDragGesture: some Gesture {
        DragGesture(minimumDistance: 10)
            .onChanged { value in
                guard state.currentTrack != nil else { return }
                let dy = value.translation.height
                if let onDragChanged {
                    if dy < 0 && abs(dy) > abs(value.translation.width) * 1.1 {
                        onDragChanged(dy)
                    }
                } else if dy < 0 && abs(dy) > abs(value.translation.width) {
                    dragOffsetY = max(-18, dy * 0.25)
                }
            }
            .onEnded { value in
                let dy = value.translation.height
                let predictedDy = value.predictedEndTranslation.height
                if let onDragEnded {
                    onDragEnded(dy, predictedDy)
                } else {
                    let shouldOpen = state.currentTrack != nil
                        && (dy < -24 || predictedDy < -60)
                        && abs(dy) > abs(value.translation.width)
                    withAnimation(.spring(response: 0.355, dampingFraction: 0.85)) {
                        dragOffsetY = 0
                    }
                    if shouldOpen {
                        openNowPlaying()
                    }
                }
            }
    }
}

// MARK: - Immersive Spring-Morph Modifiers (B 的非线性 + A 的弹跳)

private struct RootSizePreferenceKey: PreferenceKey {
    static let defaultValue: CGSize = .zero
    static func reduce(value: inout CGSize, nextValue: () -> CGSize) {
        let next = nextValue()
        if next.width > 0 && next.height > 0 {
            value = next
        }
    }
}

private struct PlayerBarFramePreferenceKey: PreferenceKey {
    static let defaultValue: CGRect = .zero
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) {
        let next = nextValue()
        if next.width > 0 && next.height > 0 {
            value = next
        }
    }
}

private func macMorphSmoothstep(_ edge0: CGFloat, _ edge1: CGFloat, _ x: CGFloat) -> CGFloat {
    let t = min(1, max(0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3 - 2 * t)
}

private struct ImmersiveBackgroundDepthModifier: ViewModifier, Animatable {
    var progress: CGFloat
    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func body(content: Content) -> some View {
        let pClamp = min(1, max(0, progress))
        content
            .scaleEffect(1.0 - 0.035 * pClamp)
    }
}

private struct PlayerBarMorphFadeModifier: ViewModifier, Animatable {
    var progress: CGFloat
    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func body(content: Content) -> some View {
        let fade = macMorphSmoothstep(0.0, 0.22, progress)
        let underBounce = min(0, progress)
        content
            .opacity(1.0 - fade)
            .scaleEffect(x: 1.0 + underBounce * 0.45, y: 1.0 + underBounce * 0.90)
    }
}

private struct MorphClipShape: Shape {
    var progress: CGFloat
    var sourceRect: CGRect

    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func path(in rect: CGRect) -> Path {
        let p = min(1, max(0, progress))
        let fallbackW = min(980, max(320, rect.width - 96))
        let fallbackH: CGFloat = 68
        let fallbackRect = CGRect(
            x: (rect.width - fallbackW) * 0.5,
            y: max(0, rect.height - fallbackH - 24),
            width: fallbackW,
            height: fallbackH
        )
        let src = (sourceRect.width > 40 && sourceRect.height > 20) ? sourceRect : fallbackRect
        let curX = src.minX * (1 - p)
        let curY = src.minY * (1 - p)
        let curW = src.width + (rect.width - src.width) * p
        let curH = src.height + (rect.height - src.height) * p
        let radius = 24 * (1 - p)
        return Path(roundedRect: CGRect(x: curX, y: curY, width: curW, height: curH), cornerRadius: radius, style: .continuous)
    }
}

private struct ImmersiveMorphOverlayModifier: ViewModifier, Animatable {
    var progress: CGFloat
    var sourceFrame: CGRect
    var rootSize: CGSize

    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func body(content: Content) -> some View {
        let pClamp = min(1, max(0, progress))
        let overshoot = max(0, progress - 1)
        let shellAlpha = macMorphSmoothstep(0.0, 0.14, progress)
        content
            .scaleEffect(0.95 + 0.05 * min(1.08, max(0, progress)) + overshoot * 0.30)
            .offset(y: (1 - min(1.08, max(0, progress))) * 24)
            .clipShape(MorphClipShape(progress: pClamp, sourceRect: sourceFrame))
            .opacity(shellAlpha)
    }
}

private extension View {
    func floatingLiquidGlass<S: InsettableShape>(in shape: S) -> some View {
        glassSurface(.dock, in: shape, interactive: true)
    }
}

// MARK: - Shared Reusable Views

struct AriaBrandMarkView: View {
    var size: CGFloat = 34
    var showTile: Bool = true

    var body: some View {
        Image(nsImage: NSApplication.shared.applicationIconImage)
            .resizable()
            .interpolation(.high)
            .scaledToFit()
            .frame(width: size, height: size)
            .clipShape(RoundedRectangle(cornerRadius: size * 0.22, style: .continuous))
    }
}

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

// MARK: - 10-Band Equalizer Popover (调音器)

struct EqPopoverView: View {
    @Environment(AriaAppState.self) private var state

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("10 段均衡器")
                        .font(.headline)
                    Text("调节各频段增益 (-12dB 至 +12dB)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button("重置归零") {
                    state.applyEqPreset("flat")
                }
                .buttonStyle(.borderless)
                .font(.caption)
                .foregroundStyle(.secondary)
            }

            HStack(spacing: 8) {
                Text("预设")
                    .font(.subheadline)
                Picker("", selection: Binding(
                    get: { state.eqPreset },
                    set: { state.applyEqPreset($0) }
                )) {
                    ForEach(AriaAppState.eqPresets, id: \.id) { preset in
                        Text(preset.label).tag(preset.id)
                    }
                    if state.eqPreset == "custom" {
                        Text("自定义 (Custom)").tag("custom")
                    }
                }
                .labelsHidden()
                .frame(width: 180)
                Spacer()
            }

            HStack(spacing: 6) {
                ForEach(0..<10, id: \.self) { idx in
                    let val = idx < state.eqBands.count ? state.eqBands[idx] : 0.0
                    VStack(spacing: 8) {
                        Text(val > 0 ? "+\(Int(val))" : "\(Int(val))")
                            .font(.caption2.monospacedDigit())
                            .foregroundStyle(abs(val) > 0.1 ? state.accentSwiftColor : .secondary)
                            .frame(width: 34)

                        VerticalEqSlider(
                            value: Binding(
                                get: { idx < state.eqBands.count ? state.eqBands[idx] : 0.0 },
                                set: { state.setEqBand(index: idx, db: $0) }
                            ),
                            range: -12...12,
                            step: 1,
                            accentColor: state.accentSwiftColor
                        )
                        .frame(width: 28, height: 132)

                        Text(AriaAppState.eqFrequencies[idx])
                            .font(.system(size: 10).monospacedDigit())
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                    .frame(maxWidth: .infinity)
                }
            }
            .padding(.vertical, 6)
        }
        .padding(16)
        .frame(width: 470)
    }
}

private struct VerticalEqSlider: View {
    @Binding var value: Double
    let range: ClosedRange<Double>
    let step: Double
    let accentColor: Color

    private let trackWidth: CGFloat = 5
    private let thumbSize: CGFloat = 14

    var body: some View {
        GeometryReader { geo in
            let h = max(1, geo.size.height - thumbSize)
            let span = max(0.001, range.upperBound - range.lowerBound)
            let normalized = (value - range.lowerBound) / span
            let thumbY = thumbSize / 2 + (1 - normalized) * h
            let zeroNormalized = (0.0 - range.lowerBound) / span
            let zeroY = thumbSize / 2 + (1 - zeroNormalized) * h
            let fillTop = min(thumbY, zeroY)
            let fillHeight = max(2, abs(thumbY - zeroY))

            ZStack {
                Capsule()
                    .fill(Color.primary.opacity(0.16))
                    .frame(width: trackWidth, height: geo.size.height - thumbSize)

                Capsule()
                    .fill(Color.primary.opacity(0.32))
                    .frame(width: 11, height: 1.5)
                    .position(x: geo.size.width / 2, y: zeroY)

                if abs(value) > 0.01 {
                    Capsule()
                        .fill(accentColor)
                        .frame(width: trackWidth, height: fillHeight)
                        .position(x: geo.size.width / 2, y: fillTop + fillHeight / 2)
                }

                Circle()
                    .fill(Color.white)
                    .frame(width: thumbSize, height: thumbSize)
                    .overlay(
                        Circle()
                            .strokeBorder(abs(value) > 0.01 ? accentColor : Color.primary.opacity(0.25), lineWidth: 1.5)
                    )
                    .shadow(color: .black.opacity(0.28), radius: 3, y: 1)
                    .position(x: geo.size.width / 2, y: thumbY)
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { gesture in
                        let clampedY = min(max(gesture.location.y, thumbSize / 2), geo.size.height - thumbSize / 2)
                        let ratio = 1.0 - (clampedY - thumbSize / 2) / h
                        let raw = range.lowerBound + ratio * span
                        let stepped = (raw / step).rounded() * step
                        let finalVal = min(max(stepped, range.lowerBound), range.upperBound)
                        if finalVal != value {
                            value = finalVal
                        }
                    }
            )
        }
    }
}

// MARK: - Quick Playlist Picker Popover (从已有自建歌单中选择加入快捷歌单)

private struct QuickPlaylistPickerPopover: View {
    @Environment(AriaAppState.self) private var state

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("管理快捷歌单")
                    .font(.headline)
                Spacer()
                Text("已选 \(state.playlists.filter(\.pinned).count) 个")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 14)
            .padding(.top, 12)

            if state.playlists.isEmpty {
                VStack(spacing: 8) {
                    Image(systemName: "music.note.list")
                        .font(.title2)
                        .foregroundStyle(.secondary)
                    Text("暂无自建歌单")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                    Button("前往自建歌单") {
                        state.navigateTo(.playlists)
                    }
                    .glassButtonStyle(prominent: true)
                    .controlSize(.small)
                }
                .frame(maxWidth: .infinity, minHeight: 140)
                .padding(.bottom, 12)
            } else {
                ScrollView {
                    VStack(spacing: 4) {
                        ForEach(state.playlists) { pl in
                            Button {
                                state.updatePlaylist(id: pl.id, pinned: !pl.pinned)
                            } label: {
                                HStack(spacing: 10) {
                                    Image(systemName: pl.pinned ? "checkmark.circle.fill" : "circle")
                                        .foregroundStyle(pl.pinned ? state.accentSwiftColor : .secondary)
                                    CoverArtView(url: pl.effectiveCoverUrl, size: 28, cornerRadius: 5)
                                    VStack(alignment: .leading, spacing: 1) {
                                        Text(pl.name)
                                            .font(.subheadline.weight(pl.pinned ? .semibold : .regular))
                                            .lineLimit(1)
                                        Text("\(pl.tracks.count) 首")
                                            .font(.caption2)
                                            .foregroundStyle(.secondary)
                                    }
                                    Spacer()
                                }
                                .padding(.horizontal, 10)
                                .padding(.vertical, 6)
                                .background(
                                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                                        .fill(pl.pinned ? state.accentSwiftColor.opacity(0.10) : Color.clear)
                                )
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, 10)
                    .padding(.bottom, 12)
                }
                .frame(maxHeight: 280)
            }
        }
        .frame(width: 280)
    }
}
