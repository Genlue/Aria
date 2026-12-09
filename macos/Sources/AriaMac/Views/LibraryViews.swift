import AppKit
import SwiftUI
import UniformTypeIdentifiers

// MARK: - Favorites View

private enum FavoritesSortOption: String, CaseIterable, Identifiable {
    case addedDesc = "added_desc"
    case addedAsc = "added_asc"
    case nameAsc = "name_asc"
    case artistAsc = "artist_asc"

    var id: String { rawValue }

    var label: String {
        switch self {
        case .addedDesc: return "最近添加"
        case .addedAsc: return "最早添加"
        case .nameAsc: return "歌名 A-Z"
        case .artistAsc: return "歌手 A-Z"
        }
    }
}

private enum SourceFilterOption: String, CaseIterable, Identifiable {
    case all = "all"
    case wy = "wy"
    case tx = "tx"
    case kg = "kg"
    case kw = "kw"

    var id: String { rawValue }

    var label: String {
        switch self {
        case .all: return "全部"
        case .wy: return "网易云"
        case .tx: return "QQ音乐"
        case .kg: return "酷狗"
        case .kw: return "酷我"
        }
    }

    func matches(_ source: String) -> Bool {
        let s = source.lowercased()
        switch self {
        case .all: return true
        case .wy: return s == "wy" || s == "netease"
        case .tx: return s == "tx" || s == "qq"
        case .kg: return s == "kg" || s == "kugou"
        case .kw: return s == "kw" || s == "kuwo"
        }
    }
}

struct FavoritesView: View {
    @Environment(AriaAppState.self) private var state
    @State private var filterText = ""
    @State private var sourceFilter: SourceFilterOption = .all

    private var sortOption: FavoritesSortOption {
        FavoritesSortOption(rawValue: state.settings.favoritesSort) ?? .addedDesc
    }

    private var isFiltering: Bool {
        !filterText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || sourceFilter != .all
    }

    private var filtered: [Track] {
        let q = filterText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let base = state.favorites.filter { track in
            guard sourceFilter.matches(track.source) else { return false }
            guard !q.isEmpty else { return true }
            return track.name.lowercased().contains(q)
                || track.artist.lowercased().contains(q)
                || track.album.lowercased().contains(q)
        }

        switch sortOption {
        case .addedDesc:
            return base
        case .addedAsc:
            return Array(base.reversed())
        case .nameAsc:
            return base.sorted {
                let c = $0.name.localizedCaseInsensitiveCompare($1.name)
                if c != .orderedSame { return c == .orderedAscending }
                return $0.artist.localizedCaseInsensitiveCompare($1.artist) == .orderedAscending
            }
        case .artistAsc:
            return base.sorted {
                let c = $0.artist.localizedCaseInsensitiveCompare($1.artist)
                if c != .orderedSame { return c == .orderedAscending }
                return $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
            }
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .center, spacing: 12) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text("我喜欢的音乐")
                            .font(.largeTitle.bold())
                        Text(isFiltering ? "匹配 \(filtered.count) / \(state.favorites.count) 首" : "共 \(state.favorites.count) 首")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }

                    Spacer(minLength: 12)

