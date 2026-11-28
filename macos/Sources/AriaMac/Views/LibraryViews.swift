import AppKit
import SwiftUI

// MARK: - Favorites View

struct FavoritesView: View {
    @Environment(AriaAppState.self) private var state
    @State private var filterText = ""

    private var filtered: [Track] {
        let q = filterText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return state.favorites }
        return state.favorites.filter {
            $0.name.lowercased().contains(q) || $0.artist.lowercased().contains(q) || $0.album.lowercased().contains(q)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 14) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("我喜欢的音乐")
                        .font(.largeTitle.bold())
                    Text("共 \(state.favorites.count) 首收藏曲目")
                        .foregroundStyle(.secondary)
                }
                Spacer()
                TextField("筛选收藏…", text: $filterText)
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 200)
                Button {
                    state.playTracks(filtered, startAt: 0)
                } label: {
                    Label("播放全部", systemImage: "play.fill")
                }
                .buttonStyle(.borderedProminent)
                .disabled(filtered.isEmpty)
            }
            .padding(.horizontal, 24)
            .padding(.top, 24)

            if filtered.isEmpty {
                ContentUnavailableView("暂无收藏歌曲", systemImage: "heart", description: Text("点击歌曲右侧红心即可加入收藏"))
            } else {
                List {
                    ForEach(Array(filtered.enumerated()), id: \.element.key) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(filtered, startAt: idx)
                        }
                    }
                }
                .listStyle(.inset)
            }
        }
    }
}

// MARK: - Playlists View

struct PlaylistsView: View {
    @Environment(AriaAppState.self) private var state
    @State private var newName = ""
    @State private var showingCreate = false

    private var activePlaylist: UserPlaylist? {
        if let id = state.selectedPlaylistId, let found = state.playlists.first(where: { $0.id == id }) {
            return found
        }
        return state.playlists.first
    }

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("我的歌单")
                        .font(.headline)
                    Spacer()
                    Button { showingCreate = true } label: {
                        Image(systemName: "plus")
                    }
                    .buttonStyle(.borderless)
                }
                .padding(.horizontal, 14)
                .padding(.top, 18)

                List(state.playlists, selection: Binding(
                    get: { state.selectedPlaylistId ?? state.playlists.first?.id },
                    set: { state.selectedPlaylistId = $0 }
                )) { pl in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(pl.name).font(.body.weight(.medium)).lineLimit(1)
                        Text("\(pl.tracks.count) 首").font(.caption).foregroundStyle(.secondary)
                    }
                    .tag(pl.id)
                    .contextMenu {
                        Button("播放全部") { state.playTracks(pl.tracks, startAt: 0) }
                        Button("歌单去重") {
                            try? state.storage.dedupPlaylist(id: pl.id)
                            state.reloadFromStorage()
                        }
                        Divider()
                        Button("删除歌单", role: .destructive) { state.deletePlaylist(id: pl.id) }
                    }
                }
                .listStyle(.sidebar)
            }
            .frame(width: 220)

            Divider()

            if let pl = activePlaylist {
                VStack(alignment: .leading, spacing: 14) {
                    HStack(spacing: 16) {
                        CoverArtView(url: pl.effectiveCoverUrl, size: 92, cornerRadius: 12)
                        VStack(alignment: .leading, spacing: 6) {
                            Text(pl.name).font(.title.bold())
                            Text("\(pl.tracks.count) 首歌曲").foregroundStyle(.secondary)
                            HStack {
                                Button {
                                    state.playTracks(pl.tracks, startAt: 0)
                                } label: {
                                    Label("播放全部", systemImage: "play.fill")
                                }
                                .buttonStyle(.borderedProminent)
                                .disabled(pl.tracks.isEmpty)

                                Button("去重") {
                                    try? state.storage.dedupPlaylist(id: pl.id)
                                    state.reloadFromStorage()
                                }
                                .buttonStyle(.bordered)
                            }
                        }
                        Spacer()
                    }
                    .padding(.horizontal, 24)
                    .padding(.top, 20)

                    if pl.tracks.isEmpty {
                        ContentUnavailableView("歌单还是空的", systemImage: "music.note.list")
                    } else {
                        List {
                            ForEach(Array(pl.tracks.enumerated()), id: \.element.key) { idx, track in
                                TrackRowView(track: track, index: idx, onPlay: {
                                    state.playTracks(pl.tracks, startAt: idx)
                                }, playlistId: pl.id)
                            }
                        }
                        .listStyle(.inset)
                    }
                }
            } else {
                ContentUnavailableView("创建你的第一个歌单", systemImage: "music.note.list")
            }
        }
        .alert("新建歌单", isPresented: $showingCreate) {
            TextField("歌单名称", text: $newName)
            Button("创建") {
                state.createPlaylist(name: newName)
                newName = ""
            }
            Button("取消", role: .cancel) { newName = "" }
        }
    }
}

// MARK: - Stats & History View

