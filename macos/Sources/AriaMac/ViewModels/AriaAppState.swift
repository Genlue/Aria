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
    let updateService = UpdateService()
    let cache: CacheService

    // Navigation & Shell
    var selectedPage: AppSidebarPage = .discover
    var selectedPlaylistId: String? = nil
    private(set) var navBackStack: [(AppSidebarPage, String?)] = []
    private(set) var navForwardStack: [(AppSidebarPage, String?)] = []
    var canGoBack: Bool { !navBackStack.isEmpty }
    var canGoForward: Bool { !navForwardStack.isEmpty }

    var nowPlayingOpen: Bool = false
    var queuePopoverOpen: Bool = false
    var eqPopoverOpen: Bool = false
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
    var eqPreset: String = "flat"
    var eqBands: [Double] = Array(repeating: 0.0, count: 10)
    var activeQualityLabel: String? = nil
    var activeSourceLabel: String? = nil

    static let eqFrequencies: [String] = [
        "32Hz", "64Hz", "125Hz", "250Hz", "500Hz", "1kHz", "2kHz", "4kHz", "8kHz", "16kHz"
    ]

    static let eqPresets: [(id: String, label: String, bands: [Double])] = [
        ("flat", "原声 (Flat)", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ("pop", "流行 (Pop)", [-1, 2, 4, 4, 2, 0, -1, -1, 1, 2]),
        ("rock", "摇滚 (Rock)", [4, 3, 2, 0, -1, -1, 1, 3, 4, 4]),
        ("jazz", "爵士 (Jazz)", [3, 2, 1, 2, -1, -1, 0, 1, 2, 3]),
        ("classical", "古典 (Classical)", [4, 3, 2, 1, 0, 0, 0, 2, 3, 4]),
        ("bass", "重低音 (Bass Boost)", [6, 5, 4, 2, 1, 0, 0, 0, 0, 0]),
        ("vocal", "人声增强 (Vocal)", [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1]),
        ("electronic", "电子 (Electronic)", [4, 3, 1, 0, -1, 1, 2, 3, 4, 5]),
    ]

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
    var isScanningLocal: Bool = false
    var isSyncingLibraryCache: Bool = false
    var lxSources: [LxSourceMeta] = []
    var lxInitResults: [String: LxInitResult] = [:]
    var isImportingLxSource: Bool = false
    var probingSourceId: String? = nil

    // Search
    var searchQuery: String = ""
    var searchSource: String = "all"
    var searchResults: [Track] = []
    var isSearching: Bool = false
    var searchPage: UInt32 = 1
    var searchTotal: UInt32 = 0
    var isLoadingMoreSearch: Bool = false
    var hasMoreSearchResults: Bool { UInt32(searchResults.count) < searchTotal }

    // Updater
    var updateInfo: UpdateInfo? = nil
    var isCheckingUpdate: Bool = false
    var isDownloadingUpdate: Bool = false
    var updateDownloadProgress: Double = 0
    var updateStatusText: String = ""
    var updateErrorMessage: String? = nil

    // Stats & Shuffle tracking
    private var playGeneration: UInt64 = 0
    private var searchGeneration: UInt64 = 0
    private var shuffleHistory: [String] = []
    private var listenAccumMs: UInt64 = 0
    private var lastTickMs: UInt64 = 0
    private var listenCounted: Bool = false

    init() {
        let initialSettings = storage.getSettings()
        searchSource = initialSettings.defaultSource
        let customCacheRoot = initialSettings.cacheDir.trimmingCharacters(in: .whitespacesAndNewlines)
        let cacheRoot = customCacheRoot.isEmpty ? nil : Self.usableCacheRoot(URL(fileURLWithPath: customCacheRoot, isDirectory: true))
        self.cache = CacheService(baseDir: storage.baseDir, cacheRoot: cacheRoot)
        try? audioProxy.start()
        loadInitialData()
        wirePlayerCallbacks()
    }

    /// A custom cache root is only honoured when the folder exists or can be created
    /// (unplugged drives / stale paths from an imported backup fall back to default).
    private static func usableCacheRoot(_ url: URL) -> URL? {
        let fm = FileManager.default
        var isDir: ObjCBool = false
        if fm.fileExists(atPath: url.path, isDirectory: &isDir), isDir.boolValue {
            return url
        }
        return (try? fm.createDirectory(at: url, withIntermediateDirectories: true)) != nil ? url : nil
    }

    private func loadInitialData() {
        let lib = storage.getLibrary()
        favorites = lib.favorites
        playlists = lib.playlists
        history = lib.history
        settings = lib.settings
        volume = lib.settings.volume
        playMode = PlayMode(rawValue: lib.settings.playMode) ?? .loopList
        eqPreset = lib.settings.eqPreset.isEmpty ? "flat" : lib.settings.eqPreset
        eqBands = lib.settings.eqBands.count == 10
            ? lib.settings.eqBands.map { max(-12.0, min(12.0, $0)) }
            : (Self.eqPresets.first(where: { $0.id == eqPreset })?.bands ?? Array(repeating: 0.0, count: 10))
        playStats = storage.getPlayStats()
        downloads = storage.getDownloads()
        lxSources = storage.listLxSources()
        cache.adoptExistingLibraryFiles(tracks: favorites + playlists.flatMap(\.tracks))
        player.setVolume(volume)
        player.setMuted(isMuted)

        Task {
            await syncActiveLxSources()
            await scanLocalFolders()
        }

        Task {
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            await checkForUpdates(silent: true)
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
        switch AriaAppInfo.normalizeAccentKey(settings.accentColor) {
        case "blue": return Color(red: 0.04, green: 0.52, blue: 1.0)
        case "pink": return Color(red: 1.0, green: 0.18, blue: 0.33)
        case "orange": return Color(red: 1.0, green: 0.62, blue: 0.04)
        case "green": return Color(red: 0.19, green: 0.82, blue: 0.35)
        case "teal": return Color(red: 0.20, green: 0.68, blue: 0.90)
        case "purple": return Color(red: 0.69, green: 0.32, blue: 0.87)
        default: return Color(red: 0.37, green: 0.36, blue: 0.90) // Indigo
        }
    }

    // MARK: - Navigation History

    func navigateTo(_ page: AppSidebarPage, playlistId: String? = nil) {
        let targetPlaylistId = playlistId ?? selectedPlaylistId
        if selectedPage == page && (playlistId == nil || selectedPlaylistId == playlistId) {
            return
        }
        navBackStack.append((selectedPage, selectedPlaylistId))
        if navBackStack.count > 50 {
            navBackStack.removeFirst()
        }
        navForwardStack.removeAll()
        selectedPage = page
        if let playlistId {
            selectedPlaylistId = playlistId
        } else if page == .playlists {
            selectedPlaylistId = targetPlaylistId
        }
    }

    func goBack() {
        guard let prev = navBackStack.popLast() else { return }
        navForwardStack.append((selectedPage, selectedPlaylistId))
        selectedPage = prev.0
        if prev.0 == .playlists || prev.1 != nil {
            selectedPlaylistId = prev.1
        }
    }

    func goForward() {
        guard let next = navForwardStack.popLast() else { return }
        navBackStack.append((selectedPage, selectedPlaylistId))
        selectedPage = next.0
        if next.0 == .playlists || next.1 != nil {
            selectedPlaylistId = next.1
        }
    }

    // MARK: - Updater

    func checkForUpdates(silent: Bool = false) async {
        guard !isCheckingUpdate else { return }
        isCheckingUpdate = true
        if !silent {
            updateErrorMessage = nil
        }
        defer { isCheckingUpdate = false }

        do {
            let info = try await updateService.checkForUpdates()
            self.updateInfo = info
            self.updateErrorMessage = nil
            if info.hasUpdate {
                showToast("发现新版本 v\(info.latestVersion)，可在设置中更新")
            } else if !silent {
                showToast("当前已是最新版本 v\(info.currentVersion)")
            }
        } catch {
            if !silent {
                self.updateErrorMessage = error.localizedDescription
                showToast("检查更新失败：\(error.localizedDescription)")
            }
        }
    }

    func downloadAndOpenUpdate() {
        guard !isDownloadingUpdate else { return }
        guard let info = updateInfo else {
            showToast("请先检查更新")
            return
        }
        guard let downloadUrl = info.downloadUrl, !downloadUrl.isEmpty else {
            if UpdateService.openReleasePage(info.htmlUrl) {
                showToast("已在浏览器打开最新版本发布页")
            } else {
                showToast("暂无可用安装包下载链接")
            }
            return
        }

        isDownloadingUpdate = true
        updateDownloadProgress = 0
        updateStatusText = "正在下载安装包…"
        updateErrorMessage = nil
        let assetName = info.assetName

        Task { [weak self] in
            guard let self else { return }
            do {
                let fileUrl = try await self.updateService.downloadUpdate(
                    from: downloadUrl,
                    assetName: assetName
                ) { [weak self] progress in
                    Task { @MainActor in
                        self?.updateDownloadProgress = progress
                    }
                }
                if UpdateService.canSelfInstallRunningBundle {
                    self.updateStatusText = "正在静默解压并安装更新，即将自动重启…"
                    self.showToast("下载完成，正在自动替换并重启 Aria…")
                    try await UpdateService.installDownloadedUpdateAndRelaunch(from: fileUrl) { [weak self] in
                        self?.prepareForTermination()
                    }
                    self.isDownloadingUpdate = false
                    self.updateStatusText = ""
                } else {
                    self.isDownloadingUpdate = false
                    self.updateStatusText = ""
                    self.showToast("更新包下载完成，正在打开安装镜像并退出 Aria…")
                    UpdateService.openDownloadedUpdateAndQuit(at: fileUrl) { [weak self] in
                        self?.prepareForTermination()
                    }
                }
            } catch {
                self.isDownloadingUpdate = false
                self.updateStatusText = ""
                self.updateErrorMessage = error.localizedDescription
                self.showToast("自动更新失败：\(error.localizedDescription)")
            }
        }
    }

    func prepareForTermination() {
        player.stop()
        audioProxy.stop()
        _ = try? storage.saveSettings(settings)
    }

    // MARK: - Playback Controls & Queue

    func playTracks(_ tracks: [Track], startAt idx: Int = 0) {
        guard !tracks.isEmpty else { return }
        let safeIdx = min(max(0, idx), tracks.count - 1)
        queue = tracks
        queueIndex = safeIdx
        playTrackInternal(tracks[safeIdx])
    }

    func playSingle(_ track: Track) {
        insertOrSelectInQueue(track)
        playTrackInternal(track)
    }

    func playWithSourceOverride(_ track: Track, override: PlaySourceOverride) {
        insertOrSelectInQueue(track)
        playTrackInternal(track, sourceOverride: override)
    }

    func enqueueNext(_ track: Track) {
        queue.removeAll { $0.key == track.key }
        if let cur = currentTrack {
            queueIndex = queue.firstIndex(where: { $0.key == cur.key })
        }
        if let cur = queueIndex, cur + 1 <= queue.count {
            queue.insert(track, at: cur + 1)
        } else {
            queue.append(track)
        }
        showToast("已添加到下一首播放：\(track.name)")
    }

    func addToQueue(_ track: Track) {
        queue.removeAll { $0.key == track.key }
        queue.append(track)
        if let cur = currentTrack {
            queueIndex = queue.firstIndex(where: { $0.key == cur.key })
        }
        showToast("已添加到播放队列：\(track.name)")
    }

    func removeFromQueue(at index: Int) {
        guard queue.indices.contains(index) else { return }
        let removedWasCurrent = (queueIndex == index)
        queue.remove(at: index)
        if queue.isEmpty {
            queueIndex = nil
            return
        }
        if removedWasCurrent {
            queueIndex = nil
        } else if let curIdx = queueIndex, index < curIdx {
            queueIndex = curIdx - 1
        }
    }

    func moveQueueItem(from source: Int, to destination: Int) {
        guard queue.indices.contains(source),
              queue.indices.contains(destination),
              source != destination else { return }
        let activeKey = queueIndex.flatMap { queue.indices.contains($0) ? queue[$0].key : nil }
        let item = queue.remove(at: source)
        queue.insert(item, at: destination)
        if let activeKey {
            queueIndex = queue.firstIndex(where: { $0.key == activeKey })
        }
    }

    func clearQueue() {
        queue.removeAll()
        queueIndex = nil
    }

    func togglePlay() {
        if currentTrack == nil, !queue.isEmpty {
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
        if isMuted && v > 0 {
            isMuted = false
            player.setMuted(false)
        }
        player.setVolume(v)
        settings.volume = v
        _ = try? storage.saveSettings(settings)
    }

    func adjustVolume(delta: Double) {
        let base = isMuted ? 0 : volume
        setVolume(base + delta)
    }

    func toggleMute() {
        isMuted.toggle()
        player.setMuted(isMuted)
    }

    func applyEqPreset(_ preset: String) {
        let matched = Self.eqPresets.first(where: { $0.id == preset }) ?? Self.eqPresets[0]
        eqPreset = matched.id
        eqBands = matched.bands
        settings.eqPreset = matched.id
        settings.eqBands = matched.bands
        _ = try? storage.saveSettings(settings)
    }

    func setEqBand(index: Int, db: Double) {
        guard index >= 0 && index < 10 else { return }
        if eqBands.count != 10 { eqBands = Array(repeating: 0.0, count: 10) }
        let clamped = max(-12.0, min(12.0, db.rounded()))
        eqBands[index] = clamped
        eqPreset = "custom"
        settings.eqPreset = "custom"
        settings.eqBands = eqBands
        _ = try? storage.saveSettings(settings)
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
            return
        }
        if playMode == .sequential {
            let curIdx = queueIndex ?? -1
            if curIdx + 1 >= queue.count {
                player.stop()
                isPlaying = false
                currentMs = 0
                return
            }
        }
        playNext()
    }

    private func insertOrSelectInQueue(_ track: Track) {
        if let idx = queue.firstIndex(where: { $0.key == track.key }) {
            queueIndex = idx
        } else {
            queue.insert(track, at: 0)
            queueIndex = 0
        }
    }

    private func preparePlaybackState(for track: Track) -> UInt64 {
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

        return gen
    }

    private func playTrackInternal(_ track: Track, sourceOverride: PlaySourceOverride = .auto) {
        let gen = preparePlaybackState(for: track)

        Task {
            do {
                let resolved = try await resolvePlayableUrl(for: track, sourceOverride: sourceOverride)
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
                if self.settings.prefetchNext {
                    self.prefetchNextTrack()
                }
            } catch {
                guard self.playGeneration == gen else { return }
                self.isLoadingStream = false
                self.showToast("无法播放《\(track.name)》：\(error.localizedDescription)")
            }
        }
    }

    func prefetchNextTrack() {
        guard settings.prefetchNext, !queue.isEmpty, playMode != .loopOne else { return }
        let nextTrack: Track?
        switch playMode {
        case .loopList:
            let idx = ((queueIndex ?? -1) + 1) % queue.count
            nextTrack = queue[idx]
        case .sequential:
            guard let cur = queueIndex, cur + 1 < queue.count else { return }
            nextTrack = queue[cur + 1]
        case .shuffle, .loopOne:
            nextTrack = nil
        }
        guard let target = nextTrack,
              target.key != currentTrack?.key,
              target.source.lowercased() != "local" else { return }

        let alreadyCached = cache.isAudioCached(track: target, quality: settings.quality)
            || (settings.libraryDownloadCacheEnabled && cache.isLibraryCached(track: target))
        let needLyric = settings.cacheEnabled && cache.lookupLyric(track: target) == nil
        guard !alreadyCached || needLyric else { return }

        Task {
            if !alreadyCached {
                _ = try? await resolvePlayableUrl(for: target)
            }
            if needLyric {
                let lyricData = await musicEngine.getLyric(track: target)
                if settings.cacheEnabled && !lyricData.lyric.isEmpty {
                    cache.saveLyric(track: target, lyric: lyricData)
                }
            }
        }
    }

    private func resolvePlayableUrl(for track: Track, sourceOverride: PlaySourceOverride = .auto) async throws -> StreamInfo {
        if track.source == "local" {
            let localPath = track.extra.objectValue?["filePath"]?.stringValue ?? track.id
            return StreamInfo(url: localPath, proxyUrl: localPath, quality: "LOCAL", source: "local", headers: [:], cached: true, cacheKind: nil)
        }

        switch sourceOverride {
        case .builtinOnly:
            let info = try await musicEngine.getUrl(track: track, quality: settings.quality)
            cacheAudioIfNeeded(track: track, quality: info.quality, source: info.source, url: info.url, headers: info.headers)
            return info

        case .lxSource(let sourceId):
            if lxInitResults[sourceId]?.ok != true, let script = try? storage.getLxScript(id: sourceId) {
                let initRes = await lxRuntime.loadSource(id: sourceId, scriptText: script)
                lxInitResults[sourceId] = initRes
            }
            if let lxRes = try? await lxRuntime.requestMusicUrl(source: track.source, track: track, quality: settings.quality, sourceId: sourceId) {
                cacheAudioIfNeeded(track: track, quality: lxRes.quality, source: track.source, url: lxRes.url, headers: [:])
                return StreamInfo(url: lxRes.url, proxyUrl: lxRes.url, quality: lxRes.quality, source: track.source, headers: [:], cached: false, cacheKind: nil)
            }
            let candidates = await musicEngine.findFallbackCandidates(for: track)
            for cand in candidates {
                if let lxRes = try? await lxRuntime.requestMusicUrl(source: cand.source, track: cand, quality: settings.quality, sourceId: sourceId) {
                    cacheAudioIfNeeded(track: track, quality: lxRes.quality, source: cand.source, url: lxRes.url, headers: [:])
                    return StreamInfo(url: lxRes.url, proxyUrl: lxRes.url, quality: lxRes.quality, source: cand.source, headers: [:], cached: false, cacheKind: nil)
                }
            }
            throw MusicSourceError.unavailable("指定音源无法解析《\(track.name)》")

        case .auto:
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
        navigateTo(.search)
        searchGeneration += 1
        let gen = searchGeneration
        searchPage = 1
        searchTotal = 0
        isLoadingMoreSearch = false
        isSearching = true
        Task {
            do {
                let res = try await musicEngine.search(source: searchSource, keyword: q, page: 1, limit: settings.pageSize)
                guard self.searchGeneration == gen else { return }
                self.searchResults = res.tracks
                self.searchPage = 1
                self.searchTotal = res.total
            } catch {
                guard self.searchGeneration == gen else { return }
                self.showToast("搜索失败：\(error.localizedDescription)")
            }
            if self.searchGeneration == gen {
                self.isSearching = false
            }
        }
    }

    func loadMoreSearchResults() {
        guard !isSearching, !isLoadingMoreSearch, hasMoreSearchResults else { return }
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty else { return }

        let gen = searchGeneration
        let nextPage = searchPage + 1
        isLoadingMoreSearch = true

        Task {
            do {
                let res = try await musicEngine.search(source: searchSource, keyword: q, page: nextPage, limit: settings.pageSize)
                guard self.searchGeneration == gen else { return }
                var seen = Set(self.searchResults.map(\.key))
                let uniqueNew = res.tracks.filter { seen.insert($0.key).inserted }
                self.searchResults.append(contentsOf: uniqueNew)
                self.searchPage = nextPage
                if res.tracks.isEmpty {
                    self.searchTotal = UInt32(self.searchResults.count)
                } else {
                    self.searchTotal = max(self.searchTotal, res.total)
                }
            } catch {
                guard self.searchGeneration == gen else { return }
                self.showToast("加载更多失败：\(error.localizedDescription)")
            }
            if self.searchGeneration == gen {
                self.isLoadingMoreSearch = false
            }
        }
    }

    // MARK: - Library, Favorites, Playlists, Stats & Cache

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

    func renamePlaylist(id: String, newName: String) {
        do {
            try storage.renamePlaylist(id: id, newName: newName)
            playlists = storage.getLibrary().playlists
            showToast("已重命名歌单")
        } catch {
            showToast("重命名失败：\(error.localizedDescription)")
        }
    }

    func updatePlaylist(
        id: String,
        name: String? = nil,
        description: String? = nil,
        coverUrl: String?? = nil,
        pinned: Bool? = nil
    ) {
        do {
            try storage.updatePlaylist(id: id, name: name, description: description, coverUrl: coverUrl, pinned: pinned)
            playlists = storage.getLibrary().playlists
        } catch {
            showToast("更新歌单失败：\(error.localizedDescription)")
        }
    }

    func duplicatePlaylist(id: String) {
        do {
            let copy = try storage.duplicatePlaylist(id: id)
            playlists = storage.getLibrary().playlists
            selectedPlaylistId = copy.id
            showToast("已复制歌单「\(copy.name)」")
        } catch {
            showToast("复制歌单失败：\(error.localizedDescription)")
        }
    }

    func clearPlaylist(id: String) {
        do {
            try storage.clearPlaylist(id: id)
            playlists = storage.getLibrary().playlists
            showToast("已清空歌单")
        } catch {
            showToast("清空歌单失败：\(error.localizedDescription)")
        }
    }

    func sortPlaylist(id: String, by option: PlaylistSortOption) {
        do {
            try storage.sortPlaylist(id: id, by: option)
            playlists = storage.getLibrary().playlists
            showToast("已按「\(option.label)」排序")
        } catch {
            showToast("排序失败：\(error.localizedDescription)")
        }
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

    func moveTrackInPlaylist(playlistId: String, fromIndex: Int, toIndex: Int) {
        do {
            try storage.moveTrackInPlaylist(playlistId: playlistId, fromIndex: fromIndex, toIndex: toIndex)
            playlists = storage.getLibrary().playlists
        } catch {
            showToast("移动歌曲失败：\(error.localizedDescription)")
        }
    }

    func reorderPlaylists(_ orderedIds: [String]) {
        do {
            try storage.reorderPlaylists(orderedIds)
            playlists = storage.getLibrary().playlists
        } catch {
            showToast("调整歌单顺序失败：\(error.localizedDescription)")
        }
    }

    func clearHistory() {
        do {
            try storage.clearHistory()
            history = storage.getLibrary().history
            showToast("已清空播放历史")
        } catch {
            showToast("清空历史失败：\(error.localizedDescription)")
        }
    }

    func clearStats() {
        do {
            try storage.clearStats()
            playStats = storage.getPlayStats()
            showToast("已清空听歌统计")
        } catch {
            showToast("清空统计失败：\(error.localizedDescription)")
        }
    }

    func exportPlaylistJSON(id: String) -> String? {
        guard let pl = playlists.first(where: { $0.id == id }) else { return nil }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        guard let data = try? encoder.encode(pl) else { return nil }
        return String(data: data, encoding: .utf8)
    }

    func exportPlaylistM3U8(id: String) -> String? {
        guard let pl = playlists.first(where: { $0.id == id }) else { return nil }
        var lines = ["#EXTM3U", "#PLAYLIST:\(pl.name)"]
        for track in pl.tracks {
            let secs = Int(track.durationMs / 1000)
            lines.append("#EXTINF:\(secs),\(track.artist) - \(track.name)")
            if track.source.lowercased() == "local" {
                let path = track.extra.objectValue?["filePath"]?.stringValue ?? track.id
                lines.append(path)
            } else {
                lines.append("aria://\(track.source)/\(track.id)")
            }
        }
        return lines.joined(separator: "\n")
    }

    func importPlaylistJSON(_ raw: String) {
        guard let data = raw.data(using: .utf8) else {
            showToast("无效的 JSON 文本")
            return
        }
        let decoder = JSONDecoder()
        if let tracks = try? decoder.decode([Track].self, from: data) {
            guard !tracks.isEmpty else {
                showToast("歌单 JSON 中没有歌曲")
                return
            }
            do {
                let pl = try storage.createPlaylist(name: "导入歌单", tracks: tracks)
                playlists = storage.getLibrary().playlists
                selectedPlaylistId = pl.id
                showToast("已导入歌单「\(pl.name)」(\(pl.tracks.count) 首)")
            } catch {
                showToast("导入歌单失败：\(error.localizedDescription)")
            }
            return
        }
        if let imported = try? decoder.decode(UserPlaylist.self, from: data),
           !imported.tracks.isEmpty || !imported.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            let title = imported.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "导入歌单" : imported.name
            do {
                let pl = try storage.createPlaylist(name: title, description: imported.description, tracks: imported.tracks)
                if let cover = imported.coverUrl, !cover.isEmpty {
                    try? storage.updatePlaylist(id: pl.id, name: nil, description: nil, coverUrl: .some(cover), pinned: nil)
                }
                playlists = storage.getLibrary().playlists
                selectedPlaylistId = pl.id
                showToast("已导入歌单「\(pl.name)」(\(pl.tracks.count) 首)")
            } catch {
                showToast("导入歌单失败：\(error.localizedDescription)")
            }
            return
        }
        showToast("无法解析歌单 JSON 格式")
    }

    func clearCache(scope: String) {
        var protectedKeys = Set<String>()
        if settings.protectFavoriteCache {
            for t in favorites { protectedKeys.insert(t.key) }
            for pl in playlists {
                for t in pl.tracks { protectedKeys.insert(t.key) }
            }
        }
        cache.clear(scope: scope, protectedTrackKeys: protectedKeys)
        let label: String
        switch scope.lowercased() {
        case "audio": label = "已清理音频缓存"
        case "lyrics": label = "已清理歌词缓存"
        case "library_downloads": label = "已清理曲库离线缓存"
        default: label = "已清理缓存"
        }
        showToast(label)
    }

    func syncLibraryCache() {
        guard settings.libraryDownloadCacheEnabled else {
            showToast("请先开启曲库离线自动缓存")
            return
        }
        guard !isSyncingLibraryCache else { return }

        var seen = Set<String>()
        var targets: [Track] = []
        for track in favorites + playlists.flatMap(\.tracks) {
            if track.source.lowercased() != "local", seen.insert(track.key).inserted {
                targets.append(track)
            }
        }

        guard !targets.isEmpty else {
            showToast("曲库暂无可离线同步的在线歌曲")
            return
        }

        isSyncingLibraryCache = true
        showToast("正在同步曲库离线缓存 (\(targets.count) 首)…")

        Task {
            defer { self.isSyncingLibraryCache = false }
            var newlyCached = cache.adoptExistingLibraryFiles(tracks: targets)
            for track in targets {
                if cache.isLibraryCached(track: track) {
                    continue
                }
                if cache.promoteToLibraryCache(track: track, quality: settings.quality) {
                    newlyCached += 1
                    continue
                }
                if (try? await resolvePlayableUrl(for: track)) != nil {
                    newlyCached += 1
                }
            }
            self.showToast("曲库缓存同步完成（新增 \(newlyCached) 首）")
        }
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

    func searchFallbackCandidates(keyword: String) {
        let q = keyword.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !q.isEmpty else { return }
        loadingFallback = true
        Task {
            do {
                let res = try await musicEngine.search(source: "all", keyword: q, page: 1, limit: 20)
                self.fallbackCandidates = res.tracks
            } catch {
                self.showToast("检索候选音源失败：\(error.localizedDescription)")
            }
            self.loadingFallback = false
        }
    }

    func auditionTrack(_ track: Track) {
        playSingle(track)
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

    func playDownloadedRecord(_ rec: DownloadRecord) {
        if FileManager.default.fileExists(atPath: rec.filePath) {
            insertOrSelectInQueue(rec.track)
            let gen = preparePlaybackState(for: rec.track)
            let playUrl = audioProxy.register(url: rec.filePath, headers: [:])
            guard playGeneration == gen else { return }
            activeQualityLabel = rec.quality.uppercased()
            activeSourceLabel = "本地下载"
            isLoadingStream = false
            player.loadAndPlay(
                urlString: playUrl,
                title: rec.track.name,
                artist: rec.track.artist,
                album: rec.track.album,
                coverUrl: rec.track.coverUrl,
                durationMs: rec.track.durationMs
            )
            if settings.prefetchNext {
                prefetchNextTrack()
            }
        } else {
            showToast("本地文件不存在，尝试在线播放")
            playSingle(rec.track)
        }
    }

    func removeDownloadRecord(_ rec: DownloadRecord, deleteFile: Bool) {
        do {
            try storage.removeDownloadRecord(id: rec.id, deleteFile: deleteFile)
            downloads = storage.getDownloads()
            showToast(deleteFile ? "已删除下载记录及本地文件" : "已移除下载记录")
        } catch {
            showToast("删除失败：\(error.localizedDescription)")
        }
    }

    func removeLocalFolder(_ path: String) {
        var updated = settings
        updated.localFolders.removeAll { $0 == path }
        saveSettings(updated)
        Task { await scanLocalFolders() }
    }

    func downloadTrack(_ track: Track) {
        guard track.source.lowercased() != "local" else {
            showToast("本地曲目无需下载")
            return
        }
        Task {
            do {
                let dlDir = URL(fileURLWithPath: settings.downloadDir, isDirectory: true)
                try FileManager.default.createDirectory(at: dlDir, withIntermediateDirectories: true)
                let safeName = "\(track.artist) - \(track.name)"
                    .replacingOccurrences(of: "/", with: "_")
                    .replacingOccurrences(of: ":", with: "_")
                    .replacingOccurrences(of: "\0", with: "_")

                if let (cachedUrl, entry) = cache.lookupAudio(
                    track: track,
                    quality: settings.quality,
                    libraryEnabled: settings.libraryDownloadCacheEnabled
                ) {
                    let ext = cachedUrl.pathExtension.isEmpty ? "mp3" : cachedUrl.pathExtension
                    let target = dlDir.appendingPathComponent("\(safeName).\(ext)")
                    let fm = FileManager.default
                    if fm.fileExists(atPath: target.path) {
                        try fm.removeItem(at: target)
                    }
                    try fm.copyItem(at: cachedUrl, to: target)
                    let size = (try? target.resourceValues(forKeys: [.fileSizeKey]).fileSize).map { UInt64(max(0, $0)) } ?? entry.sizeBytes
                    let rec = DownloadRecord(
                        id: UUID().uuidString,
                        track: track,
                        filePath: target.path,
                        sizeBytes: size,
                        quality: entry.actualQuality,
                        downloadedAt: UInt64(Date().timeIntervalSince1970)
                    )
                    try storage.addDownloadRecord(rec)
                    downloads = storage.getDownloads()
                    showToast("已从缓存保存到下载：\(track.name)")
                    return
                }

                let info = try await resolvePlayableUrl(for: track)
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
                    id: UUID().uuidString,
                    track: track,
                    filePath: target.path,
                    sizeBytes: UInt64(data.count),
                    quality: info.quality,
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
        guard !isScanningLocal else { return }
        isScanningLocal = true
        defer { isScanningLocal = false }

        var folders = settings.localFolders
        if folders.isEmpty { folders = [settings.downloadDir] }
        let targetFolders = folders

        let scanned = await Task.detached(priority: .utility) { () -> [Track] in
            let exts = Set(["mp3", "flac", "wav", "m4a", "ogg", "opus", "aac"])
            let fileUrls = Self.collectAudioFileURLs(in: targetFolders, extensions: exts)
            var tracks: [Track] = []
            tracks.reserveCapacity(fileUrls.count)
            for fileUrl in fileUrls {
                let track = await Self.extractLocalTrackMetadata(from: fileUrl)
                tracks.append(track)
            }
            return tracks
        }.value

        self.localTracks = scanned
    }

    private nonisolated static func collectAudioFileURLs(in folders: [String], extensions exts: Set<String>) -> [URL] {
        let fm = FileManager.default
        var seenPaths = Set<String>()
        var urls: [URL] = []

        for folder in folders {
            let root = URL(fileURLWithPath: folder, isDirectory: true)
            guard let enumerator = fm.enumerator(
                at: root,
                includingPropertiesForKeys: [.isRegularFileKey],
                options: [.skipsHiddenFiles]
            ) else { continue }
            for case let fileUrl as URL in enumerator {
                guard exts.contains(fileUrl.pathExtension.lowercased()) else { continue }
                let standardized = fileUrl.standardizedFileURL.path
                if seenPaths.insert(standardized).inserted {
                    urls.append(fileUrl)
                }
            }
        }
        return urls
    }

    private nonisolated static func extractLocalTrackMetadata(from fileUrl: URL) async -> Track {
        let base = fileUrl.deletingPathExtension().lastPathComponent
        let parts = base.components(separatedBy: " - ")
        let fallbackArtist = parts.count >= 2 ? parts[0].trimmingCharacters(in: .whitespacesAndNewlines) : "未知歌手"
        let fallbackTitle = parts.count >= 2 ? parts.dropFirst().joined(separator: " - ").trimmingCharacters(in: .whitespacesAndNewlines) : base

        let asset = AVURLAsset(url: fileUrl)
        var title = fallbackTitle
        var artist = fallbackArtist
        var album = "本地音乐"
        var durationMs: UInt64 = 0

        if let duration = try? await asset.load(.duration),
           duration.seconds.isFinite, duration.seconds > 0 {
            durationMs = UInt64(duration.seconds * 1000.0)
        }

        if let metadata = try? await asset.load(.commonMetadata) {
            if let item = AVMetadataItem.metadataItems(from: metadata, filteredByIdentifier: .commonIdentifierTitle).first,
               let val = (try? await item.load(.stringValue))?.trimmingCharacters(in: .whitespacesAndNewlines),
               !val.isEmpty {
                title = val
            }
            if let item = AVMetadataItem.metadataItems(from: metadata, filteredByIdentifier: .commonIdentifierArtist).first,
               let val = (try? await item.load(.stringValue))?.trimmingCharacters(in: .whitespacesAndNewlines),
               !val.isEmpty {
                artist = val
            }
            if let item = AVMetadataItem.metadataItems(from: metadata, filteredByIdentifier: .commonIdentifierAlbumName).first,
               let val = (try? await item.load(.stringValue))?.trimmingCharacters(in: .whitespacesAndNewlines),
               !val.isEmpty {
                album = val
            }
        }

        return Track(
            id: fileUrl.path,
            source: "local",
            name: title,
            artist: artist,
            album: album,
            durationMs: durationMs,
            coverUrl: nil,
            qualities: [fileUrl.pathExtension.uppercased()],
            extra: .object(["filePath": .string(fileUrl.path)])
        )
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
        guard !isImportingLxSource else { return }
        isImportingLxSource = true
        Task {
            defer { self.isImportingLxSource = false }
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

    func setPrimaryLxSource(_ id: String) {
        var active = settings.effectiveLxSourceIds
        active.removeAll { $0 == id }
        active.insert(id, at: 0)
        try? storage.setActiveLxSources(active)

        var ordered = lxSources.map(\.id)
        ordered.removeAll { $0 == id }
        ordered.insert(id, at: 0)
        try? storage.reorderLxSources(ordered)

        lxSources = storage.listLxSources()
        settings = storage.getSettings()
        Task { await syncActiveLxSources() }
        if let name = lxSources.first(where: { $0.id == id })?.name {
            showToast("已将「\(name)」设为首选音源")
        }
    }

    func reorderLxSources(_ orderedIds: [String]) {
        try? storage.reorderLxSources(orderedIds)
        lxSources = storage.listLxSources()
        settings = storage.getSettings()
        Task { await syncActiveLxSources() }
    }

    func disableAllLxSources() {
        try? storage.setActiveLxSources([])
        lxSources = storage.listLxSources()
        settings = storage.getSettings()
        Task {
            await lxRuntime.unloadAll()
            self.lxInitResults = [:]
        }
        showToast("已停用全部自定义音源")
    }

    func refreshLxSource(_ id: String) {
        guard let meta = lxSources.first(where: { $0.id == id }),
              let originUrl = meta.originUrl?.trimmingCharacters(in: .whitespacesAndNewlines),
              originUrl.hasPrefix("http://") || originUrl.hasPrefix("https://") else {
            showToast("该音源没有远程订阅链接，无法在线刷新")
            return
        }
        Task {
            do {
                let (data, _) = try await MusicHTTP.fetchData(url: originUrl, timeout: 20)
                guard let text = String(data: data, encoding: .utf8) else {
                    throw MusicSourceError.invalidResponse("脚本编码无效")
                }
                let updated = try storage.refreshLxSource(id: id, scriptText: text, originUrl: originUrl)
                lxSources = storage.listLxSources()
                await syncActiveLxSources()
                showToast("已刷新音源：\(updated.name) v\(updated.version)")
            } catch {
                showToast("刷新音源失败：\(error.localizedDescription)")
            }
        }
    }

    func testLxSource(_ id: String) {
        guard probingSourceId == nil else { return }
        probingSourceId = id
        Task {
            defer { self.probingSourceId = nil }
            do {
                if lxInitResults[id]?.ok != true {
                    let script = try storage.getLxScript(id: id)
                    let initRes = await lxRuntime.loadSource(id: id, scriptText: script)
                    lxInitResults[id] = initRes
                    if !initRes.ok {
                        throw MusicSourceError.unavailable(initRes.error ?? "音源初始化失败")
                    }
                }

                let platforms = await lxRuntime.supportedSources(for: id)
                let preferredOrder = ["kw", "wy", "tx", "kg"]
                let platform = preferredOrder.first(where: { platforms.contains($0) }) ?? platforms.first ?? "wy"

                let searchRes = try await musicEngine.search(source: platform, keyword: "周杰伦 晴天", page: 1, limit: 5)
                guard let testTrack = searchRes.tracks.first else {
                    throw MusicSourceError.unavailable("未找到测速曲目")
                }

                let start = Date()
                let resolved = try await lxRuntime.requestMusicUrl(
                    source: testTrack.source,
                    track: testTrack,
                    quality: settings.quality,
                    sourceId: id
                )
                let elapsedMs = max(1, Int(Date().timeIntervalSince(start) * 1000))
                showToast("测速成功 [\(AriaFormatting.sourceLabel(testTrack.source)) · \(resolved.quality.uppercased())]：\(elapsedMs)ms")
            } catch {
                showToast("音源测速失败：\(error.localizedDescription)")
            }
        }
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
        if newSettings.defaultSource != settings.defaultSource {
            searchSource = newSettings.defaultSource
        }
        if let saved = try? storage.saveSettings(newSettings) {
            settings = saved
        }
    }

    /// Switch the cache root (`nil` = default app data dir) and migrate existing files.
    @discardableResult
    func relocateCache(to root: URL?) -> (moved: Int, failed: Int) {
        let target = root ?? storage.baseDir
        let result = cache.relocate(toRoot: target)
        var next = settings
        next.cacheDir = (root == nil) ? "" : target.path
        saveSettings(next)
        return result
    }

    func reloadFromStorage() {
        let lib = storage.getLibrary()
        searchSource = lib.settings.defaultSource
        favorites = lib.favorites
        playlists = lib.playlists
        history = lib.history
        settings = lib.settings
        playStats = storage.getPlayStats()
        downloads = storage.getDownloads()
        lxSources = storage.listLxSources()
        cache.adoptExistingLibraryFiles(tracks: favorites + playlists.flatMap(\.tracks))
        playMode = PlayMode(rawValue: lib.settings.playMode) ?? .loopList
        volume = lib.settings.volume
        player.setVolume(volume)
        player.setMuted(isMuted)
        Task { await syncActiveLxSources() }
    }
}
