import GlassDesign
import SwiftUI

struct DiscoverView: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.glassTheme) private var theme
    @State private var source = "wy"
    @State private var hotPlaylists: [PlaylistSummary] = []
    @State private var charts: [ChartInfo] = []
    @State private var selectedChartId = ""
    @State private var chartTracks: [Track] = []
    @State private var openedPlaylist: PlaylistDetail? = nil
    @State private var isLoading = false
    @State private var errorMessage: String? = nil
    @State private var refreshNonce = 0
    @State private var chartTask: Task<Void, Never>? = nil
    @State private var playlistTask: Task<Void, Never>? = nil

    private let platforms: [PlatformSourceOption] = [
        .init(id: "wy", label: "网易云"),
        .init(id: "tx", label: "QQ音乐"),
        .init(id: "kg", label: "酷狗"),
        .init(id: "kw", label: "酷我"),
    ]

    var body: some View {
        GlassScreen(
            heading: "发现音乐",
            description: "支持网易云、QQ音乐、酷狗、酷我热门歌单与官方排行榜"
        ) {
            headerBar

            if let errorMessage {
                GlassErrorState(
                    title: "加载失败",
                    message: errorMessage,
                    retryLabel: "重试",
                    onRetry: retryCurrentView
                )
            }

            if let detail = openedPlaylist {
                playlistDetailSection(detail)
            } else if !isLoading && hotPlaylists.isEmpty && charts.isEmpty && errorMessage == nil {
                GlassEmptyState(
                    icon: GlassGeneratedTokens.IconKey.compass,
                    title: "暂无推荐内容",
                    description: "当前平台暂未返回热门歌单或排行榜数据"
                ) {
                    GlassButton("刷新", icon: GlassGeneratedTokens.IconKey.refreshCw, variant: .primary) {
                        retryCurrentView()
                    }
                }
            } else {
                if !hotPlaylists.isEmpty {
                    hotPlaylistsSection
                }
                if !charts.isEmpty || isLoading {
                    chartsSection
                }
            }
        }
        .task(id: "\(source)-\(refreshNonce)") {
            await loadSourceData()
        }
        .onDisappear {
            chartTask?.cancel()
            playlistTask?.cancel()
        }
    }

    private var headerBar: some View {
        HStack(spacing: GlassSpacing.s4) {
            PlatformSourceSegmented(
                options: platforms,
                selection: $source,
                branded: true
            )
            Spacer()
            if errorMessage != nil || (!isLoading && hotPlaylists.isEmpty && charts.isEmpty) || openedPlaylist == nil {
                Button {
                    retryCurrentView()
                } label: {
                    Label("刷新", systemImage: "arrow.clockwise")
                }
                .glassButtonStyle()
                .disabled(isLoading)
            }
        }
    }

    private var hotPlaylistsSection: some View {
        GlassSection("热门歌单", subtitle: "点击任意歌单卡片查看曲目", showsDivider: !charts.isEmpty || isLoading) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: GlassSpacing.s5) {
                    ForEach(hotPlaylists) { pl in
                        HotPlaylistCard(playlist: pl, accentColor: theme.colors.accent) {
                            openPlaylist(pl.id)
                        }
                    }
                }
                .padding(.vertical, GlassSpacing.s1)
            }
        }
    }

    private var chartsSection: some View {
        GlassSection("排行榜", showsDivider: false) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: GlassSpacing.s2) {
                    ForEach(charts) { chart in
                        GlassChip(
                            chart.name,
                            selected: selectedChartId == chart.id,
                            size: .md,
                            onTap: {
                                selectedChartId = chart.id
                                loadChartTracks(chart.id)
                            }
                        )
                    }
                }
            }

            let chartState: GlassLoadableState<[Track]> = {
                if isLoading && chartTracks.isEmpty { return .loading }
                if chartTracks.isEmpty { return .empty }
                return .ready(chartTracks)
            }()

            GlassLoadable(
                state: chartState,
                emptyTitle: "榜单暂无曲目",
                emptyDescription: "当前排行榜暂未返回歌曲列表",
                onRetry: {
                    if !selectedChartId.isEmpty {
                        loadChartTracks(selectedChartId)
                    } else {
                        retryCurrentView()
                    }
                }
            ) { tracks in
                VStack(alignment: .leading, spacing: GlassSpacing.s3) {
                    HStack {
                        Button {
                            state.playTracks(tracks, startAt: 0)
                        } label: {
                            Label("播放全部 (\(tracks.count))", systemImage: "play.fill")
                        }
                        .glassButtonStyle(prominent: true)
                        Spacer()
                    }
                    LazyVStack(spacing: 2) {
                        ForEach(Array(tracks.enumerated()), id: \.element.key) { idx, track in
                            TrackRowView(track: track, index: idx) {
                                state.playTracks(tracks, startAt: idx)
                            }
                        }
                    }
                }
            }
        }
    }

    private func playlistDetailSection(_ detail: PlaylistDetail) -> some View {
        GlassSection(
            detail.summary.name,
            subtitle: "创建者：\(detail.summary.creator) · \(detail.tracks.count) 首曲目",
            showsDivider: false
        ) {
            HStack(spacing: GlassSpacing.s4) {
                CoverArtView(url: detail.summary.coverUrl, size: 112, cornerRadius: theme.radii.md)
                VStack(alignment: .leading, spacing: GlassSpacing.s3) {
                    HStack(spacing: GlassSpacing.s3) {
                        Button {
                            playlistTask?.cancel()
                            errorMessage = nil
                            openedPlaylist = nil
                        } label: {
                            Label("返回发现", systemImage: "chevron.left")
                        }
                        .glassButtonStyle()

                        Button {
                            state.playTracks(detail.tracks, startAt: 0)
                        } label: {
                            Label("播放歌单", systemImage: "play.fill")
                        }
                        .glassButtonStyle(prominent: true)
                        .disabled(detail.tracks.isEmpty)
                    }
                }
                Spacer()
            }

            GlassLoadable(
                state: detail.tracks.isEmpty ? .empty : .ready(detail.tracks),
                emptyTitle: "歌单暂无曲目",
                emptyDescription: "未能获取到该歌单中的歌曲",
                onRetry: { openPlaylist(detail.summary.id) }
            ) { tracks in
                LazyVStack(spacing: 2) {
                    ForEach(Array(tracks.enumerated()), id: \.element.key) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(tracks, startAt: idx)
                        }
                    }
                }
            }
        }
    }

    private func retryCurrentView() {
        if let detail = openedPlaylist {
            openPlaylist(detail.summary.id)
        } else {
            refreshNonce += 1
        }
    }

    private func loadSourceData() async {
        chartTask?.cancel()
        chartTask = nil
        playlistTask?.cancel()
        playlistTask = nil

        let currentSource = source
        openedPlaylist = nil
        errorMessage = nil
        isLoading = true
        defer {
            if !Task.isCancelled {
                isLoading = false
            }
        }

        async let plsTask = state.musicEngine.getHotPlaylists(source: currentSource, page: 1, limit: 12)
        async let chartsTask = state.musicEngine.getCharts(source: currentSource)

        var errors: [String] = []
        var loadedPlaylists: [PlaylistSummary] = []
        var loadedCharts: [ChartInfo] = []

        do {
            loadedPlaylists = try await plsTask
        } catch is CancellationError {
            return
        } catch {
            errors.append("热门歌单加载失败：\(error.localizedDescription)")
        }

        do {
            loadedCharts = try await chartsTask
        } catch is CancellationError {
            return
        } catch {
            errors.append("排行榜加载失败：\(error.localizedDescription)")
        }

        guard !Task.isCancelled, source == currentSource else { return }

        hotPlaylists = loadedPlaylists
        charts = loadedCharts

        if let first = loadedCharts.first {
            selectedChartId = first.id
            do {
                let res = try await state.musicEngine.getChartTracks(source: currentSource, chartId: first.id, page: 1, limit: 50)
                guard !Task.isCancelled, source == currentSource else { return }
                chartTracks = res.tracks
            } catch is CancellationError {
                return
            } catch {
                guard !Task.isCancelled, source == currentSource else { return }
                chartTracks = []
                errors.append("榜单曲目加载失败：\(error.localizedDescription)")
            }
        } else {
            selectedChartId = ""
            chartTracks = []
        }

        errorMessage = errors.isEmpty ? nil : errors.joined(separator: "\n")
    }

    private func loadChartTracks(_ chartId: String) {
        chartTask?.cancel()
        let currentSource = source
        errorMessage = nil
        isLoading = true

        chartTask = Task {
            defer {
                if !Task.isCancelled {
                    isLoading = false
                }
            }
            do {
                let res = try await state.musicEngine.getChartTracks(source: currentSource, chartId: chartId, page: 1, limit: 50)
                guard !Task.isCancelled, source == currentSource, selectedChartId == chartId else { return }
                chartTracks = res.tracks
            } catch is CancellationError {
                return
            } catch {
                guard !Task.isCancelled, source == currentSource else { return }
                chartTracks = []
                errorMessage = "加载排行榜失败：\(error.localizedDescription)"
            }
        }
    }

    private func openPlaylist(_ id: String) {
        playlistTask?.cancel()
        let currentSource = source
        errorMessage = nil
        isLoading = true

        playlistTask = Task {
            defer {
                if !Task.isCancelled {
                    isLoading = false
                }
            }
            do {
                let detail = try await state.musicEngine.getPlaylistTracks(source: currentSource, playlistId: id)
                guard !Task.isCancelled, source == currentSource else { return }
                openedPlaylist = detail
            } catch is CancellationError {
                return
            } catch {
                guard !Task.isCancelled, source == currentSource else { return }
                errorMessage = "加载歌单失败：\(error.localizedDescription)"
            }
        }
    }
}