                    HStack(spacing: 6) {
                        TextField("筛选收藏…", text: $filterText)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 185)
                        if !filterText.isEmpty {
                            Button {
                                filterText = ""
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .foregroundStyle(.secondary)
                            }
                            .buttonStyle(.borderless)
                            .help("清除搜索")
                        }
                    }

                    Picker("排序", selection: Binding(
                        get: { sortOption },
                        set: { newValue in
                            var updated = state.settings
                            updated.favoritesSort = newValue.rawValue
                            state.saveSettings(updated)
                        }
                    )) {
                        ForEach(FavoritesSortOption.allCases) { option in
                            Text(option.label).tag(option)
                        }
                    }
                    .labelsHidden()
                    .frame(width: 118)

                    Button {
                        state.playTracks(filtered, startAt: 0)
                    } label: {
                        Label("播放全部", systemImage: "play.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(filtered.isEmpty)
                }

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(SourceFilterOption.allCases) { option in
                            let selected = sourceFilter == option
                            let count = option == .all
                                ? state.favorites.count
                                : state.favorites.filter { option.matches($0.source) }.count
                            Button {
                                sourceFilter = option
                            } label: {
                                HStack(spacing: 4) {
                                    Text(option.label)
                                    if count > 0 || option == .all {
                                        Text("\(count)")
                                            .font(.caption2.monospacedDigit())
                                            .foregroundStyle(selected ? .white.opacity(0.85) : .secondary)
                                    }
                                }
                                .font(.caption.weight(selected ? .semibold : .regular))
                                .padding(.horizontal, 11)
                                .padding(.vertical, 5)
                                .background(
                                    selected ? state.accentSwiftColor : Color.secondary.opacity(0.12),
                                    in: Capsule()
                                )
                                .foregroundStyle(selected ? .white : .primary)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 16)

            if state.favorites.isEmpty {
                ContentUnavailableView(
                    "暂无收藏歌曲",
                    systemImage: "heart",
                    description: Text("点击歌曲右侧红心即可加入收藏")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if filtered.isEmpty {
                ContentUnavailableView {
                    Label("没有匹配的收藏歌曲", systemImage: "magnifyingglass")
                } description: {
                    Text("尝试修改筛选关键词或切换音源平台")
                } actions: {
                    Button("清除筛选") {
                        filterText = ""
                        sourceFilter = .all
                    }
                    .buttonStyle(.borderedProminent)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List {
                    ForEach(Array(filtered.enumerated()), id: \.offset) { idx, track in
                        TrackRowView(track: track, index: idx) {
                            state.playTracks(filtered, startAt: idx)
                        }
                    }
                }
                .listStyle(.inset)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

// MARK: - Playlists View

private enum PlaylistExportFormat {
    case json
    case m3u8
}

struct PlaylistsView: View {
    @Environment(AriaAppState.self) private var state
    @State private var newName = ""
    @State private var showingCreate = false
    @State private var trackFilter = ""
    @State private var editingPlaylist: UserPlaylist? = nil
    @State private var playlistToClear: UserPlaylist? = nil
    @State private var playlistToDelete: UserPlaylist? = nil

    private var orderedPlaylists: [UserPlaylist] {
        state.playlists.sorted { ($0.pinned ? 0 : 1) < ($1.pinned ? 0 : 1) }
    }

    private var activePlaylist: UserPlaylist? {
        if let id = state.selectedPlaylistId, let found = state.playlists.first(where: { $0.id == id }) {
            return found
        }
        return orderedPlaylists.first
    }

    private func filteredTracks(in playlist: UserPlaylist) -> [Track] {
        let q = trackFilter.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return playlist.tracks }
        return playlist.tracks.filter {
            $0.name.lowercased().contains(q)
                || $0.artist.lowercased().contains(q)
                || $0.album.lowercased().contains(q)
        }
    }

    var body: some View {
        HStack(spacing: 0) {
            playlistSidebar
                .frame(width: 236)

            Divider()

            if let pl = activePlaylist {
                playlistDetail(for: pl)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            } else {
                ContentUnavailableView {
                    Label("创建你的第一个歌单", systemImage: "music.note.list")
                } description: {
                    Text("新建歌单或导入已有歌单 JSON 文件来整理你的曲库")
                } actions: {
                    HStack(spacing: 10) {
                        Button("新建歌单") { showingCreate = true }
                            .buttonStyle(.borderedProminent)
                        Button("导入 JSON") { importPlaylistFromFile() }
                            .buttonStyle(.bordered)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onChange(of: activePlaylist?.id) { _, _ in
            trackFilter = ""
        }
        .alert("新建歌单", isPresented: $showingCreate) {
            TextField("歌单名称", text: $newName)
            Button("创建") {
                state.createPlaylist(name: newName)
                newName = ""
            }
            .disabled(newName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Button("取消", role: .cancel) { newName = "" }
        }
        .alert("清空歌单歌曲？", isPresented: Binding(
            get: { playlistToClear != nil },
            set: { if !$0 { playlistToClear = nil } }
        )) {
            Button("清空", role: .destructive) {
                if let target = playlistToClear {
                    state.clearPlaylist(id: target.id)
                }
                playlistToClear = nil
            }
            Button("取消", role: .cancel) { playlistToClear = nil }
        } message: {
            Text("将移除「\(playlistToClear?.name ?? "")」中的全部曲目，歌单本身会保留。")
        }
        .alert("删除歌单？", isPresented: Binding(
            get: { playlistToDelete != nil },
            set: { if !$0 { playlistToDelete = nil } }
        )) {
            Button("删除", role: .destructive) {
                if let target = playlistToDelete {
                    state.deletePlaylist(id: target.id)
                }
                playlistToDelete = nil
            }
            Button("取消", role: .cancel) { playlistToDelete = nil }
        } message: {
            Text("确定要永久删除歌单「\(playlistToDelete?.name ?? "")」吗？此操作不可撤销。")
        }
        .sheet(item: $editingPlaylist) { pl in
            EditPlaylistSheet(playlist: pl)
                .environment(state)
                .tint(state.accentSwiftColor)
                .accentColor(state.accentSwiftColor)
        }
    }

    private var playlistSidebar: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                Text("我的歌单")
                    .font(.headline)
                Spacer()
                Button {
                    importPlaylistFromFile()
                } label: {
                    Label("导入", systemImage: "square.and.arrow.down")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .help("导入 JSON 歌单")

                Button {
                    showingCreate = true
                } label: {
                    Label("新建", systemImage: "plus")
                        .font(.caption)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
                .help("新建歌单")
            }
            .padding(.horizontal, 14)
            .padding(.top, 16)

            if orderedPlaylists.isEmpty {
                ContentUnavailableView(
                    "暂无歌单",
                    systemImage: "music.note.list",
                    description: Text("点击右上角「新建」或「导入」")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollView {
                    LazyVStack(spacing: 4) {
                        ForEach(orderedPlaylists) { pl in
                            PlaylistSidebarCard(
                                playlist: pl,
                                isSelected: activePlaylist?.id == pl.id,
                                accentColor: state.accentSwiftColor,
                                onSelect: { state.selectedPlaylistId = pl.id }
                            )
                            .contextMenu {
                                Button("播放全部") { state.playTracks(pl.tracks, startAt: 0) }
                                    .disabled(pl.tracks.isEmpty)
                                Button(pl.pinned ? "从快捷歌单移除" : "添加到快捷歌单") {
                                    state.updatePlaylist(id: pl.id, pinned: !pl.pinned)
                                }
                                Button("重命名 / 编辑…") { editingPlaylist = pl }
                                Button("复制歌单") { state.duplicatePlaylist(id: pl.id) }
                                Button("歌单去重") { dedupPlaylist(pl) }
                                    .disabled(pl.tracks.count < 2)
                                Divider()
                                Button("清空歌曲", role: .destructive) { playlistToClear = pl }
                                    .disabled(pl.tracks.isEmpty)
                                Button("删除歌单", role: .destructive) { playlistToDelete = pl }
                            }
                        }
                    }
                    .padding(.horizontal, 10)
                    .padding(.bottom, 12)
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .topLeading)
        .background(Color.primary.opacity(0.02))
    }

    private func playlistDetail(for pl: UserPlaylist) -> some View {
        let visibleTracks = filteredTracks(in: pl)
        let isFiltered = !trackFilter.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let totalDurationMs = pl.tracks.reduce(UInt64(0)) { $0 + $1.durationMs }

        return VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 12) {
                HStack(alignment: .top, spacing: 16) {
                    CoverArtView(url: pl.effectiveCoverUrl, size: 92, cornerRadius: 12)
                    VStack(alignment: .leading, spacing: 6) {
                        HStack(spacing: 8) {
                            Text(pl.name)
                                .font(.title.bold())
                                .lineLimit(1)
                            if pl.pinned {
                                Label("置顶", systemImage: "pin.fill")
                                    .font(.caption2.weight(.semibold))
                                    .padding(.horizontal, 7)
                                    .padding(.vertical, 3)
                                    .background(state.accentSwiftColor.opacity(0.16), in: Capsule())
                                    .foregroundStyle(state.accentSwiftColor)
                            }
                        }
                        if !pl.description.isEmpty {
                            Text(pl.description)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .lineLimit(2)
                        }
                        HStack(spacing: 8) {
                            Text(isFiltered ? "匹配 \(visibleTracks.count) / \(pl.tracks.count) 首" : "\(pl.tracks.count) 首歌曲")
                            if totalDurationMs > 0 {
                                Text("·")
                                Text("总时长 \(AriaFormatting.formatDuration(totalDurationMs))")
                            }
                        }
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    }
                    Spacer(minLength: 0)
                }

                HStack(spacing: 8) {
                    Button {
                        state.playTracks(visibleTracks, startAt: 0)
                    } label: {
                        Label("播放全部", systemImage: "play.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(visibleTracks.isEmpty)

                    Menu {
                        ForEach(PlaylistSortOption.allCases) { option in
                            Button(option.label) {
                                state.sortPlaylist(id: pl.id, by: option)
                            }
                        }
                    } label: {
                        Label("排序", systemImage: "arrow.up.arrow.down")
                    }
                    .menuStyle(.borderedButton)
                    .disabled(pl.tracks.count < 2)

                    Menu {
                        Button("编辑歌单详情…") { editingPlaylist = pl }
                        Button(pl.pinned ? "从快捷歌单移除" : "添加到快捷歌单") {
                            state.updatePlaylist(id: pl.id, pinned: !pl.pinned)
                        }
                        Button("复制歌单") { state.duplicatePlaylist(id: pl.id) }
                        Button("歌单去重") { dedupPlaylist(pl) }
                            .disabled(pl.tracks.count < 2)
                        Divider()
                        Button("导出 JSON…") { exportPlaylist(pl, format: .json) }
                        Button("导出 M3U8…") { exportPlaylist(pl, format: .m3u8) }
                        Divider()
                        Button("清空歌单", role: .destructive) { playlistToClear = pl }
                            .disabled(pl.tracks.isEmpty)
                    } label: {
                        Label("更多", systemImage: "ellipsis.circle")
                    }
                    .menuStyle(.borderedButton)

                    Spacer(minLength: 8)

                    HStack(spacing: 4) {
                        TextField("筛选歌单内歌曲…", text: $trackFilter)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: 165)
                        if !trackFilter.isEmpty {
                            Button {
                                trackFilter = ""
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .foregroundStyle(.secondary)
                            }
                            .buttonStyle(.borderless)
                            .help("清除筛选")
                        }
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 16)

            if pl.tracks.isEmpty {
                ContentUnavailableView(
                    "歌单还是空的",
                    systemImage: "music.note.list",
                    description: Text("在歌曲右键菜单中选择「添加到歌单」即可收录到这里")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if visibleTracks.isEmpty {
                ContentUnavailableView {
                    Label("没有匹配的歌曲", systemImage: "magnifyingglass")
                } description: {
                    Text("尝试调整筛选关键词")
                } actions: {
                    Button("清除筛选") { trackFilter = "" }
                        .buttonStyle(.borderedProminent)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List {
                    ForEach(Array(visibleTracks.enumerated()), id: \.offset) { idx, track in
                        HStack(spacing: 4) {
                            TrackRowView(
                                track: track,
                                index: idx,
                                onPlay: {
                                    state.playTracks(visibleTracks, startAt: idx)
                                },
                                playlistId: pl.id
                            )

                            if !isFiltered && pl.tracks.count > 1 {
                                Menu {
                                    Button("上移一位") {
                                        state.moveTrackInPlaylist(playlistId: pl.id, fromIndex: idx, toIndex: idx - 1)
                                    }
                                    .disabled(idx == 0)
                                    Button("下移一位") {
                                        state.moveTrackInPlaylist(playlistId: pl.id, fromIndex: idx, toIndex: idx + 1)
                                    }
                                    .disabled(idx >= pl.tracks.count - 1)
                                    Button("移至顶部") {
                                        state.moveTrackInPlaylist(playlistId: pl.id, fromIndex: idx, toIndex: 0)
                                    }
                                    .disabled(idx == 0)
                                    Button("移至底部") {
                                        state.moveTrackInPlaylist(playlistId: pl.id, fromIndex: idx, toIndex: pl.tracks.count - 1)
                                    }
                                    .disabled(idx >= pl.tracks.count - 1)
                                    Divider()
                                    Button("从当前歌单移除", role: .destructive) {
                                        state.removeTrack(key: track.key, fromPlaylistId: pl.id)
                                    }
                                } label: {
                                    Image(systemName: "line.3.horizontal")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                        .frame(width: 24, height: 24)
                                        .contentShape(Rectangle())
                                }
                                .menuStyle(.borderlessButton)
                                .menuIndicator(.hidden)
                                .fixedSize()
                                .help("调整顺序或移除")
                            }
                        }
                    }
                }
                .listStyle(.inset)
            }
        }
    }

    private func dedupPlaylist(_ playlist: UserPlaylist) {
        let before = playlist.tracks.count
        try? state.storage.dedupPlaylist(id: playlist.id)
        state.reloadFromStorage()
        let after = state.playlists.first(where: { $0.id == playlist.id })?.tracks.count ?? before
        let removed = max(0, before - after)
        state.showToast(removed > 0 ? "已去重，移除 \(removed) 首重复歌曲" : "歌单中没有重复歌曲")
    }

    private func importPlaylistFromFile() {
        let panel = NSOpenPanel()
        panel.title = "导入歌单 JSON"
        panel.allowedContentTypes = [.json]
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let url = panel.url {
            do {
                let raw = try String(contentsOf: url, encoding: .utf8)
                state.importPlaylistJSON(raw)
            } catch {
                state.showToast("读取文件失败：\(error.localizedDescription)")
            }
        }
    }

    private func exportPlaylist(_ playlist: UserPlaylist, format: PlaylistExportFormat) {
        let content: String?
        let ext: String
        switch format {
        case .json:
            content = state.exportPlaylistJSON(id: playlist.id)
            ext = "json"
        case .m3u8:
            content = state.exportPlaylistM3U8(id: playlist.id)
            ext = "m3u8"
        }
        guard let content else {
            state.showToast("导出失败：无法生成歌单内容")
            return
        }

        let panel = NSSavePanel()
        panel.title = format == .json ? "导出歌单 JSON" : "导出歌单 M3U8"
        panel.nameFieldStringValue = "\(playlist.name).\(ext)"
        if format == .json {
            panel.allowedContentTypes = [.json]
        } else if let m3u8Type = UTType(filenameExtension: "m3u8") {
            panel.allowedContentTypes = [m3u8Type]
        }
        if panel.runModal() == .OK, let url = panel.url {
            do {
                try content.write(to: url, atomically: true, encoding: .utf8)
                state.showToast("已导出到 \(url.lastPathComponent)")
            } catch {
                state.showToast("导出失败：\(error.localizedDescription)")
            }
        }
    }
}

private struct PlaylistSidebarCard: View {
    let playlist: UserPlaylist
    let isSelected: Bool
    let accentColor: Color
    let onSelect: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: 10) {
                CoverArtView(url: playlist.effectiveCoverUrl, size: 38, cornerRadius: 7)

                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 4) {
                        Text(playlist.name)
                            .font(.body.weight(isSelected ? .semibold : .medium))
                            .foregroundStyle(isSelected ? accentColor : .primary)
                            .lineLimit(1)
                        if playlist.pinned {
                            Image(systemName: "pin.fill")
                                .font(.caption2)
                                .foregroundStyle(accentColor)
                        }
                    }
                    Text("\(playlist.tracks.count) 首")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }

                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
            .background(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(
                        isSelected
                            ? accentColor.opacity(0.16)
                            : (isHovered ? Color.primary.opacity(0.06) : Color.clear)
                    )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .stroke(isSelected ? accentColor.opacity(0.35) : Color.clear, lineWidth: 1)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
    }
}

struct EditPlaylistSheet: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.dismiss) private var dismiss
    let playlist: UserPlaylist

    @State private var name: String = ""
    @State private var descriptionText: String = ""
    @State private var coverUrl: String = ""
    @State private var pinned: Bool = false

    private var candidateCovers: [String] {
        var seen = Set<String>()
        var urls: [String] = []
        for track in playlist.tracks {
            if let raw = track.coverUrl?.trimmingCharacters(in: .whitespacesAndNewlines),
               !raw.isEmpty,
               seen.insert(raw).inserted {
                urls.append(raw)
            }
        }
        return urls
    }

    private var trimmedName: String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("编辑歌单信息")
                .font(.title3.bold())

            HStack(alignment: .top, spacing: 14) {
                CoverArtView(
                    url: coverUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                        ? playlist.effectiveCoverUrl
                        : coverUrl.trimmingCharacters(in: .whitespacesAndNewlines),
                    size: 76,
                    cornerRadius: 10
                )
                VStack(alignment: .leading, spacing: 8) {
                    TextField("歌单名称", text: $name)
                        .textFieldStyle(.roundedBorder)
                    TextField("歌单简介（可选）", text: $descriptionText)
                        .textFieldStyle(.roundedBorder)
                }
            }

            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("自定义封面 URL")
                        .font(.subheadline.weight(.medium))
                    Spacer()
                    if !coverUrl.isEmpty {
                        Button("恢复默认") {
                            coverUrl = ""
                        }
                        .font(.caption)
                        .buttonStyle(.borderless)
                    }
                }
                TextField("留空则自动使用歌单内第一首歌曲封面", text: $coverUrl)
                    .textFieldStyle(.roundedBorder)
            }

            if !candidateCovers.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text("从歌单曲目快速选择封面")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(candidateCovers, id: \.self) { url in
                                let isCurrent = coverUrl.trimmingCharacters(in: .whitespacesAndNewlines) == url
                                Button {
                                    coverUrl = url
                                } label: {
                                    CoverArtView(url: url, size: 46, cornerRadius: 7)
                                        .overlay(
                                            RoundedRectangle(cornerRadius: 7, style: .continuous)
                                                .stroke(
                                                    isCurrent ? state.accentSwiftColor : Color.clear,
                                                    lineWidth: 2
                                                )
                                        )
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(.vertical, 2)
                    }
                }
            }

            Toggle("加入侧边栏快捷歌单（置顶）", isOn: $pinned)

            HStack {
                Spacer()
                Button("取消") { dismiss() }
                Button("保存") {
                    let trimmedCover = coverUrl.trimmingCharacters(in: .whitespacesAndNewlines)
                    state.updatePlaylist(
                        id: playlist.id,
                        name: trimmedName,
                        description: descriptionText,
                        coverUrl: .some(trimmedCover.isEmpty ? nil : trimmedCover),
                        pinned: pinned
                    )
                    state.showToast("已更新歌单信息")
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .disabled(trimmedName.isEmpty)
            }
        }
        .padding(22)
        .frame(width: 460)
        .onAppear {
            name = playlist.name
            descriptionText = playlist.description
            coverUrl = playlist.coverUrl ?? ""
            pinned = playlist.pinned
        }
    }
}

// MARK: - Stats & History View

struct StatsAndHistoryView: View {
    @Environment(AriaAppState.self) private var state
    @State private var tab = 0
    @State private var confirmingClearStats = false
    @State private var confirmingClearHistory = false

    private var totalPlayCount: UInt64 {
        state.playStats.reduce(0) { $0 + $1.playCount }
    }

    private var totalPlayedMs: UInt64 {
        state.playStats.reduce(0) { $0 + $1.totalPlayedMs }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .center, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("听歌统计与历史")
                        .font(.largeTitle.bold())
                    Text(
                        tab == 0
                            ? "累计播放 \(totalPlayCount) 次 · 累计听歌 \(formatTotalListening(totalPlayedMs)) · 共 \(state.playStats.count) 首"
                            : "最近播放共 \(state.history.count) 首"
                    )
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                }

                Spacer(minLength: 12)

                Picker("", selection: $tab) {
                    Text("播放排行").tag(0)
                    Text("最近播放").tag(1)
                }
                .pickerStyle(.segmented)
                .frame(width: 210)

                if tab == 0 {
                    Button("清空排行", role: .destructive) {
                        confirmingClearStats = true
                    }
                    .buttonStyle(.bordered)
                    .disabled(state.playStats.isEmpty)
                } else {
                    Button("清空历史", role: .destructive) {
                        confirmingClearHistory = true
                    }
                    .buttonStyle(.bordered)
                    .disabled(state.history.isEmpty)
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 16)

            if tab == 0 {
                if state.playStats.isEmpty {
                    ContentUnavailableView(
                        "暂无播放统计",
                        systemImage: "chart.bar",
                        description: Text("连续收听超过 15 秒将自动计入统计")
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    let statTracks = state.playStats.map(\.track)
                    List {
                        ForEach(Array(state.playStats.enumerated()), id: \.element.id) { idx, stat in
                            HStack(spacing: 10) {
                                Text("\(idx + 1)")
                                    .font(.caption.monospacedDigit().weight(idx < 3 ? .bold : .regular))
                                    .foregroundStyle(idx < 3 ? state.accentSwiftColor : .secondary)
                                    .frame(width: 26, alignment: .trailing)

                                Text("\(stat.playCount) 次")
                                    .font(.caption.monospacedDigit().weight(.medium))
                                    .foregroundStyle(idx < 3 ? state.accentSwiftColor : .secondary)
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 3)
                                    .frame(width: 68, alignment: .trailing)
                                    .background(
                                        (idx < 3 ? state.accentSwiftColor.opacity(0.14) : Color.secondary.opacity(0.12)),
                                        in: Capsule()
                                    )

                                TrackRowView(track: stat.track, index: nil) {
                                    state.playTracks(statTracks, startAt: idx)
                                }
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            } else {
                if state.history.isEmpty {
                    ContentUnavailableView(
                        "暂无播放历史",
                        systemImage: "clock",
                        description: Text("你播放过的曲目会按时间顺序记录在这里")
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    List {
                        ForEach(Array(state.history.enumerated()), id: \.offset) { idx, track in
                            TrackRowView(track: track, index: idx) {
                                state.playTracks(state.history, startAt: idx)
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .alert("清空播放排行？", isPresented: $confirmingClearStats) {
            Button("清空", role: .destructive) { state.clearStats() }
            Button("取消", role: .cancel) {}
        } message: {
            Text("将重置所有歌曲的播放次数与累计听歌时长统计。")
        }
        .alert("清空播放历史？", isPresented: $confirmingClearHistory) {
            Button("清空", role: .destructive) { state.clearHistory() }
            Button("取消", role: .cancel) {}
        } message: {
            Text("将清除全部最近播放记录，不会影响收藏与歌单。")
        }
    }

    private func formatTotalListening(_ ms: UInt64) -> String {
        let totalSecs = ms / 1000
        let hours = totalSecs / 3600
        let mins = (totalSecs % 3600) / 60
        let secs = totalSecs % 60
        if hours > 0 {
            return "\(hours) 小时 \(mins) 分钟"
        } else if mins > 0 {
            return "\(mins) 分钟 \(secs) 秒"
        } else {
            return "\(secs) 秒"
        }
    }
}

// MARK: - Local Music & Downloads View

struct LocalAndDownloadsView: View {
    @Environment(AriaAppState.self) private var state
    @State private var tab = 0

    private var totalDownloadBytes: UInt64 {
        state.downloads.reduce(0) { $0 + $1.sizeBytes }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .center, spacing: 12) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text("本地与下载")
                            .font(.largeTitle.bold())
                        Text(
                            tab == 0
                                ? "本地扫描共 \(state.localTracks.count) 首 · 已配置 \(state.settings.localFolders.count) 个文件夹"
                                : "已下载 \(state.downloads.count) 首 · 共占用 \(AriaFormatting.formatBytes(totalDownloadBytes))"
                        )
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                    }

                    Spacer(minLength: 12)

                    Picker("", selection: $tab) {
                        Text("本地音乐 (\(state.localTracks.count))").tag(0)
                        Text("已下载 (\(state.downloads.count))").tag(1)
                    }
                    .pickerStyle(.segmented)
                    .frame(width: 240)
                }

                HStack(spacing: 8) {
                    if tab == 0 {
                        Button {
                            state.playTracks(state.localTracks, startAt: 0)
                        } label: {
                            Label("播放全部", systemImage: "play.fill")
                        }
                        .buttonStyle(.borderedProminent)
                        .disabled(state.localTracks.isEmpty)

                        if state.isScanningLocal {
                            HStack(spacing: 6) {
                                ProgressView()
                                    .controlSize(.small)
                                Text("正在扫描本地音频…")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.leading, 4)
                        }

                        Spacer(minLength: 8)

                        Button {
                            pickFolder()
                        } label: {
                            Label("添加文件夹", systemImage: "folder.badge.plus")
                        }
                        .buttonStyle(.bordered)

                        Button {
                            Task { await state.scanLocalFolders() }
                        } label: {
                            Label("重新扫描", systemImage: "arrow.clockwise")
                        }
                        .buttonStyle(.bordered)
                        .disabled(state.isScanningLocal)
                    } else {
                        Button {
                            if let first = state.downloads.first {
                                state.playDownloadedRecord(first)
                            }
                        } label: {
                            Label("播放最新", systemImage: "play.fill")
                        }
                        .buttonStyle(.borderedProminent)
                        .disabled(state.downloads.isEmpty)

                        Spacer(minLength: 8)

                        Button {
                            let dir = state.settings.downloadDir
                            if !dir.isEmpty {
                                NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: dir)])
                            }
                        } label: {
                            Label("打开下载目录", systemImage: "folder")
                        }
                        .buttonStyle(.bordered)
                        .disabled(state.settings.downloadDir.isEmpty)
                    }
                }

                if tab == 0 && !state.settings.localFolders.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(state.settings.localFolders, id: \.self) { folder in
                                LocalFolderChip(
                                    path: folder,
                                    onReveal: {
                                        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: folder)])
                                    },
                                    onRemove: {
                                        state.removeLocalFolder(folder)
                                    }
                                )
                            }
                        }
                        .padding(.vertical, 2)
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 16)

            if tab == 0 {
                if state.isScanningLocal && state.localTracks.isEmpty {
                    VStack(spacing: 12) {
                        ProgressView()
                        Text("正在扫描本地音频文件…")
                            .foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if state.localTracks.isEmpty {
                    ContentUnavailableView {
                        Label("未发现本地音频文件", systemImage: "folder")
                    } description: {
                        Text("点击「添加文件夹」扫描 MP3 / FLAC / M4A / WAV 等音频")
                    } actions: {
                        Button("添加文件夹") { pickFolder() }
                            .buttonStyle(.borderedProminent)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    List {
                        ForEach(Array(state.localTracks.enumerated()), id: \.offset) { idx, track in
                            TrackRowView(track: track, index: idx) {
                                state.playTracks(state.localTracks, startAt: idx)
                            }
                        }
                    }
                    .listStyle(.inset)
                }
            } else {
                if state.downloads.isEmpty {
                    ContentUnavailableView(
                        "暂无下载记录",
                        systemImage: "arrow.down.circle",
                        description: Text("在歌曲右键菜单中选择「下载到本地」即可保存离线文件")
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    List {
                        ForEach(Array(state.downloads.enumerated()), id: \.element.id) { idx, rec in
                            DownloadRecordRow(
                                index: idx,
                                record: rec,
                                isCurrent: state.currentTrack?.key == rec.track.key,
                                accentColor: state.accentSwiftColor,
                                onPlay: { state.playDownloadedRecord(rec) },
                                onEnqueueNext: { state.enqueueNext(rec.track) },
                                onRevealInFinder: {
                                    NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: rec.filePath)])
                                },
                                onRemoveRecordOnly: {
                                    state.removeDownloadRecord(rec, deleteFile: false)
                                },
                                onDeleteWithFile: {
                                    state.removeDownloadRecord(rec, deleteFile: true)
                                }
                            )
                        }
                    }
                    .listStyle(.inset)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func pickFolder() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = false
        panel.title = "选择本地音乐文件夹"
        if panel.runModal() == .OK, let url = panel.url {
            var s = state.settings
            if !s.localFolders.contains(url.path) {
                s.localFolders.append(url.path)
                state.saveSettings(s)
                Task { await state.scanLocalFolders() }
            } else {
                state.showToast("该文件夹已在扫描列表中")
            }
        }
    }
}

private struct LocalFolderChip: View {
    let path: String
    let onReveal: () -> Void
    let onRemove: () -> Void

    private var displayName: String {
        let name = URL(fileURLWithPath: path).lastPathComponent
        return name.isEmpty ? path : name
    }

    var body: some View {
        HStack(spacing: 6) {
            Button(action: onReveal) {
                HStack(spacing: 5) {
                    Image(systemName: "folder.fill")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    Text(displayName)
                        .font(.caption.weight(.medium))
                        .lineLimit(1)
                }
            }
            .buttonStyle(.plain)
            .help("在 Finder 中显示：\(path)")

            Button(action: onRemove) {
                Image(systemName: "xmark.circle.fill")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .help("移除此文件夹")
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(Color.secondary.opacity(0.12), in: Capsule())
        .contextMenu {
            Button("在 Finder 中显示", action: onReveal)
            Divider()
            Button("移除文件夹", role: .destructive, action: onRemove)
        }
    }
}

private struct DownloadRecordRow: View {
    let index: Int
    let record: DownloadRecord
    let isCurrent: Bool
    let accentColor: Color
    let onPlay: () -> Void
    let onEnqueueNext: () -> Void
    let onRevealInFinder: () -> Void
    let onRemoveRecordOnly: () -> Void
    let onDeleteWithFile: () -> Void

    private var fileExists: Bool {
        FileManager.default.fileExists(atPath: record.filePath)
    }

    var body: some View {
        HStack(spacing: 12) {
            Text("\(index + 1)")
                .font(.caption.monospacedDigit())
                .foregroundStyle(isCurrent ? accentColor : .secondary)
                .frame(width: 26, alignment: .trailing)

            CoverArtView(url: record.track.coverUrl, size: 40, cornerRadius: 6)

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(record.track.name)
                        .font(.body.weight(isCurrent ? .semibold : .regular))
                        .foregroundStyle(isCurrent ? accentColor : .primary)
                        .lineLimit(1)
                    Text(AriaFormatting.sourceLabel(record.track.source))
                        .font(.caption2)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
                        .foregroundStyle(.secondary)
                    if !fileExists {
                        Text("文件缺失")
                            .font(.caption2)
                            .padding(.horizontal, 5)
                            .padding(.vertical, 1)
                            .background(Color.orange.opacity(0.16), in: RoundedRectangle(cornerRadius: 4))
                            .foregroundStyle(.orange)
                    }
                }
                Text(record.track.album.isEmpty ? record.track.artist : "\(record.track.artist) · \(record.track.album)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 8)

            HStack(spacing: 8) {
                Text(record.quality.uppercased())
                    .font(.caption2.weight(.semibold))
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(accentColor.opacity(0.14), in: RoundedRectangle(cornerRadius: 4))
                    .foregroundStyle(accentColor)

                Text(AriaFormatting.formatBytes(record.sizeBytes))
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
                    .frame(width: 68, alignment: .trailing)

                Text(AriaFormatting.formatRelativeOrDate(record.downloadedAt))
                    .font(.caption)
                    .foregroundStyle(.tertiary)
                    .frame(width: 84, alignment: .trailing)
                    .lineLimit(1)
            }
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
        .onTapGesture(count: 2, perform: onPlay)
        .contextMenu {
            Button("播放", action: onPlay)
            Button("下一首播放", action: onEnqueueNext)
            Button("在 Finder 中显示", action: onRevealInFinder)
                .disabled(!fileExists)
            Divider()
            Button("仅移除记录", action: onRemoveRecordOnly)
            Button("删除文件并移除", role: .destructive, action: onDeleteWithFile)
        }
    }
}

// MARK: - Helper Sheets

struct PlaylistPickerSheet: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.dismiss) private var dismiss
    let track: Track
    @State private var newPlaylistName = ""

    private var canCreate: Bool {
        !newPlaylistName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("添加到歌单")
                .font(.title3.bold())

            HStack(spacing: 10) {
                CoverArtView(url: track.coverUrl, size: 38, cornerRadius: 6)
                VStack(alignment: .leading, spacing: 2) {
                    Text(track.name)
                        .font(.body.weight(.medium))
                        .lineLimit(1)
                    Text(track.artist)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }

            HStack {
                TextField("或输入新歌单名称…", text: $newPlaylistName)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit {
                        if canCreate {
                            state.createPlaylist(name: newPlaylistName, tracks: [track])
                            dismiss()
                        }
                    }
                Button("新建并加入") {
                    state.createPlaylist(name: newPlaylistName, tracks: [track])
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .disabled(!canCreate)
            }

            if state.playlists.isEmpty {
                ContentUnavailableView(
                    "暂无自建歌单",
                    systemImage: "music.note.list",
                    description: Text("请在上方输入名称并点击「新建并加入」")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List(state.playlists) { pl in
                    let contains = pl.tracks.contains { $0.key == track.key }
                    Button {
                        state.addTrack(track, toPlaylistId: pl.id)
                        dismiss()
                    } label: {
                        HStack(spacing: 10) {
                            CoverArtView(url: pl.effectiveCoverUrl, size: 32, cornerRadius: 5)
                            Text(pl.name)
                                .lineLimit(1)
                            Spacer()
                            if contains {
                                Label("已加入", systemImage: "checkmark.circle.fill")
                                    .font(.caption)
                                    .foregroundStyle(state.accentSwiftColor)
                            }
                            Text("\(pl.tracks.count) 首")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .buttonStyle(.plain)
                }
                .listStyle(.inset)
            }

            HStack {
                Spacer()
                Button("关闭") { dismiss() }
            }
        }
        .padding(20)
        .frame(width: 400, height: 390)
    }
}

struct FallbackPickerSheet: View {
    @Environment(AriaAppState.self) private var state
    @Environment(\.dismiss) private var dismiss
    let track: Track
    @State private var keyword = ""

    private var trimmedKeyword: String {
        keyword.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 4) {
                Text("跨源换源匹配")
                    .font(.title3.bold())
                Text("原曲：\(track.name) - \(track.artist) [\(AriaFormatting.sourceLabel(track.source))]")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            HStack(spacing: 8) {
                TextField("输入歌名 / 歌手手动检索…", text: $keyword)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit {
                        if !trimmedKeyword.isEmpty && !state.loadingFallback {
                            state.searchFallbackCandidates(keyword: trimmedKeyword)
                        }
                    }
                Button("检索") {
                    state.searchFallbackCandidates(keyword: trimmedKeyword)
                }
                .buttonStyle(.bordered)
                .disabled(trimmedKeyword.isEmpty || state.loadingFallback)
            }

            if state.loadingFallback {
                ProgressView("正在跨平台检索候选音源…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if state.fallbackCandidates.isEmpty {
                ContentUnavailableView(
                    "未找到替代音源",
                    systemImage: "exclamationmark.triangle",
                    description: Text("可以尝试修改上方关键词后点击「检索」手动查找")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List(state.fallbackCandidates, id: \.key) { cand in
                    HStack(spacing: 10) {
                        CoverArtView(url: cand.coverUrl, size: 38, cornerRadius: 6)

                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 6) {
                                Text(cand.name)
                                    .font(.body.weight(.medium))
                                    .lineLimit(1)
                                Text(AriaFormatting.sourceLabel(cand.source))
                                    .font(.caption2)
                                    .padding(.horizontal, 5)
                                    .padding(.vertical, 1)
                                    .background(.quaternary, in: RoundedRectangle(cornerRadius: 4))
                                    .foregroundStyle(.secondary)
                            }
                            HStack(spacing: 6) {
                                Text(cand.album.isEmpty ? cand.artist : "\(cand.artist) · \(cand.album)")
                                    .lineLimit(1)
                                if cand.durationMs > 0 {
                                    Text("· \(AriaFormatting.formatDuration(cand.durationMs))")
                                }
                            }
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }

                        Spacer(minLength: 8)

                        Button("试听") {
                            state.auditionTrack(cand)
                        }
                        .buttonStyle(.bordered)

                        Button("替换并播放") {
                            state.applyFallbackTrack(old: track, replacement: cand)
                        }
                        .buttonStyle(.borderedProminent)
                    }
                    .padding(.vertical, 2)
                }
                .listStyle(.inset)
            }

            HStack {
                Spacer()
                Button("关闭") { dismiss() }
            }
        }
        .padding(20)
        .frame(width: 540, height: 460)
        .onAppear {
            if keyword.isEmpty {
                keyword = "\(track.name) \(track.artist)".trimmingCharacters(in: .whitespacesAndNewlines)
            }
        }
    }
}

struct QueuePopoverView: View {
    @Environment(AriaAppState.self) private var state

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("播放队列 (\(state.queue.count))")
                    .font(.headline)
                Spacer()
                Button("清空") {
                    state.clearQueue()
                }
                .buttonStyle(.borderless)
                .disabled(state.queue.isEmpty)
            }
            .padding(.horizontal, 14)
            .padding(.top, 12)

            if state.queue.isEmpty {
                ContentUnavailableView(
                    "播放队列为空",
                    systemImage: "list.bullet",
                    description: Text("播放任意歌曲后队列将显示在这里")
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollViewReader { proxy in
                    List {
                        ForEach(Array(state.queue.enumerated()), id: \.offset) { idx, track in
                            QueueItemRow(
                                index: idx,
                                track: track,
                                isActive: state.queueIndex == idx,
                                accentColor: state.accentSwiftColor,
                                onPlay: { state.playTracks(state.queue, startAt: idx) },
                                onEnqueueNext: { state.enqueueNext(track) },
                                onRemove: { state.removeFromQueue(at: idx) }
                            )
                            .id(idx)
                        }
                    }
                    .listStyle(.plain)
                    .onAppear {
                        if let cur = state.queueIndex, state.queue.indices.contains(cur) {
                            DispatchQueue.main.async {
                                proxy.scrollTo(cur, anchor: .center)
                            }
                        }
                    }
                }
            }
        }
        .frame(width: 380, height: 460)
    }
}

private struct QueueItemRow: View {
    let index: Int
    let track: Track
    let isActive: Bool
    let accentColor: Color
    let onPlay: () -> Void
    let onEnqueueNext: () -> Void
    let onRemove: () -> Void
    @State private var isHovered = false

    var body: some View {
        HStack(spacing: 10) {
            Group {
                if isActive {
                    Image(systemName: "speaker.wave.2.fill")
                        .font(.caption)
                        .foregroundStyle(accentColor)
                } else {
                    Text("\(index + 1)")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
            }
            .frame(width: 20, alignment: .center)

            CoverArtView(url: track.coverUrl, size: 34, cornerRadius: 5)

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 5) {
                    Text(track.name)
                        .font(.callout.weight(isActive ? .semibold : .regular))
                        .foregroundStyle(isActive ? accentColor : .primary)
                        .lineLimit(1)
                    Text(AriaFormatting.sourceLabel(track.source))
                        .font(.caption2)
                        .padding(.horizontal, 4)
                        .padding(.vertical, 1)
                        .background(.quaternary, in: RoundedRectangle(cornerRadius: 3))
                        .foregroundStyle(.secondary)
                }
                Text(track.artist)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 6)

            if isHovered {
                Button(action: onRemove) {
                    Image(systemName: "xmark")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.borderless)
                .help("从队列移除")
            }
        }
        .padding(.vertical, 3)
        .contentShape(Rectangle())
        .onHover { isHovered = $0 }
        .onTapGesture(perform: onPlay)
        .contextMenu {
            Button("播放", action: onPlay)
            Button("下一首播放", action: onEnqueueNext)
            Divider()
            Button("从队列移除", role: .destructive, action: onRemove)
        }
    }
}
