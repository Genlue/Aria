import AppKit
import AVFoundation
import Foundation
import Observation
import SwiftUI

@Observable
@MainActor
final class AriaAppState {
    // Services
    let storage = StorageService()
    let musicEngine = MusicEngine()
    let lxRuntime = LxRuntimeService()
    let audioProxy = AudioProxyServer()
    let player = AudioPlayerService()
    let backupService = BackupWebDAVService()
    let cache: CacheService

    // Navigation & Shell
    var selectedPage: AppSidebarPage = .discover
    var selectedPlaylistId: String? = nil
    var nowPlayingOpen: Bool = false
    var queuePopoverOpen: Bool = false
    var playlistPickerTrack: Track? = nil
    var fallbackPickerTrack: Track? = nil
    var fallbackCandidates: [Track] = []
    var loadingFallback: Bool = false
    var toastMessage: String? = nil

    // Playback State
    var currentTrack: Track? = nil
    var queue: [Track] = []
    var queueIndex: Int? = nil
    var playMode: PlayMode = .loopList
    var isPlaying: Bool = false
    var isLoadingStream: Bool = false
    var currentMs: UInt64 = 0
    var durationMs: UInt64 = 0
    var volume: Double = 0.8
    var isMuted: Bool = false
    var activeQualityLabel: String? = nil
    var activeSourceLabel: String? = nil

    // Lyrics
    var lyrics: [LyricLine] = []
    var activeLyricIndex: Int? = nil

    // Library & Settings
    var favorites: [Track] = []
    var playlists: [UserPlaylist] = []
    var history: [Track] = []
    var settings: AppSettings = AppSettings()
    var playStats: [TrackPlayStat] = []
    var downloads: [DownloadRecord] = []
    var localTracks: [Track] = []
    var lxSources: [LxSourceMeta] = []
    var lxInitResults: [String: LxInitResult] = [:]

    // Search
    var searchQuery: String = ""
    var searchSource: String = "all"
    var searchResults: [Track] = []
    var isSearching: Bool = false

    // Stats & Shuffle tracking
    private var playGeneration: UInt64 = 0
    private var shuffleHistory: [String] = []
    private var listenAccumMs: UInt64 = 0
    private var lastTickMs: UInt64 = 0
    private var listenCounted: Bool = false

    init() {
        self.cache = CacheService(baseDir: storage.baseDir)
        try? audioProxy.start()
        loadInitialData()
        wirePlayerCallbacks()
    }

    private func loadInitialData() {
        let lib = storage.getLibrary()
        favorites = lib.favorites
        playlists = lib.playlists
        history = lib.history
        settings = lib.settings
        volume = lib.settings.volume
        playMode = PlayMode(rawValue: lib.settings.playMode) ?? .loopList
        playStats = storage.getPlayStats()
        downloads = storage.getDownloads()
        lxSources = storage.listLxSources()
        player.setVolume(volume)

        Task {
            await syncActiveLxSources()
            await scanLocalFolders()
        }
    }

    private func wirePlayerCallbacks() {
        player.onTimeUpdate = { [weak self] cur, dur in
            guard let self else { return }
            self.currentMs = cur
            if dur > 0 { self.durationMs = dur }
            self.updateActiveLyric(at: cur)
            self.trackListenProgress(curMs: cur)
        }
        player.onPlayingChanged = { [weak self] playing in
            self?.isPlaying = playing
        }
        player.onEnded = { [weak self] in
            self?.handleTrackEnded()
        }
        player.onError = { [weak self] msg in
            self?.isLoadingStream = false
            self?.showToast("播放失败：\(msg)")
        }
        player.onRemoteCommand = { [weak self] cmd, ms in
            guard let self else { return }
            switch cmd {
            case "play": self.player.play()
            case "pause": self.player.pause()
            case "toggle": self.togglePlay()
            case "next": self.playNext()
            case "prev": self.playPrev()
            case "seek": self.seek(ms: ms)
            default: break
            }
        }
    }

    func showToast(_ message: String) {
        toastMessage = message
        Task {
            try? await Task.sleep(nanoseconds: 2_800_000_000)
            if self.toastMessage == message {
                self.toastMessage = nil
            }
        }
    }

