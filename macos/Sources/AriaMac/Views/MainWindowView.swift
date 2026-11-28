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
                        .shadow(radius: 12)
                        .padding(.bottom, 96)
                }
                .transition(.opacity.combined(with: .move(edge: .bottom)))
                .zIndex(20)
            }
        }
        .animation(.spring(response: 0.34, dampingFraction: 0.88), value: state.nowPlayingOpen)
        .sheet(item: $bindable.playlistPickerTrack) { track in
            PlaylistPickerSheet(track: track)
                .environment(state)
        }
        .sheet(item: $bindable.fallbackPickerTrack) { track in
            FallbackPickerSheet(track: track)
                .environment(state)
        }
    }

    private var sidebar: some View {
        @Bindable var bindable = state
        return List(selection: $bindable.selectedPage) {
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
            if !state.playlists.isEmpty {
                Section("快捷歌单") {
                    ForEach(state.playlists.prefix(8)) { pl in
                        Button {
                            state.selectedPlaylistId = pl.id
                            state.selectedPage = .playlists
                        } label: {
                            Label(pl.name, systemImage: pl.pinned ? "pin.fill" : "music.note.list")
                                .lineLimit(1)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            Section("系统") {
                sidebarRow(.sources)
                sidebarRow(.settings)
            }
        }
        .listStyle(.sidebar)
        .navigationSplitViewColumnWidth(min: 190, ideal: 220, max: 260)
    }

    private func sidebarRow(_ page: AppSidebarPage) -> some View {
        Label(page.title, systemImage: page.systemImage)
            .tag(page)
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

    var body: some View {
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 16) {
                // Track info + cover
                HStack(spacing: 12) {
                    CoverArtView(url: state.currentTrack?.coverUrl, size: 48, cornerRadius: 8)
                        .onTapGesture {
                            if state.currentTrack != nil { state.nowPlayingOpen = true }
                        }

                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 6) {
                            Text(state.currentTrack?.name ?? "Aria 音乐")
                                .font(.headline)
                                .lineLimit(1)
                            if let q = state.activeQualityLabel {
                                Text(q)
                                    .font(.caption2.weight(.semibold))
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(.quaternary, in: Capsule())
                            }
                        }
                        Text(state.currentTrack?.artist ?? "选择一首歌曲开始聆听")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                    }
                    .frame(minWidth: 160, maxWidth: 240, alignment: .leading)

                    if let track = state.currentTrack {
                        Button {
                            state.toggleFavorite(track)
                        } label: {
                            Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                                .foregroundStyle(state.isFavorite(track) ? .red : .secondary)
                        }
                        .buttonStyle(.borderless)
                    }
                }

                Spacer()

                // Center playback controls + progress bar
                VStack(spacing: 5) {
                    HStack(spacing: 18) {
                        Button { state.cyclePlayMode() } label: {
                            Image(systemName: state.playMode.systemImage)
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.borderless)
                        .help(state.playMode.label)

                        Button { state.playPrev() } label: {
                            Image(systemName: "backward.fill")
                                .font(.title3)
                        }
                        .buttonStyle(.borderless)

                        Button { state.togglePlay() } label: {
                            Group {
                                if state.isLoadingStream {
                                    ProgressView().controlSize(.small)
                                } else {
                                    Image(systemName: state.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                                        .font(.system(size: 32))
                                }
                            }
                            .frame(width: 34, height: 34)
                        }
                        .buttonStyle(.borderless)

                        Button { state.playNext() } label: {
                            Image(systemName: "forward.fill")
                                .font(.title3)
                        }
                        .buttonStyle(.borderless)

                        Button {
                            if state.currentTrack != nil { state.nowPlayingOpen = true }
                        } label: {
                            Image(systemName: "quote.bubble")
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.borderless)
                        .help("沉浸播放与歌词")
                    }

                    HStack(spacing: 8) {
                        Text(AriaFormatting.formatDuration(state.currentMs))
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                            .frame(width: 42, alignment: .trailing)

                        Slider(
                            value: Binding(
                                get: { Double(state.currentMs) },
                                set: { state.seek(ms: UInt64($0)) }
                            ),
                            in: 0...Double(max(state.durationMs, 1))
                        )
                        .controlSize(.mini)
                        .frame(width: 280)

                        Text(AriaFormatting.formatDuration(state.durationMs))
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                            .frame(width: 42, alignment: .leading)
                    }
                }

                Spacer()

                // Right volume + queue
                HStack(spacing: 10) {
                    Button { state.toggleMute() } label: {
                        Image(systemName: state.isMuted || state.volume == 0 ? "speaker.slash.fill" : "speaker.wave.2.fill")
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.borderless)

                    Slider(
                        value: Binding(get: { state.isMuted ? 0 : state.volume }, set: { state.setVolume($0) }),
                        in: 0...1
                    )
                    .controlSize(.mini)
                    .frame(width: 88)

                    Button {
                        state.queuePopoverOpen.toggle()
                    } label: {
                        Image(systemName: "list.bullet")
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.borderless)
                    .popover(isPresented: Binding(get: { state.queuePopoverOpen }, set: { state.queuePopoverOpen = $0 })) {
                        QueuePopoverView().environment(state)
                    }
                }
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 10)
            .background(.ultraThinMaterial)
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

    var isCurrent: Bool { state.currentTrack?.key == track.key }

    var body: some View {
        HStack(spacing: 12) {
            if let index {
                Text("\(index + 1)")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(isCurrent ? state.accentSwiftColor : .secondary)
                    .frame(width: 26, alignment: .trailing)
            }
            CoverArtView(url: track.coverUrl, size: 40, cornerRadius: 6)

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(track.name)
                        .font(.body.weight(isCurrent ? .semibold : .regular))
                        .foregroundStyle(isCurrent ? state.accentSwiftColor : .primary)
                        .lineLimit(1)
                    Text(AriaFormatting.sourceLabel(track.source))
                        .font(.caption2)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
                        .foregroundStyle(.secondary)
                }
                Text(track.album.isEmpty ? track.artist : "\(track.artist) · \(track.album)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer()

            Text(track.durationMs > 0 ? AriaFormatting.formatDuration(track.durationMs) : "--:--")
                .font(.caption.monospacedDigit())
                .foregroundStyle(.secondary)

            Button { state.toggleFavorite(track) } label: {
                Image(systemName: state.isFavorite(track) ? "heart.fill" : "heart")
                    .foregroundStyle(state.isFavorite(track) ? .red : .secondary)
            }
            .buttonStyle(.borderless)
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { onPlay() }
        .contextMenu {
            Button("播放") { onPlay() }
            Button("下一首播放") { state.enqueueNext(track) }
            Divider()
            Button(state.isFavorite(track) ? "取消喜欢" : "添加到我喜欢") { state.toggleFavorite(track) }
            Button("添加到歌单…") { state.playlistPickerTrack = track }
            if track.source != "local" {
                Button("跨源换源匹配…") { state.openFallbackPicker(for: track) }
                Button("下载到本地") { state.downloadTrack(track) }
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
