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
                                    .frame(height: 94)
                                    .allowsHitTesting(false)
                            }
                            .modifier(ImmersiveBackgroundDepthModifier(progress: morphProgress))

                        GlassScrollEdgeVeil(style: .soft, position: .bottom, height: 92)
                            .allowsHitTesting(false)
                            .opacity(Double(1.0 - min(1.0, max(0.0, morphProgress * 3.0))))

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
                                    GlassIcon(GlassGeneratedTokens.IconKey.chevronLeft, size: 13)
                                }
                                .disabled(!state.canGoBack)
                                .help("后退")

                                Button {
                                    state.goForward()
                                } label: {
                                    GlassIcon(GlassGeneratedTokens.IconKey.chevronRight, size: 13)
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
                                    GlassIcon(GlassGeneratedTokens.IconKey.sparkles, size: 14)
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
                    HStack(spacing: GlassSpacing.s3) {
                        GlassIcon(GlassGeneratedTokens.IconKey.info, size: 14, color: theme.colors.accent)
                        Text(toast)
                            .font(GlassTypography.bodyMedium)
                            .foregroundStyle(theme.colors.textPrimary)
                    }
                    .padding(.horizontal, GlassSpacing.s7)
                    .padding(.vertical, GlassSpacing.s4)
                    .glassSurface(.toast, in: Capsule(style: .circular))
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
                .tint(theme.colors.accent)
        }
        .sheet(item: $bindable.fallbackPickerTrack) { track in
            FallbackPickerSheet(track: track)
                .environment(state)
                .tint(theme.colors.accent)
        }
        .sheet(item: $editingSidebarPlaylist) { pl in
            EditPlaylistSheet(playlist: pl)
                .environment(state)
                .tint(theme.colors.accent)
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
                    HStack(spacing: GlassSpacing.s5) {
                        AriaBrandMarkView(size: 32)
                        VStack(alignment: .leading, spacing: 1) {
                            Text("Aria")
                                .font(GlassTypography.subheadline.weight(.bold))
                                .foregroundStyle(theme.colors.textPrimary)
                            Text("v\(AriaAppInfo.currentVersion)")
                                .font(GlassTypography.caption)
                                .foregroundStyle(theme.colors.textSecondary)
                        }
                    }
                    .padding(.vertical, GlassSpacing.s1)
                }
                .buttonStyle(.plain)
                .listRowBackground(Color.clear)
            }

            GlassNavSection("音乐") {
                sidebarRow(.discover)
                sidebarRow(.search)
            }
            GlassNavSection("我的音乐库") {
                sidebarRow(.favorites)
                sidebarRow(.playlists)
                sidebarRow(.stats)
                sidebarRow(.local)
            }
            if !quickPlaylists.isEmpty {
                GlassNavSection("快捷歌单") {
                    ForEach(quickPlaylists) { pl in
                        let isSelected = activeSidebarSelection == .playlist(pl.id)
                        Button {
                            state.navigateTo(.playlists, playlistId: pl.id)
                        } label: {
                            GlassNavItem(
                                pl.name,
                                systemImage: "pin.fill",
                                badge: "\(pl.tracks.count)",
                                isSelected: isSelected
                            )
                        }
                        .buttonStyle(.plain)
                        .listRowBackground(Color.clear)
                        .listRowInsets(EdgeInsets(top: 1, leading: GlassSpacing.s3, bottom: 1, trailing: GlassSpacing.s3))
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
            GlassNavSection("系统") {
                sidebarRow(.sources)
                sidebarRow(.settings)
            }
        }
        .listStyle(.sidebar)
        .tint(theme.colors.accent)
        .safeAreaInset(edge: .bottom) {
            if let info = state.updateInfo, info.hasUpdate {
                sidebarUpdateBanner(info: info)
            }
        }
        .navigationSplitViewColumnWidth(
            min: GlassMetrics.navWidthMin,
            ideal: GlassMetrics.navWidth,
            max: 260
        )
    }

    @ViewBuilder
    private func sidebarUpdateBanner(info: UpdateInfo) -> some View {
        Button {
            state.navigateTo(.settings)
        } label: {
            HStack(spacing: GlassSpacing.s3) {
                GlassIcon(systemName: "arrow.down.circle.fill", size: 14, weight: .medium, color: theme.colors.accent)
                Text("有新版本 v\(info.latestVersion)")
                    .font(GlassTypography.caption.weight(.medium))
                    .foregroundStyle(theme.colors.textPrimary)
                    .lineLimit(1)
                Spacer(minLength: GlassSpacing.s2)
                GlassIcon(GlassGeneratedTokens.IconKey.chevronRight, size: 11, color: theme.colors.textTertiary)
            }
            .padding(.horizontal, GlassSpacing.s5)
            .padding(.vertical, GlassSpacing.s3)
            .glassSurface(.capsule, in: Capsule(style: .circular), interactive: true)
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
            GlassNavItem(
                page.title,
                systemImage: page.systemImage,
                isSelected: isSelected
            )
        }
        .buttonStyle(.plain)
        .listRowBackground(Color.clear)
        .listRowInsets(EdgeInsets(top: 1, leading: GlassSpacing.s3, bottom: 1, trailing: GlassSpacing.s3))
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
    @Environment(\.glassTheme) private var theme
    var morphProgress: CGFloat = 0
    var onDragChanged: ((CGFloat) -> Void)? = nil
    var onDragEnded: ((CGFloat, CGFloat) -> Void)? = nil
    @State private var isScrubbing = false
    @State private var scrubMs: Double = 0
    @State private var isHoveringCover = false
    @State private var dragOffsetY: CGFloat = 0

    // Concentric outer/inner radii: bar outer = radii.lg (22), vertical padding = s5 (10) => cover = 12.
    private var barShape: GlassConcentricShape {
        GlassConcentricShape(outerRadius: theme.radii.lg)
    }

    private var innerCoverRadius: CGFloat {
        max(theme.radii.xs, theme.radii.lg - GlassSpacing.s5)
    }

    private var displayedMs: Double {
        isScrubbing ? scrubMs : Double(state.currentMs)
    }

    var body: some View {
        HStack(spacing: GlassSpacing.s6) {
            // Left Zone: Track Info & Cover
            HStack(spacing: GlassSpacing.s5) {
                ZStack {
                    CoverArtView(url: state.currentTrack?.coverUrl, size: 46, cornerRadius: innerCoverRadius)
                    if state.currentTrack != nil && isHoveringCover {
                        RoundedRectangle(cornerRadius: innerCoverRadius, style: .continuous)
                            .fill(Color.black.opacity(0.42))
                        GlassIcon(GlassGeneratedTokens.IconKey.chevronUp, size: 13, color: .white)
                    }
                }
                .frame(width: 46, height: 46)
                .contentShape(RoundedRectangle(cornerRadius: innerCoverRadius, style: .continuous))
                .onHover { isHoveringCover = $0 }
                .onTapGesture { openNowPlaying() }
                .help(state.currentTrack != nil ? "打开沉浸播放页 (Cmd+L)" : "")

                VStack(alignment: .leading, spacing: GlassSpacing.s1 + 1) {
                    HStack(spacing: GlassSpacing.s2) {
                        Text(state.currentTrack?.name ?? "Aria 音乐")
                            .font(GlassTypography.subheadline.weight(.semibold))
                            .foregroundStyle(theme.colors.textPrimary)
                            .lineLimit(1)
                            .truncationMode(.tail)

                        if let track = state.currentTrack {
                            PlatformSourceBadge(
                                source: track.source,
                                branded: true,
                                highlighted: true
                            )
                            .layoutPriority(1)
                        }

                        if let qualityLabel = state.activeQualityLabel, state.currentTrack != nil {
                            GlassBadge(qualityLabel, variant: .default)
                                .layoutPriority(1)
                        }
                    }
                    Text(state.currentTrack?.artist ?? "选择一首歌曲开始聆听")
                        .font(GlassTypography.callout)
                        .foregroundStyle(theme.colors.textSecondary)
                        .lineLimit(1)
                        .truncationMode(.tail)
                }
                .contentShape(Rectangle())
                .onTapGesture { openNowPlaying() }

                if let track = state.currentTrack {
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
                }

                Spacer(minLength: 0)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
            .onTapGesture { openNowPlaying() }

            // Center Zone: Playback Controls + Progress Slider (strictly circular 1:1 controls)
            VStack(spacing: GlassSpacing.s2) {
                HStack(spacing: GlassSpacing.s6) {
                    Button { state.cyclePlayMode() } label: {
                        Image(systemName: state.playMode.systemImage)
                            .font(.callout)
                            .foregroundStyle(theme.colors.textSecondary)
                            .frame(width: 26, height: 26)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help(state.playMode.label)

                    Button { state.playPrev() } label: {
                        GlassIcon(GlassGeneratedTokens.MediaIconKey.skipBack, size: 15, color: theme.colors.textPrimary)
                            .frame(width: 28, height: 28)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help("上一首 (Cmd+←)")

                    Button { state.togglePlay() } label: {
                        ZStack {
                            Circle()
                                .fill(state.currentTrack != nil ? theme.colors.accent : theme.colors.surfaceControl)
                            if state.isLoadingStream {
                                GlassSpinner(size: 14)
                            } else {
                                GlassIcon(
                                    state.isPlaying
                                        ? GlassGeneratedTokens.IconKey.pause
                                        : GlassGeneratedTokens.IconKey.play,
                                    size: 15,
                                    color: state.currentTrack != nil ? theme.colors.textOnAccent : theme.colors.textPrimary
                                )
                            }
                        }
                        .frame(width: 34, height: 34)
                        .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help("播放 / 暂停 (Space)")

                    Button { state.playNext() } label: {
                        GlassIcon(GlassGeneratedTokens.MediaIconKey.skipForward, size: 15, color: theme.colors.textPrimary)
                            .frame(width: 28, height: 28)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .help("下一首 (Cmd+→)")

                    Button { openNowPlaying() } label: {
                        GlassIcon(
                            GlassGeneratedTokens.MediaIconKey.lyrics,
                            size: 14,
                            color: state.nowPlayingOpen ? theme.colors.accent : theme.colors.textSecondary
                        )
                        .frame(width: 26, height: 26)
                        .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .disabled(state.currentTrack == nil)
                    .help("沉浸播放与歌词 (Cmd+L)")
                }

                HStack(spacing: GlassSpacing.s3) {
                    Text(AriaFormatting.formatDuration(UInt64(max(0, displayedMs))))
                        .font(GlassTypography.caption)
                        .monospacedDigit()
                        .foregroundStyle(theme.colors.textSecondary)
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
                        .font(GlassTypography.caption)
                        .monospacedDigit()
                        .foregroundStyle(theme.colors.textSecondary)
                        .frame(width: 38, alignment: .leading)
                }
            }
            .fixedSize(horizontal: true, vertical: false)

            // Right Zone: EQ + Volume + Queue
            HStack(spacing: GlassSpacing.s3) {
                Spacer(minLength: 0)

                Button {
                    state.eqPopoverOpen.toggle()
                } label: {
                    GlassIcon(
                        GlassGeneratedTokens.IconKey.sliders,
                        size: 14,
                        color: (state.eqPopoverOpen || state.eqPreset != "flat") ? theme.colors.accent : theme.colors.textSecondary
                    )
                    .frame(width: 28, height: 28)
                    .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help("调音器 / 均衡器")
                .popover(isPresented: Binding(get: { state.eqPopoverOpen }, set: { state.eqPopoverOpen = $0 })) {
                    EqPopoverView()
                        .environment(state)
                        .tint(theme.colors.accent)
                }

                Button { state.toggleMute() } label: {
                    GlassIcon(
                        state.isMuted || state.volume == 0
                            ? GlassGeneratedTokens.IconKey.volumeX
                            : GlassGeneratedTokens.IconKey.volume2,
                        size: 14,
                        color: state.isMuted ? theme.colors.accent : theme.colors.textSecondary
                    )
                    .frame(width: 28, height: 28)
                    .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .help(state.isMuted ? "取消静音 (Cmd+M)" : "静音 (Cmd+M)")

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
                .frame(width: 82)

                Button {
                    state.queuePopoverOpen.toggle()
                } label: {
                    HStack(spacing: GlassSpacing.s2) {
                        GlassIcon(
                            GlassGeneratedTokens.IconKey.list,
                            size: 14,
                            color: state.queuePopoverOpen ? theme.colors.accent : theme.colors.textSecondary
                        )
                        if !state.queue.isEmpty {
                            Text("\(state.queue.count)")
                                .font(GlassTypography.caption.weight(.semibold))
                                .monospacedDigit()
                                .foregroundStyle(state.queuePopoverOpen ? theme.colors.accent : theme.colors.textSecondary)
                                .padding(.horizontal, GlassSpacing.s2 + 1)
                                .padding(.vertical, 1)
                                .background(
                                    state.queuePopoverOpen
                                        ? theme.colors.accentSoft
                                        : theme.colors.surfaceControl,
                                    in: Capsule(style: .circular)
                                )
                        }
                    }
                    .padding(.horizontal, GlassSpacing.s2)
                    .frame(height: 28)
                    .contentShape(Capsule(style: .circular))
                }
                .buttonStyle(.plain)
                .help("播放队列")
                .popover(isPresented: Binding(get: { state.queuePopoverOpen }, set: { state.queuePopoverOpen = $0 })) {
                    QueuePopoverView()
                        .environment(state)
                        .tint(theme.colors.accent)
                }
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
            .contentShape(Rectangle())
            .onTapGesture { openNowPlaying() }
        }
        .padding(.horizontal, GlassSpacing.s6)
        .padding(.vertical, GlassSpacing.s5)
        .background {
            Color.clear
                .contentShape(barShape)
                .onTapGesture { openNowPlaying() }
                .gesture(expandDragGesture)
        }
        .frame(maxWidth: 980)
        .contentShape(barShape)
        .glassSurface(.dock, in: barShape, interactive: true)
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
        let radius = GlassGeneratedTokens.Radii.lg * (1 - p)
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
    @Environment(\.glassTheme) private var theme
    let url: String?
    let size: CGFloat
    var cornerRadius: CGFloat = GlassGeneratedTokens.Radii.xs
    /// When `true`, strictly renders a geometric pure `Circle()` (never a squircle).
    var isCircular: Bool = false

    var body: some View {
        let clipContent = Group {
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

        if isCircular {
            clipContent.clipShape(Circle())
        } else {
            clipContent.clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
        }
    }

    private var placeholder: some View {
        ZStack {
            if isCircular {
                Circle().fill(theme.colors.surfaceWell)
            } else {
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .fill(theme.colors.surfaceWell)
            }
            GlassIcon(
                GlassGeneratedTokens.MediaIconKey.music,
                size: max(12, size * 0.36),
                color: theme.colors.textSecondary
            )
        }
    }
}

struct TrackRowView: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.glassTheme) private var theme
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
        HStack(spacing: GlassSpacing.s6) {
            if let index {
                Text("\(index + 1)")
                    .font(GlassTypography.caption)
                    .monospacedDigit()
                    .foregroundStyle(isCurrent ? theme.colors.accent : theme.colors.textSecondary)
                    .frame(width: 26, alignment: .trailing)
            }

            ZStack {
                CoverArtView(url: track.coverUrl, size: 40, cornerRadius: theme.radii.xs)
                if isHovering {
                    RoundedRectangle(cornerRadius: theme.radii.xs, style: .continuous)
                        .fill(Color.black.opacity(0.45))
                    GlassIcon(
                        (isCurrent && state.isPlaying)
                            ? GlassGeneratedTokens.IconKey.pause
                            : GlassGeneratedTokens.IconKey.play,
                        size: 13,
                        color: .white
                    )
                }
            }
            .frame(width: 40, height: 40)
            .contentShape(RoundedRectangle(cornerRadius: theme.radii.xs, style: .continuous))
            .onTapGesture {
                if isCurrent {
                    state.togglePlay()
                } else {
                    onPlay()
                }
            }

            VStack(alignment: .leading, spacing: GlassSpacing.s1) {
                HStack(spacing: GlassSpacing.s3) {
                    Text(track.name)
                        .font(GlassTypography.body.weight(isCurrent ? .semibold : .regular))
                        .foregroundStyle(isCurrent ? theme.colors.accent : theme.colors.textPrimary)
                        .lineLimit(1)
                        .truncationMode(.tail)

                    PlatformSourceBadge(source: track.source, branded: true)
                        .layoutPriority(1)
                }
                Text(track.album.isEmpty ? track.artist : "\(track.artist) · \(track.album)")
                    .font(GlassTypography.caption)
                    .foregroundStyle(theme.colors.textSecondary)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }

            Spacer(minLength: GlassSpacing.s4)

            if let trailingBadge {
                GlassBadge(trailingBadge, variant: .default)
                    .layoutPriority(1)
            }

            Text(track.durationMs > 0 ? AriaFormatting.formatDuration(track.durationMs) : "--:--")
                .font(GlassTypography.caption)
                .monospacedDigit()
                .foregroundStyle(theme.colors.textSecondary)
                .layoutPriority(1)

            Button { state.toggleFavorite(track) } label: {
                GlassIcon(
                    state.isFavorite(track)
                        ? GlassGeneratedTokens.MediaIconKey.heartFilled
                        : GlassGeneratedTokens.IconKey.heart,
                    size: 14,
                    color: state.isFavorite(track) ? .pink : theme.colors.textSecondary
                )
                .frame(width: 26, height: 26)
                .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .help(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢")
        }
        .padding(.horizontal, GlassSpacing.s4)
        .padding(.vertical, GlassSpacing.s3 - 1)
        .background(
            RoundedRectangle(cornerRadius: theme.radii.xs, style: .continuous)
                .fill(isCurrent ? theme.colors.accentSoft : (isHovering ? theme.colors.surfaceHover : Color.clear))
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
    @Environment(\.glassTheme) private var theme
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
                Capsule(style: .circular)
                    .fill(theme.colors.surfaceControl)
                    .frame(width: trackWidth, height: geo.size.height - thumbSize)

                Capsule(style: .circular)
                    .fill(theme.colors.lineStrong)
                    .frame(width: 11, height: 1.5)
                    .position(x: geo.size.width / 2, y: zeroY)

                if abs(value) > 0.01 {
                    Capsule(style: .circular)
                        .fill(accentColor)
                        .frame(width: trackWidth, height: fillHeight)
                        .position(x: geo.size.width / 2, y: fillTop + fillHeight / 2)
                }

                Circle()
                    .fill(theme.colors.surfaceControlSolid)
                    .frame(width: thumbSize, height: thumbSize)
                    .overlay(
                        Circle()
                            .strokeBorder(abs(value) > 0.01 ? accentColor : theme.colors.lineStrong, lineWidth: 1.5)
                    )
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