    var accentSwiftColor: Color {
        switch settings.accentColor.lowercased() {
        case "blue", "#0a84ff": return Color(red: 0.04, green: 0.52, blue: 1.0)
        case "pink", "rose", "#ff2d55": return Color(red: 1.0, green: 0.18, blue: 0.33)
        case "orange", "amber", "#ff9f0a": return Color(red: 1.0, green: 0.62, blue: 0.04)
        case "green", "#30d158": return Color(red: 0.19, green: 0.82, blue: 0.35)
        case "teal", "cyan", "#32ade6": return Color(red: 0.20, green: 0.68, blue: 0.90)
        case "purple", "#af52de": return Color(red: 0.69, green: 0.32, blue: 0.87)
        default: return Color(red: 0.37, green: 0.36, blue: 0.90) // Indigo
        }
    }

    // MARK: - Playback Controls

    func playTracks(_ tracks: [Track], startAt idx: Int = 0) {
        guard !tracks.isEmpty else { return }
        let safeIdx = min(max(0, idx), tracks.count - 1)
        queue = tracks
        queueIndex = safeIdx
        playTrackInternal(tracks[safeIdx])
    }

    func playSingle(_ track: Track) {
        if let idx = queue.firstIndex(where: { $0.key == track.key }) {
            queueIndex = idx
        } else {
            queue.insert(track, at: 0)
            queueIndex = 0
        }
        playTrackInternal(track)
    }

    func enqueueNext(_ track: Track) {
        queue.removeAll { $0.key == track.key }
        if let cur = queueIndex, cur + 1 <= queue.count {
            queue.insert(track, at: cur + 1)
        } else {
            queue.append(track)
        }
        showToast("已添加到下一首播放：\(track.name)")
    }

    func togglePlay() {
        if currentTrack == nil, let first = queue.first {
            playTracks(queue, startAt: 0)
            return
        }
        if isPlaying { player.pause() } else { player.play() }
    }

    func seek(ms: UInt64) {
        currentMs = ms
        player.seek(ms: ms)
        updateActiveLyric(at: ms)
    }

    func setVolume(_ vol: Double) {
        let v = max(0, min(1, vol))
        volume = v
        player.setVolume(v)
        settings.volume = v
        _ = try? storage.saveSettings(settings)
    }

    func toggleMute() {
        isMuted.toggle()
        player.setMuted(isMuted)
    }

    func cyclePlayMode() {
        playMode = playMode.next
        settings.playMode = playMode.rawValue
        _ = try? storage.saveSettings(settings)
        showToast("播放模式：\(playMode.label)")
    }

    func playNext() {
        guard !queue.isEmpty else { return }
        if playMode == .shuffle && queue.count > 1 {
            if let cur = currentTrack { shuffleHistory.append(cur.key) }
            let curIdx = queueIndex ?? 0
            var nextIdx = Int.random(in: 0..<queue.count)
            if nextIdx == curIdx { nextIdx = (curIdx + 1) % queue.count }
            queueIndex = nextIdx
            playTrackInternal(queue[nextIdx])
            return
        }
        let nextIdx = ((queueIndex ?? -1) + 1) % queue.count
        queueIndex = nextIdx
        playTrackInternal(queue[nextIdx])
    }

    func playPrev() {
        guard !queue.isEmpty else { return }
        if playMode == .shuffle, let lastKey = shuffleHistory.popLast(),
           let idx = queue.firstIndex(where: { $0.key == lastKey }) {
            queueIndex = idx
            playTrackInternal(queue[idx])
            return
        }
        let cur = queueIndex ?? 0
        let prevIdx = cur == 0 ? (queue.count - 1) : (cur - 1)
        queueIndex = prevIdx
        playTrackInternal(queue[prevIdx])
    }

    private func handleTrackEnded() {
        if playMode == .loopOne, let cur = currentTrack {
            playTrackInternal(cur)
        } else {
            playNext()
        }
    }

