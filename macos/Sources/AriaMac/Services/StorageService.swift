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

    init() {
        let fm = FileManager.default
        let appSupport = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? fm.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support")
        self.baseDir = appSupport.appendingPathComponent("Aria", isDirectory: true)
        self.lxSourcesDir = baseDir.appendingPathComponent("lx_sources", isDirectory: true)
        let musicDir = fm.urls(for: .musicDirectory, in: .userDomainMask).first
            ?? fm.homeDirectoryForCurrentUser.appendingPathComponent("Music")
        self.defaultDownloadDir = musicDir.appendingPathComponent("Aria", isDirectory: true)

        try? fm.createDirectory(at: baseDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: lxSourcesDir, withIntermediateDirectories: true)

        var loadedLib = Self.readJSON(LibraryState.self, at: baseDir.appendingPathComponent("library.json"), decoder: decoder) ?? LibraryState()
        if loadedLib.settings.downloadDir.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            loadedLib.settings.downloadDir = defaultDownloadDir.path
        }
        self.library = loadedLib
        self.playStats = Self.readJSON(PlayStats.self, at: baseDir.appendingPathComponent("stats.json"), decoder: decoder) ?? PlayStats()
        self.downloads = Self.readJSON([DownloadRecord].self, at: baseDir.appendingPathComponent("downloads.json"), decoder: decoder) ?? []
        self.lxSources = Self.readJSON([LxSourceMeta].self, at: lxSourcesDir.appendingPathComponent("index.json"), decoder: decoder) ?? []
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
        if next.downloadDir.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            next.downloadDir = defaultDownloadDir.path
        }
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

    // MARK: - LX Custom Sources

    func importLxSource(scriptText: String, originUrl: String?) throws -> LxSourceMeta {
        var meta = LxRuntimeService.parseMeta(scriptText: scriptText)
        meta.id = UUID().uuidString
        meta.originUrl = originUrl
        meta.enabled = true
        let scriptUrl = lxSourcesDir.appendingPathComponent("\(meta.id).js")
        try scriptText.data(using: .utf8)?.write(to: scriptUrl, options: .atomic)
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            lxSources.append(meta)
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        return meta
    }

    func removeLxSource(id: String) throws {
        try? FileManager.default.removeItem(at: lxSourcesDir.appendingPathComponent("\(id).js"))
        let snapshot = lock.withLock { () -> [LxSourceMeta] in
            lxSources.removeAll { $0.id == id }
            return lxSources
        }
        try writeAtomic(snapshot, to: lxSourcesDir.appendingPathComponent("index.json"))
        _ = try updateLibrary { lib in
            var ids = lib.settings.effectiveLxSourceIds
            ids.removeAll { $0 == id }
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

    func getLxScript(id: String) throws -> String {
        let url = lxSourcesDir.appendingPathComponent("\(id).js")
        return try String(contentsOf: url, encoding: .utf8)
    }

    func replaceLxSources(_ metas: [LxSourceMeta], scripts: [String: String]) throws {
        for old in listLxSources() {
            try? FileManager.default.removeItem(at: lxSourcesDir.appendingPathComponent("\(old.id).js"))
        }
        for (id, script) in scripts {
            try script.data(using: .utf8)?.write(to: lxSourcesDir.appendingPathComponent("\(id).js"), options: .atomic)
        }
        lock.withLock { lxSources = metas }
        try writeAtomic(metas, to: lxSourcesDir.appendingPathComponent("index.json"))
    }
}
