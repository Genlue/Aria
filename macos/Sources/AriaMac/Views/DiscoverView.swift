import SwiftUI

struct DiscoverView: View {
    @Environment(AriaAppState.self) private var state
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

    private let platforms = [("wy", "网易云"), ("tx", "QQ音乐"), ("kg", "酷狗"), ("kw", "酷我")]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                headerBar

                if let errorMessage {
                    statusCard(
                        title: "加载失败",
                        message: errorMessage,
                        systemImage: "exclamationmark.triangle.fill",
                        tint: .orange
                    ) {
                        retryCurrentView()
                    }
                }

                if let detail = openedPlaylist {
                    playlistDetailSection(detail)
                } else if !isLoading && hotPlaylists.isEmpty && charts.isEmpty && errorMessage == nil {
                    statusCard(
                        title: "暂无推荐内容",
                        message: "当前平台暂未返回热门歌单或排行榜数据",
                        systemImage: "music.note.list",
                        tint: .secondary
                    ) {
                        retryCurrentView()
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
            .padding(.horizontal, 24)
            .padding(.bottom, 24)
            .padding(.top, 16)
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
        HStack(spacing: 12) {
            Text("发现音乐")
                .font(.largeTitle.bold())
            Spacer()
            if errorMessage != nil || (!isLoading && hotPlaylists.isEmpty && charts.isEmpty) || openedPlaylist == nil {
                Button {
                    retryCurrentView()
                } label: {
                    Label("刷新", systemImage: "arrow.clockwise")
                }
                .buttonStyle(.bordered)
                .disabled(isLoading)
            }
            Picker("平台", selection: $source) {
                ForEach(platforms, id: \.0) { code, label in
                    Text(label).tag(code)
                }
            }
            .labelsHidden()
            .pickerStyle(.segmented)
            .frame(width: 300)
        }
    }

    private var hotPlaylistsSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("热门歌单")
                .font(.title2.bold())
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 14) {
                    ForEach(hotPlaylists) { pl in
                        HotPlaylistCard(playlist: pl, accentColor: state.accentSwiftColor) {
                            openPlaylist(pl.id)
                        }
                    }
                }
                .padding(.vertical, 4)
            }
        }
    }

    private var chartsSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("排行榜")
                    .font(.title2.bold())
                Spacer()
                if isLoading {
                    ProgressView().controlSize(.small)
                }
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(charts) { chart in
                        Button {
                            selectedChartId = chart.id
                            loadChartTracks(chart.id)
                        } label: {
                            Text(chart.name)
                                .font(.subheadline.weight(selectedChartId == chart.id ? .semibold : .regular))
                                .padding(.horizontal, 12)
                                .padding(.vertical, 6)
                                .background(
                                    selectedChartId == chart.id ? AnyShapeStyle(state.accentSwiftColor.opacity(0.2)) : AnyShapeStyle(.quaternary),
                                    in: Capsule()
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            if !chartTracks.isEmpty {
                HStack {
                    Button {
                        state.playTracks(chartTracks, startAt: 0)
                    } label: {
                        Label("播放全部 (\(chartTracks.count))", systemImage: "play.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    Spacer()
                }
                LazyVStack(spacing: 2) {
                    ForEach(Array(chartTracks.enumerated()), id: \.element.key) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(chartTracks, startAt: idx)
                        }
                    }
                }
            } else if !isLoading && !charts.isEmpty && errorMessage == nil {
                statusCard(
                    title: "榜单暂无曲目",
                    message: "当前排行榜暂未返回歌曲列表",
                    systemImage: "music.note",
                    tint: .secondary
                ) {
                    if !selectedChartId.isEmpty {
                        loadChartTracks(selectedChartId)
                    } else {
                        retryCurrentView()
                    }
                }
            }
        }
    }

    private func playlistDetailSection(_ detail: PlaylistDetail) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Button {
                playlistTask?.cancel()
                errorMessage = nil
                openedPlaylist = nil
            } label: {
                Label("返回发现", systemImage: "chevron.left")
            }
            .buttonStyle(.bordered)

            HStack(spacing: 18) {
                CoverArtView(url: detail.summary.coverUrl, size: 128, cornerRadius: 14)
                VStack(alignment: .leading, spacing: 8) {
                    Text(detail.summary.name)
                        .font(.title.bold())
                    Text("创建者：\(detail.summary.creator) · \(detail.tracks.count) 首曲目")
                        .foregroundStyle(.secondary)
                    Button {
                        state.playTracks(detail.tracks, startAt: 0)
                    } label: {
                        Label("播放歌单", systemImage: "play.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(detail.tracks.isEmpty)
                }
            }

            if detail.tracks.isEmpty {
                statusCard(
                    title: "歌单暂无曲目",
                    message: "未能获取到该歌单中的歌曲",
                    systemImage: "music.note.list",
                    tint: .secondary
                ) {
                    openPlaylist(detail.summary.id)
                }
            } else {
                LazyVStack(spacing: 2) {
                    ForEach(Array(detail.tracks.enumerated()), id: \.element.key) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(detail.tracks, startAt: idx)
                        }
                    }
                }
            }
        }
    }

    private func statusCard(
        title: String,
        message: String,
        systemImage: String,
        tint: Color,
        onRetry: @escaping () -> Void
    ) -> some View {
        HStack(spacing: 14) {
            Image(systemName: systemImage)
                .font(.title2)
                .foregroundStyle(tint)
            VStack(alignment: .leading, spacing: 4) {
                Text(title)
                    .font(.headline)
                Text(message)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
            Spacer()
            Button("重试", action: onRetry)
                .buttonStyle(.borderedProminent)
        }
        .padding(16)
        .background(.quaternary.opacity(0.45), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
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
    let playlist: PlaylistSummary
    let accentColor: Color
    let onOpen: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: onOpen) {
            VStack(alignment: .leading, spacing: 6) {
                ZStack(alignment: .bottomTrailing) {
                    CoverArtView(url: playlist.coverUrl, size: 140, cornerRadius: 12)
                        .scaleEffect(isHovering ? 1.03 : 1.0)
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay {
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .fill(.black.opacity(isHovering ? 0.18 : 0))
                        }

                    Image(systemName: "play.circle.fill")
                        .font(.system(size: 30))
                        .symbolRenderingMode(.palette)
                        .foregroundStyle(.white, accentColor)
                        .shadow(color: .black.opacity(0.35), radius: 6, y: 2)
                        .padding(8)
                        .opacity(isHovering ? 1 : 0)
                        .scaleEffect(isHovering ? 1.0 : 0.85)
                }
                .animation(.easeOut(duration: 0.18), value: isHovering)

                Text(playlist.name)
                    .font(.subheadline.weight(.medium))
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
                    .frame(width: 140, alignment: .leading)

                Text(playlist.creator.isEmpty ? "精选歌单" : playlist.creator)
                    .font(.caption)
                    .foregroundStyle(.secondary)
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