private struct HotPlaylistCard: View {
    @Environment(\.glassTheme) private var theme
    let playlist: PlaylistSummary
    let accentColor: Color
    let onOpen: () -> Void

    @State private var isHovering = false

    var body: some View {
        let cardRadius = theme.radii.sm
        Button(action: onOpen) {
            VStack(alignment: .leading, spacing: GlassSpacing.s3) {
                ZStack(alignment: .bottomTrailing) {
                    CoverArtView(url: playlist.coverUrl, size: 140, cornerRadius: cardRadius)
                        .scaleEffect(isHovering ? 1.03 : 1.0)
                        .clipShape(RoundedRectangle(cornerRadius: cardRadius, style: .continuous))
                        .overlay {
                            RoundedRectangle(cornerRadius: cardRadius, style: .continuous)
                                .fill(Color.black.opacity(isHovering ? 0.18 : 0))
                        }

                    ZStack {
                        Circle()
                            .fill(accentColor)
                            .frame(width: 30, height: 30)
                        GlassIcon(GlassGeneratedTokens.IconKey.play, size: 13, color: theme.colors.textOnAccent)
                    }
                    .padding(GlassSpacing.s4)
                    .opacity(isHovering ? 1 : 0)
                    .scaleEffect(isHovering ? 1.0 : 0.85)
                }
                .animation(.easeOut(duration: GlassMotion.dur1 + 0.06), value: isHovering)

                Text(playlist.name)
                    .font(GlassTypography.subheadline.weight(.medium))
                    .foregroundStyle(theme.colors.textPrimary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
                    .frame(width: 140, alignment: .leading)

                Text(playlist.creator.isEmpty ? "精选歌单" : playlist.creator)
                    .font(GlassTypography.caption)
                    .foregroundStyle(theme.colors.textSecondary)
                    .lineLimit(1)
                    .frame(width: 140, alignment: .leading)
            }
            .frame(width: 140, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            isHovering = hovering
        }
    }
}