    private func playTrackInternal(_ track: Track) {
        playGeneration += 1
        let gen = playGeneration
        currentTrack = track
        isLoadingStream = true
        currentMs = 0
        durationMs = track.durationMs
        lyrics = []
        activeLyricIndex = nil
        listenAccumMs = 0
        lastTickMs = 0
        listenCounted = false

        try? storage.recordHistory(track)
        history = storage.getLibrary().history

        // Fetch lyrics asynchronously
        Task {
            let lyricData: LyricData
            if let cached = cache.lookupLyric(track: track) {
                lyricData = cached
            } else {
                lyricData = await musicEngine.getLyric(track: track)
                if settings.cacheEnabled && !lyricData.lyric.isEmpty {
                    cache.saveLyric(track: track, lyric: lyricData)
                }
            }
            guard self.playGeneration == gen else { return }
            self.lyrics = LrcParser.parse(lrc: lyricData.lyric, tlyric: lyricData.tlyric)
        }

        // Resolve playable audio URL (cache -> LX custom sources -> built-in engine)
        Task {
            do {
                let resolved = try await resolvePlayableUrl(for: track)
                guard self.playGeneration == gen else { return }
                let playUrl: String
                if resolved.url.hasPrefix("/") {
                    playUrl = audioProxy.register(url: resolved.url, headers: [:])
                } else if !resolved.headers.isEmpty {
                    playUrl = audioProxy.register(url: resolved.url, headers: resolved.headers)
                } else {
                    playUrl = resolved.url
                }
                self.activeQualityLabel = resolved.quality.uppercased()
                self.activeSourceLabel = AriaFormatting.sourceLabel(resolved.source)
                self.isLoadingStream = false
                self.player.loadAndPlay(
                    urlString: playUrl,
                    title: track.name,
                    artist: track.artist,
                    album: track.album,
                    coverUrl: track.coverUrl,
                    durationMs: track.durationMs
                )
            } catch {
                guard self.playGeneration == gen else { return }
                self.isLoadingStream = false
                self.showToast("无法播放《\(track.name)》：\(error.localizedDescription)")
            }
        }
    }

    private func resolvePlayableUrl(for track: Track) async throws -> StreamInfo {
        if track.source == "local" {
            let localPath = track.extra.objectValue?["filePath"]?.stringValue ?? track.id
            return StreamInfo(url: localPath, proxyUrl: localPath, quality: "LOCAL", source: "local", headers: [:], cached: true, cacheKind: nil)
        }
        if let (cachedUrl, entry) = cache.lookupAudio(track: track, quality: settings.quality, libraryEnabled: settings.libraryDownloadCacheEnabled) {
            return StreamInfo(url: cachedUrl.path, proxyUrl: cachedUrl.path, quality: entry.actualQuality, source: entry.actualSource, headers: [:], cached: true, cacheKind: "cache")
        }

        // 1. Try enabled LX custom sources in priority order
        let activeLx = settings.effectiveLxSourceIds.filter { lxInitResults[$0]?.ok == true }
        for sid in activeLx {
            if let lxRes = try? await lxRuntime.requestMusicUrl(source: track.source, track: track, quality: settings.quality, sourceId: sid) {
                cacheAudioIfNeeded(track: track, quality: lxRes.quality, source: track.source, url: lxRes.url, headers: [:])
                return StreamInfo(url: lxRes.url, proxyUrl: lxRes.url, quality: lxRes.quality, source: track.source, headers: [:], cached: false, cacheKind: nil)
            }
        }

        // 2. Try cross-source LX fallback
        if !activeLx.isEmpty {
            let candidates = await musicEngine.findFallbackCandidates(for: track)
            for cand in candidates {
                for sid in activeLx {
                    if let lxRes = try? await lxRuntime.requestMusicUrl(source: cand.source, track: cand, quality: settings.quality, sourceId: sid) {
                        cacheAudioIfNeeded(track: track, quality: lxRes.quality, source: cand.source, url: lxRes.url, headers: [:])
                        return StreamInfo(url: lxRes.url, proxyUrl: lxRes.url, quality: lxRes.quality, source: cand.source, headers: [:], cached: false, cacheKind: nil)
                    }
                }
            }
        }

        // 3. Built-in MusicEngine fallback
        let info = try await musicEngine.getUrl(track: track, quality: settings.quality)
        cacheAudioIfNeeded(track: track, quality: info.quality, source: info.source, url: info.url, headers: info.headers)
        return info
    }

    private func cacheAudioIfNeeded(track: Track, quality: String, source: String, url: String, headers: [String: String]) {
        let isLib = settings.libraryDownloadCacheEnabled && isTrackInLibrary(track)
        if isLib || settings.cacheEnabled {
            cache.scheduleAudioCache(
                track: track, requestedQuality: settings.quality, actualQuality: quality,
                actualSource: source, urlString: url, headers: headers,
                isLibrary: isLib, maxMb: settings.cacheMaxMb
            )
        }
    }

