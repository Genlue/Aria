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

    private let platforms = [("wy", "网易云"), ("tx", "QQ音乐"), ("kg", "酷狗"), ("kw", "酷我")]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                HStack {
                    Text("发现音乐")
                        .font(.largeTitle.bold())
                    Spacer()
                    Picker("平台", selection: $source) {
                        ForEach(platforms, id: \.0) { code, label in
                            Text(label).tag(code)
                        }
                    }
                    .pickerStyle(.segmented)
                    .frame(width: 300)
                }

                if let detail = openedPlaylist {
                    playlistDetailSection(detail)
                } else {
                    hotPlaylistsSection
                    chartsSection
                }
            }
            .padding(24)
        }
        .task(id: source) {
            await loadSourceData()
        }
    }

    private var hotPlaylistsSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("热门歌单")
                .font(.title2.bold())
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 14) {
                    ForEach(hotPlaylists) { pl in
                        Button {
                            openPlaylist(pl.id)
                        } label: {
                            VStack(alignment: .leading, spacing: 6) {
                                CoverArtView(url: pl.coverUrl, size: 136, cornerRadius: 12)
                                Text(pl.name)
                                    .font(.subheadline.weight(.medium))
                                    .lineLimit(2)
                                    .frame(width: 136, alignment: .leading)
                                Text(pl.creator)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(1)
                            }
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
    }

    private var chartsSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("排行榜")
                    .font(.title2.bold())
                Spacer()
                if isLoading { ProgressView().controlSize(.small) }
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
            }
        }
    }

    private func playlistDetailSection(_ detail: PlaylistDetail) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Button {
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
                }
            }

            LazyVStack(spacing: 2) {
                ForEach(Array(detail.tracks.enumerated()), id: \.element.key) { idx, track in
                    TrackRowView(track: track, index: idx) {
                        state.playTracks(detail.tracks, startAt: idx)
                    }
                }
            }
        }
    }

    private func loadSourceData() async {
        openedPlaylist = nil
        isLoading = true
        async let plsTask = state.musicEngine.getHotPlaylists(source: source, page: 1, limit: 12)
        async let chartsTask = state.musicEngine.getCharts(source: source)
        hotPlaylists = (try? await plsTask) ?? []
        let loadedCharts = (try? await chartsTask) ?? []
        charts = loadedCharts
        if let first = loadedCharts.first {
            selectedChartId = first.id
            chartTracks = (try? await state.musicEngine.getChartTracks(source: source, chartId: first.id, page: 1, limit: 50).tracks) ?? []
        } else {
            chartTracks = []
        }
        isLoading = false
    }

    private func loadChartTracks(_ chartId: String) {
        isLoading = true
        Task {
            chartTracks = (try? await state.musicEngine.getChartTracks(source: source, chartId: chartId, page: 1, limit: 50).tracks) ?? []
            isLoading = false
        }
    }

    private func openPlaylist(_ id: String) {
        isLoading = true
        Task {
            openedPlaylist = try? await state.musicEngine.getPlaylistTracks(source: source, playlistId: id)
            isLoading = false
        }
    }
}