struct StatsAndHistoryView: View {
    @Environment(AriaAppState.self) private var state
    @State private var tab = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("听歌统计与历史")
                    .font(.largeTitle.bold())
                Spacer()
                Picker("", selection: $tab) {
                    Text("播放排行").tag(0)
                    Text("最近播放").tag(1)
                }
                .pickerStyle(.segmented)
                .frame(width: 220)
            }
            .padding(.horizontal, 24)
            .padding(.top, 24)

            if tab == 0 {
                if state.playStats.isEmpty {
                    ContentUnavailableView("暂无播放统计", systemImage: "chart.bar", description: Text("连续收听超过 15 秒将自动计入统计"))
                } else {
                    List {
                        ForEach(Array(state.playStats.enumerated()), id: \.element.id) { idx, stat in
                            HStack {
                                TrackRowView(track: stat.track, index: idx) {
                                    state.playSingle(stat.track)
                                }
                                Text("\(stat.playCount) 次")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                    .padding(.leading, 8)
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            } else {
                if state.history.isEmpty {
                    ContentUnavailableView("暂无播放历史", systemImage: "clock")
                } else {
                    List {
                        ForEach(Array(state.history.enumerated()), id: \.element.key) { idx, track in
                            TrackRowView(track: track, index: idx) {
                                state.playTracks(state.history, startAt: idx)
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            }
        }
    }
}

// MARK: - Local Music & Downloads View

struct LocalAndDownloadsView: View {
    @Environment(AriaAppState.self) private var state
    @State private var tab = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("本地与下载")
                    .font(.largeTitle.bold())
                Spacer()
                Picker("", selection: $tab) {
                    Text("本地音乐 (\(state.localTracks.count))").tag(0)
                    Text("已下载 (\(state.downloads.count))").tag(1)
                }
                .pickerStyle(.segmented)
                .frame(width: 260)

                Button("添加文件夹") { pickFolder() }
                    .buttonStyle(.bordered)
                Button("重新扫描") {
                    Task { await state.scanLocalFolders() }
                }
                .buttonStyle(.bordered)
            }
            .padding(.horizontal, 24)
            .padding(.top, 24)

            if tab == 0 {
                if state.localTracks.isEmpty {
                    ContentUnavailableView("未发现本地音频文件", systemImage: "folder", description: Text("点击「添加文件夹」扫描 MP3 / FLAC / M4A 等音频"))
                } else {
                    List {
                        ForEach(Array(state.localTracks.enumerated()), id: \.element.key) { idx, track in
                            TrackRowView(track: track, index: idx) {
                                state.playTracks(state.localTracks, startAt: idx)
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            } else {
                if state.downloads.isEmpty {
                    ContentUnavailableView("暂无下载记录", systemImage: "arrow.down.circle")
                } else {
                    List {
                        ForEach(Array(state.downloads.enumerated()), id: \.element.id) { idx, rec in
                            TrackRowView(track: rec.track, index: idx) {
                                state.playSingle(rec.track)
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            }
        }
    }

    private func pickFolder() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let url = panel.url {
            var s = state.settings
            if !s.localFolders.contains(url.path) {
                s.localFolders.append(url.path)
                state.saveSettings(s)
                Task { await state.scanLocalFolders() }
            }
        }
    }
}

// MARK: - Helper Sheets

struct PlaylistPickerSheet: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.dismiss) private var dismiss
    let track: Track
    @State private var newPlaylistName = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("添加到歌单").font(.title3.bold())
            Text("\(track.name) - \(track.artist)").foregroundStyle(.secondary)
            HStack {
                TextField("或输入新歌单名称…", text: $newPlaylistName)
                Button("新建并加入") {
                    state.createPlaylist(name: newPlaylistName, tracks: [track])
                    dismiss()
                }
                .disabled(newPlaylistName.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            List(state.playlists) { pl in
                Button {
                    state.addTrack(track, toPlaylistId: pl.id)
                    dismiss()
                } label: {
                    HStack {
                        Text(pl.name)
                        Spacer()
                        Text("\(pl.tracks.count) 首").foregroundStyle(.secondary)
                    }
                }
                .buttonStyle(.plain)
            }
            HStack {
                Spacer()
                Button("关闭") { dismiss() }
            }
        }
        .padding(20)
        .frame(width: 380, height: 360)
    }
}

struct FallbackPickerSheet: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.dismiss) private var dismiss
    let track: Track

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("跨源换源匹配").font(.title3.bold())
            Text("原曲：\(track.name) - \(track.artist) [\(AriaFormatting.sourceLabel(track.source))]")
                .foregroundStyle(.secondary)

            if state.loadingFallback {
                ProgressView("正在跨平台检索最佳匹配…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if state.fallbackCandidates.isEmpty {
                ContentUnavailableView("未找到高匹配度替代音源", systemImage: "exclamationmark.triangle")
            } else {
                List(state.fallbackCandidates) { cand in
                    HStack {
                        VStack(alignment: .leading) {
                            Text(cand.name).font(.body.weight(.medium))
                            Text("\(cand.artist) · \(AriaFormatting.sourceLabel(cand.source))")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("替换并播放") {
                            state.applyFallbackTrack(old: track, replacement: cand)
                        }
                        .buttonStyle(.borderedProminent)
                    }
                }
            }
            HStack {
                Spacer()
                Button("关闭") { dismiss() }
            }
        }
        .padding(20)
        .frame(width: 460, height: 400)
    }
}

struct QueuePopoverView: View {
    @Environment(AriaAppState.self) private var state

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("播放队列 (\(state.queue.count))").font(.headline)
                Spacer()
                Button("清空") {
                    state.queue.removeAll()
                    state.queueIndex = nil
                }
                .buttonStyle(.borderless)
            }
            .padding(.horizontal, 14)
            .padding(.top, 12)

            List {
                ForEach(Array(state.queue.enumerated()), id: \.element.key) { idx, track in
                    HStack {
                        Text(track.name)
                            .fontWeight(state.queueIndex == idx ? .semibold : .regular)
                            .foregroundStyle(state.queueIndex == idx ? state.accentSwiftColor : .primary)
                            .lineLimit(1)
                        Spacer()
                        Text(track.artist).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    .contentShape(Rectangle())
                    .onTapGesture { state.playTracks(state.queue, startAt: idx) }
                }
            }
        }
        .frame(width: 340, height: 420)
    }
}