    private func updateActiveLyric(at ms: UInt64) {
        guard !lyrics.isEmpty else { activeLyricIndex = nil; return }
        var idx: Int? = nil
        for (i, line) in lyrics.enumerated() {
            if line.timeMs <= ms + 120 { idx = i } else { break }
        }
        if activeLyricIndex != idx { activeLyricIndex = idx }
    }

    private func trackListenProgress(curMs: UInt64) {
        if curMs > lastTickMs && curMs - lastTickMs < 2000 {
            listenAccumMs += (curMs - lastTickMs)
        }
        lastTickMs = curMs
        if !listenCounted && listenAccumMs >= 15_000, let track = currentTrack {
            listenCounted = true
            try? storage.recordPlay(track: track, playedMs: listenAccumMs)
            playStats = storage.getPlayStats()
        }
    }

    // MARK: - Search

    func performSearch() {
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty else { return }
        selectedPage = .search
        isSearching = true
        Task {
            do {
                let res = try await musicEngine.search(source: searchSource, keyword: q, page: 1, limit: settings.pageSize)
                self.searchResults = res.tracks
            } catch {
                self.showToast("搜索失败：\(error.localizedDescription)")
            }
            self.isSearching = false
        }
    }

    // MARK: - Library & Favorites

    func isFavorite(_ track: Track) -> Bool {
        favorites.contains { $0.key == track.key }
    }

    func isTrackInLibrary(_ track: Track) -> Bool {
        isFavorite(track) || playlists.contains { pl in pl.tracks.contains { $0.key == track.key } }
    }

    func toggleFavorite(_ track: Track) {
        if let added = try? storage.toggleFavorite(track) {
            favorites = storage.getLibrary().favorites
            showToast(added ? "已添加到我喜欢的音乐" : "已取消喜欢")
        }
    }

    func createPlaylist(name: String, tracks: [Track] = []) {
        do {
            let pl = try storage.createPlaylist(name: name, tracks: tracks)
            playlists = storage.getLibrary().playlists
            selectedPlaylistId = pl.id
            showToast("已创建歌单「\(pl.name)」")
        } catch {
            showToast(error.localizedDescription)
        }
    }

    func deletePlaylist(id: String) {
        try? storage.deletePlaylist(id: id)
        playlists = storage.getLibrary().playlists
        if selectedPlaylistId == id { selectedPlaylistId = playlists.first?.id }
    }

    func addTrack(_ track: Track, toPlaylistId id: String) {
        try? storage.addTrack(track, toPlaylistId: id)
        playlists = storage.getLibrary().playlists
        showToast("已添加到歌单")
    }

    func removeTrack(key: String, fromPlaylistId id: String) {
        try? storage.removeTrack(key: key, fromPlaylistId: id)
        playlists = storage.getLibrary().playlists
    }

    // MARK: - Fallback Source Picker

    func openFallbackPicker(for track: Track) {
        fallbackPickerTrack = track
        fallbackCandidates = []
        loadingFallback = true
        Task {
            let cands = await musicEngine.findFallbackCandidates(for: track)
            self.fallbackCandidates = cands
            self.loadingFallback = false
        }
    }

    func applyFallbackTrack(old: Track, replacement: Track) {
        if let lib = try? storage.replaceTrack(oldKey: old.key, with: replacement) {
            favorites = lib.favorites
            playlists = lib.playlists
        }
        fallbackPickerTrack = nil
        playSingle(replacement)
    }

    // MARK: - Downloads & Local Music

    func downloadTrack(_ track: Track) {
        Task {
            do {
                let info = try await resolvePlayableUrl(for: track)
                let dlDir = URL(fileURLWithPath: settings.downloadDir, isDirectory: true)
                try FileManager.default.createDirectory(at: dlDir, withIntermediateDirectories: true)
                let safeName = "\(track.artist) - \(track.name)".replacingOccurrences(of: "/", with: "_")
                let ext = info.url.contains(".flac") ? "flac" : (info.url.contains(".m4a") ? "m4a" : "mp3")
                let target = dlDir.appendingPathComponent("\(safeName).\(ext)")

                let data: Data
                if info.url.hasPrefix("/") {
                    data = try Data(contentsOf: URL(fileURLWithPath: info.url))
                } else {
                    let (fetched, _) = try await MusicHTTP.fetchData(url: info.url, headers: info.headers, timeout: 60)
                    data = fetched
                }
                try data.write(to: target, options: .atomic)
                let rec = DownloadRecord(
                    id: UUID().uuidString, track: track, filePath: target.path,
                    sizeBytes: UInt64(data.count), quality: info.quality,
                    downloadedAt: UInt64(Date().timeIntervalSince1970)
                )
                try storage.addDownloadRecord(rec)
                downloads = storage.getDownloads()
                showToast("已下载：\(track.name)")
            } catch {
                showToast("下载失败：\(error.localizedDescription)")
            }
        }
    }

