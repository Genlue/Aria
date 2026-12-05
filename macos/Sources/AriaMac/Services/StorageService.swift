import Foundation

/// Persists library.json, stats.json, downloads.json, and lx_sources/ in ~/Library/Application Support/Aria
/// using exact schema parity with Aria Windows/Android.
final class StorageService: @unchecked Sendable {
    let baseDir: URL
    let lxSourcesDir: URL
    let defaultDownloadDir: URL

    private let lock = NSLock()
    private var library: LibraryState
    private var playStats: PlayStats
    private var downloads: [DownloadRecord]
    private var lxSources: [LxSourceMeta]

    private let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.outputFormatting = [.prettyPrinted, .sortedKeys]
        return e
    }()
    private let decoder = JSONDecoder()

    init(baseDir customBaseDir: URL? = nil) {
        let fm = FileManager.default
        let resolvedBaseDir: URL
        if let customBaseDir {
            resolvedBaseDir = customBaseDir
        } else {
            let appSupport = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
                ?? fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support")
            resolvedBaseDir = appSupport.appendingPathComponent("Aria", isDirectory: true)
        }
        self.baseDir = resolvedBaseDir
        self.lxSourcesDir = resolvedBaseDir.appendingPathComponent("lx_sources", isDirectory: true)
        let musicDir = fm.urls(for: .musicDirectory, in: .userDomainMask).first
            ?? fm.homeDirectoryForCurrentUser.appendingPathComponent("Music")
        self.defaultDownloadDir = customBaseDir?.appendingPathComponent("downloads", isDirectory: true)
            ?? musicDir.appendingPathComponent("Aria", isDirectory: true)

        try? fm.createDirectory(at: baseDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: lxSourcesDir, withIntermediateDirectories: true)

        var loadedLib = Self.readJSON(LibraryState.self, at: baseDir.appendingPathComponent("library.json"), decoder: decoder) ?? LibraryState()
        if !Self.isValidMacOSPath(loadedLib.settings.downloadDir) {
            loadedLib.settings.downloadDir = defaultDownloadDir.path
        }
        loadedLib.settings.localFolders = loadedLib.settings.localFolders.filter { Self.isValidMacOSPath($0) }
        self.library = loadedLib
        self.playStats = Self.readJSON(PlayStats.self, at: baseDir.appendingPathComponent("stats.json"), decoder: decoder) ?? PlayStats()
        self.downloads = Self.readJSON([DownloadRecord].self, at: baseDir.appendingPathComponent("downloads.json"), decoder: decoder) ?? []
        self.lxSources = Self.readJSON([LxSourceMeta].self, at: lxSourcesDir.appendingPathComponent("index.json"), decoder: decoder) ?? []
    }

    /// Rejects empty paths, NUL bytes, Windows drive paths (`C:\` / `C:/`), UNC (`\\...`), and non-rooted paths.
    static func isValidMacOSPath(_ path: String) -> Bool {
        let trimmed = path.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !trimmed.contains("\0") else { return false }
        if trimmed.hasPrefix("\\\\") { return false }
        if trimmed.count >= 2 {
            let chars = Array(trimmed.prefix(2))
            if chars[0].isASCII && chars[0].isLetter && chars[1] == ":" {
                return false
            }
        }
        return trimmed.hasPrefix("/") || trimmed == "~" || trimmed.hasPrefix("~/")
    }

    @discardableResult
    static func validateLxSourceId(_ id: String) throws -> String {
        let trimmed = id.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              trimmed != ".",
              !trimmed.contains("/"),
              !trimmed.contains("\\"),
              !trimmed.contains(".."),
              !trimmed.contains("\0") else {
            throw MusicSourceError.invalidResponse("无效的音源 ID")
        }
        return trimmed
    }

    private static func readJSON<T: Decodable>(_ type: T.Type, at url: URL, decoder: JSONDecoder) -> T? {
        guard let data = try? Data(contentsOf: url) else { return nil }
        return try? decoder.decode(T.self, from: data)
    }

    private func writeAtomic<T: Encodable>(_ value: T, to url: URL) throws {
        let data = try encoder.encode(value)
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: url, options: .atomic)
    }

    func getLibrary() -> LibraryState { lock.withLock { library } }
    func getSettings() -> AppSettings { lock.withLock { library.settings } }
    func getPlayStats() -> [TrackPlayStat] {
        lock.withLock {
            playStats.tracks.sorted {
                if $0.playCount != $1.playCount { return $0.playCount > $1.playCount }
                return $0.lastPlayedAt > $1.lastPlayedAt
            }
        }
    }
    func getDownloads() -> [DownloadRecord] { lock.withLock { downloads } }
    func listLxSources() -> [LxSourceMeta] { lock.withLock { lxSources } }

    func saveSettings(_ settings: AppSettings) throws -> AppSettings {
        var next = settings
        next.accentColor = AriaAppInfo.normalizeAccentKey(next.accentColor)
        if !Self.isValidMacOSPath(next.downloadDir) {
            next.downloadDir = defaultDownloadDir.path
        }
        next.localFolders = next.localFolders.filter { Self.isValidMacOSPath($0) }
        next.pageSize = next.pageSize == 0 ? 50 : min(max(next.pageSize, 10), 500)
        let snapshot = lock.withLock { () -> LibraryState in
            library.settings = next
            return library
        }
        try writeAtomic(snapshot, to: baseDir.appendingPathComponent("library.json"))
        return next
    }

    func updateLibrary(_ mutate: (inout LibraryState) -> Void) throws -> LibraryState {
        let snapshot = lock.withLock { () -> LibraryState in
            mutate(&library)
            return library
        }
        try writeAtomic(snapshot, to: baseDir.appendingPathComponent("library.json"))
        return snapshot
    }

    func toggleFavorite(_ track: Track) throws -> Bool {
        var isFav = false
        let snapshot = lock.withLock { () -> LibraryState in
            if let idx = library.favorites.firstIndex(where: { $0.id == track.id && $0.source == track.source }) {
                library.favorites.remove(at: idx)
                isFav = false
            } else {
                library.favorites.insert(track, at: 0)
                isFav = true
            }
            return library
        }
        try writeAtomic(snapshot, to: baseDir.appendingPathComponent("library.json"))
        return isFav
    }

    func createPlaylist(name: String, description: String = "", tracks: [Track] = []) throws -> UserPlaylist {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw MusicSourceError.invalidResponse("歌单名称不能为空") }
        let now = UInt64(Date().timeIntervalSince1970)
        var seen = Set<String>()
        let deduped = tracks.filter { seen.insert($0.key).inserted }
        let pl = UserPlaylist(name: trimmed, createdAt: now, updatedAt: now, description: description, tracks: deduped)
        _ = try updateLibrary { $0.playlists.append(pl) }
        return pl
    }

    func deletePlaylist(id: String) throws {
        _ = try updateLibrary { $0.playlists.removeAll { $0.id == id } }
    }

    func renamePlaylist(id: String, newName: String) throws {
        let trimmed = newName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        _ = try updateLibrary { lib in
            if let idx = lib.playlists.firstIndex(where: { $0.id == id }) {
                lib.playlists[idx].name = trimmed
                lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
            }
        }
    }

    func addTrack(_ track: Track, toPlaylistId id: String) throws {
        _ = try updateLibrary { lib in
            if let idx = lib.playlists.firstIndex(where: { $0.id == id }),
               !lib.playlists[idx].tracks.contains(where: { $0.key == track.key }) {
                lib.playlists[idx].tracks.append(track)
                lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
            }
        }
    }

    func removeTrack(key: String, fromPlaylistId id: String) throws {
        _ = try updateLibrary { lib in
            if let idx = lib.playlists.firstIndex(where: { $0.id == id }) {
                lib.playlists[idx].tracks.removeAll { $0.key == key }
                lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
            }
        }
    }

    func dedupPlaylist(id: String) throws {
        _ = try updateLibrary { lib in
            if let idx = lib.playlists.firstIndex(where: { $0.id == id }) {
                var seen = Set<String>()
                lib.playlists[idx].tracks = lib.playlists[idx].tracks.filter { seen.insert($0.key).inserted }
            }
        }
    }

    func updatePlaylist(id: String, name: String?, description: String?, coverUrl: String??, pinned: Bool?) throws {
        if let name {
            let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else {
                throw MusicSourceError.invalidResponse("歌单名称不能为空")
            }
        }
        _ = try updateLibrary { lib in
            guard let idx = lib.playlists.firstIndex(where: { $0.id == id }) else { return }
            if let name {
                lib.playlists[idx].name = name.trimmingCharacters(in: .whitespacesAndNewlines)
            }
            if let description {
                lib.playlists[idx].description = description.trimmingCharacters(in: .whitespacesAndNewlines)
            }
            if let coverUrl {
                if let raw = coverUrl {
                    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
                    lib.playlists[idx].coverUrl = trimmed.isEmpty ? nil : trimmed
                } else {
                    lib.playlists[idx].coverUrl = nil
                }
            }
            if let pinned {
                lib.playlists[idx].pinned = pinned
            }
            lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
        }
    }

    func reorderPlaylists(_ orderedIds: [String]) throws {
        _ = try updateLibrary { lib in
            var remaining = lib.playlists
            var reordered: [UserPlaylist] = []
            reordered.reserveCapacity(remaining.count)
            for id in orderedIds {
                if let pos = remaining.firstIndex(where: { $0.id == id }) {
                    reordered.append(remaining.remove(at: pos))
                }
            }
            reordered.append(contentsOf: remaining)
            lib.playlists = reordered
        }
    }

    func duplicatePlaylist(id: String) throws -> UserPlaylist {
        var duplicated: UserPlaylist?
        _ = try updateLibrary { lib in
            guard let idx = lib.playlists.firstIndex(where: { $0.id == id }) else { return }
            let src = lib.playlists[idx]
            let now = UInt64(Date().timeIntervalSince1970)
            let copy = UserPlaylist(
                id: UUID().uuidString,
                name: "\(src.name) (副本)",
                createdAt: now,
                updatedAt: now,
                description: src.description,
                coverUrl: src.coverUrl,
                pinned: false,
                tracks: src.tracks
            )
            lib.playlists.insert(copy, at: min(idx + 1, lib.playlists.count))
            duplicated = copy
        }
        guard let duplicated else {
            throw MusicSourceError.invalidResponse("歌单不存在")
        }
        return duplicated
    }

    func clearPlaylist(id: String) throws {
        _ = try updateLibrary { lib in
            if let idx = lib.playlists.firstIndex(where: { $0.id == id }) {
                lib.playlists[idx].tracks.removeAll()
                lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
            }
        }
    }

    func sortPlaylist(id: String, by option: PlaylistSortOption) throws {
        _ = try updateLibrary { lib in
            guard let idx = lib.playlists.firstIndex(where: { $0.id == id }) else { return }
            switch option {
            case .nameAsc:
                lib.playlists[idx].tracks.sort {
                    let c = $0.name.localizedCaseInsensitiveCompare($1.name)
                    if c != .orderedSame { return c == .orderedAscending }
                    return $0.artist.localizedCaseInsensitiveCompare($1.artist) == .orderedAscending
                }
            case .artistAsc:
                lib.playlists[idx].tracks.sort {
                    let c = $0.artist.localizedCaseInsensitiveCompare($1.artist)
                    if c != .orderedSame { return c == .orderedAscending }
                    return $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
                }
            case .albumAsc:
                lib.playlists[idx].tracks.sort {
                    let c = $0.album.localizedCaseInsensitiveCompare($1.album)
                    if c != .orderedSame { return c == .orderedAscending }
                    return $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
                }
            case .durationDesc:
                lib.playlists[idx].tracks.sort {
                    if $0.durationMs != $1.durationMs { return $0.durationMs > $1.durationMs }
                    return $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
                }
            case .source:
                lib.playlists[idx].tracks.sort {
                    let c = $0.source.localizedCaseInsensitiveCompare($1.source)
                    if c != .orderedSame { return c == .orderedAscending }
                    return $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
                }
            case .reverse:
                lib.playlists[idx].tracks.reverse()
            }
            lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
        }
    }

    func moveTrackInPlaylist(playlistId: String, fromIndex: Int, toIndex: Int) throws {
        _ = try updateLibrary { lib in
            guard let idx = lib.playlists.firstIndex(where: { $0.id == playlistId }) else { return }
            let count = lib.playlists[idx].tracks.count
            guard fromIndex >= 0, fromIndex < count, toIndex >= 0, toIndex < count, fromIndex != toIndex else { return }
            let item = lib.playlists[idx].tracks.remove(at: fromIndex)
            lib.playlists[idx].tracks.insert(item, at: toIndex)
            lib.playlists[idx].updatedAt = UInt64(Date().timeIntervalSince1970)
        }
    }

    func replaceTrack(oldKey: String, with newTrack: Track) throws -> LibraryState {
        try updateLibrary { lib in
            for i in lib.favorites.indices where lib.favorites[i].key == oldKey {
                lib.favorites[i] = newTrack
            }
            for pIdx in lib.playlists.indices {
                for tIdx in lib.playlists[pIdx].tracks.indices where lib.playlists[pIdx].tracks[tIdx].key == oldKey {
                    lib.playlists[pIdx].tracks[tIdx] = newTrack
                }
            }
        }
    }

    func recordHistory(_ track: Track) throws {
        _ = try updateLibrary { lib in
            lib.history.removeAll { $0.key == track.key }
            lib.history.insert(track, at: 0)
            if lib.history.count > 200 { lib.history = Array(lib.history.prefix(200)) }
        }
    }

    func clearHistory() throws {
        _ = try updateLibrary { $0.history.removeAll() }
    }

    func recordPlay(track: Track, playedMs: UInt64) throws {
        let now = UInt64(Date().timeIntervalSince1970)
        let snapshot = lock.withLock { () -> PlayStats in
            if let idx = playStats.tracks.firstIndex(where: { $0.track.key == track.key }) {
                playStats.tracks[idx].track = track
                playStats.tracks[idx].playCount += 1
                playStats.tracks[idx].lastPlayedAt = now
                playStats.tracks[idx].totalPlayedMs += playedMs
            } else {
                playStats.tracks.append(TrackPlayStat(track: track, playCount: 1, lastPlayedAt: now, totalPlayedMs: playedMs))
            }
            playStats.updatedAt = now
            return playStats
        }
        try writeAtomic(snapshot, to: baseDir.appendingPathComponent("stats.json"))
    }

    func clearStats() throws {
        let empty = lock.withLock { () -> PlayStats in
            playStats = PlayStats()
            return playStats
        }
        try writeAtomic(empty, to: baseDir.appendingPathComponent("stats.json"))
    }

    func addDownloadRecord(_ record: DownloadRecord) throws {
        let snapshot = lock.withLock { () -> [DownloadRecord] in
            downloads.removeAll { $0.track.key == record.track.key }
            downloads.insert(record, at: 0)
            return downloads
        }
        try writeAtomic(snapshot, to: baseDir.appendingPathComponent("downloads.json"))
    }

    func removeDownloadRecord(id: String, deleteFile: Bool) throws {
        var pathsToDelete: [String] = []
        let snapshot = lock.withLock { () -> [DownloadRecord] in
            if deleteFile {
                pathsToDelete = downloads.filter { $0.id == id && !$0.filePath.isEmpty }.map(\.filePath)
            }
            downloads.removeAll { $0.id == id }
            return downloads
        }
        if deleteFile {
            let fm = FileManager.default
            for path in pathsToDelete {
                try? fm.removeItem(at: URL(fileURLWithPath: path))
            }
        }
        try writeAtomic(snapshot, to: baseDir.appendingPathComponent("downloads.json"))
    }

    // MARK: - LX Custom Sources

    func importLxSource(scriptText: String, originUrl: String?) throws -> LxSourceMeta {
        var meta = LxRuntimeService.parseMeta(scriptText: scriptText)
        let safeId = try Self.validateLxSourceId(UUID().uuidString)
        meta.id = safeId
        meta.originUrl = originUrl
        meta.enabled = true
        let scriptUrl = lxSourcesDir.appendingPathComponent("\(safeId).js")
        try scriptText.data(using: .utf8)?.write(to: scriptUrl, options: .atomic)
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            lxSources.append(meta)
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        return meta
    }

    func removeLxSource(id: String) throws {
        let safeId = try Self.validateLxSourceId(id)
        try? FileManager.default.removeItem(at: lxSourcesDir.appendingPathComponent("\(safeId).js"))
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            lxSources.removeAll { $0.id == safeId }
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        _ = try updateLibrary { lib in
            var ids = lib.settings.effectiveLxSourceIds
            ids.removeAll { $0 == safeId }
            lib.settings.activeLxSourceIds = ids
            lib.settings.activeLxSourceId = ids.first
        }
    }

    func setActiveLxSources(_ ids: [String]) throws {
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            for i in lxSources.indices {
                lxSources[i].enabled = ids.contains(lxSources[i].id)
            }
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        _ = try updateLibrary { lib in
            lib.settings.activeLxSourceIds = ids
            lib.settings.activeLxSourceId = ids.first
        }
    }

    func reorderLxSources(_ orderedIds: [String]) throws {
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            var remaining = lxSources
            var reordered: [LxSourceMeta] = []
            reordered.reserveCapacity(remaining.count)
            for id in orderedIds {
                if let pos = remaining.firstIndex(where: { $0.id == id }) {
                    reordered.append(remaining.remove(at: pos))
                }
            }
            reordered.append(contentsOf: remaining)
            lxSources = reordered
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        _ = try updateLibrary { lib in
            let currentActive = lib.settings.effectiveLxSourceIds
            let aligned = snapshot.map(\.id).filter { currentActive.contains($0) }
            if lib.settings.activeLxSourceIds != nil || !aligned.isEmpty {
                lib.settings.activeLxSourceIds = aligned
                lib.settings.activeLxSourceId = aligned.first
            }
        }
    }

    func refreshLxSource(id: String, scriptText: String, originUrl: String?) throws -> LxSourceMeta {
        let safeId = try Self.validateLxSourceId(id)
        guard !scriptText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw MusicSourceError.invalidResponse("音源脚本不能为空")
        }
        let exists = lock.withLock { lxSources.contains { $0.id == safeId } }
        guard exists else {
            throw MusicSourceError.invalidResponse("未找到音源: \(safeId)")
        }

        let parsed = LxRuntimeService.parseMeta(scriptText: scriptText)
        let scriptUrl = lxSourcesDir.appendingPathComponent("\(safeId).js")
        try scriptText.data(using: .utf8)?.write(to: scriptUrl, options: .atomic)

        var updatedMeta: LxSourceMeta?
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            if let idx = lxSources.firstIndex(where: { $0.id == safeId }) {
                lxSources[idx].name = parsed.name
                lxSources[idx].version = parsed.version
                lxSources[idx].author = parsed.author
                lxSources[idx].description = parsed.description
                lxSources[idx].homepage = parsed.homepage
                if let originUrl {
                    lxSources[idx].originUrl = originUrl
                }
                updatedMeta = lxSources[idx]
            }
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        guard let updatedMeta else {
            throw MusicSourceError.invalidResponse("未找到音源: \(safeId)")
        }
        return updatedMeta
    }

    func getLxScript(id: String) throws -> String {
        let safeId = try Self.validateLxSourceId(id)
        let url = lxSourcesDir.appendingPathComponent("\(safeId).js")
        return try String(contentsOf: url, encoding: .utf8)
    }

    func replaceLxSources(_ metas: [LxSourceMeta], scripts: [String: String]) throws {
        var sanitizedMetas: [LxSourceMeta] = []
        sanitizedMetas.reserveCapacity(metas.count)
        for var meta in metas {
            meta.id = try Self.validateLxSourceId(meta.id)
            sanitizedMetas.append(meta)
        }
        var sanitizedScripts: [String: String] = [:]
        sanitizedScripts.reserveCapacity(scripts.count)
        for (id, script) in scripts {
            let safeId = try Self.validateLxSourceId(id)
            sanitizedScripts[safeId] = script
        }

        for old in listLxSources() {
            if let safeOldId = try? Self.validateLxSourceId(old.id) {
                try? FileManager.default.removeItem(at: lxSourcesDir.appendingPathComponent("\(safeOldId).js"))
            }
        }
        for (safeId, script) in sanitizedScripts {
            try script.data(using: .utf8)?.write(to: lxSourcesDir.appendingPathComponent("\(safeId).js"), options: .atomic)
        }
        lock.withLock { lxSources = sanitizedMetas }
        try writeAtomic(sanitizedMetas, to: lxSourcesDir.appendingPathComponent("index.json"))
    }
}