    func scanLocalFolders() async {
        let exts = Set(["mp3", "flac", "wav", "m4a", "ogg", "opus", "aac"])
        var scanned: [Track] = []
        var folders = settings.localFolders
        if folders.isEmpty { folders = [settings.downloadDir] }
        let fm = FileManager.default

        for folder in folders {
            let root = URL(fileURLWithPath: folder, isDirectory: true)
            guard let enumerator = fm.enumerator(at: root, includingPropertiesForKeys: [.isRegularFileKey]) else { continue }
            for case let fileUrl as URL in enumerator {
                guard exts.contains(fileUrl.pathExtension.lowercased()) else { continue }
                let base = fileUrl.deletingPathExtension().lastPathComponent
                let parts = base.components(separatedBy: " - ")
                let artist = parts.count >= 2 ? parts[0].trimmingCharacters(in: .whitespaces) : "未知歌手"
                let title = parts.count >= 2 ? parts.dropFirst().joined(separator: " - ").trimmingCharacters(in: .whitespaces) : base
                scanned.append(Track(
                    id: fileUrl.path, source: "local", name: title, artist: artist,
                    album: "本地音乐", durationMs: 0, coverUrl: nil,
                    qualities: [fileUrl.pathExtension.uppercased()],
                    extra: .object(["filePath": .string(fileUrl.path)])
                ))
            }
        }
        self.localTracks = scanned
    }

    // MARK: - LX Sources

    func importLxFromText(_ text: String, originUrl: String? = nil) {
        do {
            let meta = try storage.importLxSource(scriptText: text, originUrl: originUrl)
            var active = settings.effectiveLxSourceIds
            if !active.contains(meta.id) { active.append(meta.id) }
            try storage.setActiveLxSources(active)
            lxSources = storage.listLxSources()
            settings = storage.getSettings()
            Task { await syncActiveLxSources() }
            showToast("已导入音源：\(meta.name)")
        } catch {
            showToast("导入音源失败：\(error.localizedDescription)")
        }
    }

    func importLxFromUrl(_ urlStr: String) {
        Task {
            do {
                let (data, _) = try await MusicHTTP.fetchData(url: urlStr, timeout: 20)
                guard let text = String(data: data, encoding: .utf8) else {
                    throw MusicSourceError.invalidResponse("脚本编码无效")
                }
                importLxFromText(text, originUrl: urlStr)
            } catch {
                showToast("拉取音源失败：\(error.localizedDescription)")
            }
        }
    }

    func toggleLxSource(_ id: String) {
        var active = settings.effectiveLxSourceIds
        if let idx = active.firstIndex(of: id) { active.remove(at: idx) } else { active.append(id) }
        try? storage.setActiveLxSources(active)
        lxSources = storage.listLxSources()
        settings = storage.getSettings()
        Task { await syncActiveLxSources() }
    }

    func removeLxSource(_ id: String) {
        try? storage.removeLxSource(id: id)
        lxSources = storage.listLxSources()
        settings = storage.getSettings()
        Task { await lxRuntime.unloadSource(id: id) }
    }

    func syncActiveLxSources() async {
        await lxRuntime.unloadAll()
        let activeIds = settings.effectiveLxSourceIds
        var results: [String: LxInitResult] = [:]
        for id in activeIds {
            if let script = try? storage.getLxScript(id: id) {
                let res = await lxRuntime.loadSource(id: id, scriptText: script)
                results[id] = res
            }
        }
        self.lxInitResults = results
    }

    func saveSettings(_ newSettings: AppSettings) {
        if let saved = try? storage.saveSettings(newSettings) {
            settings = saved
        }
    }

    func reloadFromStorage() {
        let lib = storage.getLibrary()
        favorites = lib.favorites
        playlists = lib.playlists
        history = lib.history
        settings = lib.settings
        lxSources = storage.listLxSources()
        Task { await syncActiveLxSources() }
    }
}
