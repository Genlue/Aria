import Foundation

/// Manages audio disk cache, library offline cache, and lyric disk cache on macOS.
final class CacheService: @unchecked Sendable {
    let cacheDir: URL
    let audioDir: URL
    let lyricsDir: URL
    let libraryCacheDir: URL

    private let lock = NSLock()
    private var audioIndex: [String: CachedAudioEntry] = [:]
    private var libraryIndex: [String: CachedAudioEntry] = [:]
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    init(baseDir: URL) {
        let fm = FileManager.default
        self.cacheDir = baseDir.appendingPathComponent("cache", isDirectory: true)
        self.audioDir = cacheDir.appendingPathComponent("audio", isDirectory: true)
        self.lyricsDir = cacheDir.appendingPathComponent("lyrics", isDirectory: true)
        self.libraryCacheDir = baseDir.appendingPathComponent("library_cache", isDirectory: true)

        try? fm.createDirectory(at: audioDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: lyricsDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: libraryCacheDir, withIntermediateDirectories: true)

        if let data = try? Data(contentsOf: cacheDir.appendingPathComponent("audio_index.json")),
           let idx = try? decoder.decode([String: CachedAudioEntry].self, from: data) {
            self.audioIndex = idx
        }
        if let data = try? Data(contentsOf: libraryCacheDir.appendingPathComponent("index.json")),
           let idx = try? decoder.decode([String: CachedAudioEntry].self, from: data) {
            self.libraryIndex = idx
        }
    }

    private func cacheKey(track: Track, quality: String) -> String {
        KugouProvider.md5Hex("\(track.source):\(track.id):\(quality.lowercased())")
    }

    private func lyricKey(track: Track) -> String {
        KugouProvider.md5Hex("\(track.source):\(track.id)")
    }

    func lookupAudio(track: Track, quality: String, libraryEnabled: Bool) -> (URL, CachedAudioEntry)? {
        if libraryEnabled, let entry = lock.withLock({ libraryIndex[track.key] }) {
            let file = libraryCacheDir.appendingPathComponent(entry.fileName)
            if FileManager.default.fileExists(atPath: file.path) {
                return (file, entry)
            }
        }
        let k = cacheKey(track: track, quality: quality)
        if let entry = lock.withLock({ audioIndex[k] }) {
            let file = audioDir.appendingPathComponent(entry.fileName)
            if FileManager.default.fileExists(atPath: file.path) {
                return (file, entry)
            }
        }
        return nil
    }

    func lookupLyric(track: Track) -> LyricData? {
        let file = lyricsDir.appendingPathComponent("\(lyricKey(track: track)).json")
        guard let data = try? Data(contentsOf: file) else { return nil }
        return try? decoder.decode(LyricData.self, from: data)
    }

    func saveLyric(track: Track, lyric: LyricData) {
        guard !lyric.lyric.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        let file = lyricsDir.appendingPathComponent("\(lyricKey(track: track)).json")
        if let data = try? encoder.encode(lyric) {
            try? data.write(to: file, options: .atomic)
        }
    }

    func scheduleAudioCache(track: Track, requestedQuality: String, actualQuality: String, actualSource: String, urlString: String, headers: [String: String], isLibrary: Bool, maxMb: UInt64) {
        guard !urlString.hasPrefix("/"), let url = URL(string: urlString) else { return }
        Task.detached {
            var req = URLRequest(url: url)
            req.timeoutInterval = 120
            for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
            guard let (data, http) = try? await MusicHTTP.session.data(for: req),
                  let resp = http as? HTTPURLResponse,
                  (200..<300).contains(resp.statusCode),
                  data.count > 4096 else { return }

            let ext = urlString.contains(".flac") ? "flac" : (urlString.contains(".m4a") ? "m4a" : "mp3")
            let now = UInt64(Date().timeIntervalSince1970)
            if isLibrary {
                let safeName = "\(track.artist) - \(track.name)".replacingOccurrences(of: "/", with: "_")
                let fileName = "\(safeName) [\(KugouProvider.md5Hex(track.key).prefix(6))].\(ext)"
                let target = self.libraryCacheDir.appendingPathComponent(fileName)
                try? data.write(to: target, options: .atomic)
                let entry = CachedAudioEntry(
                    cacheKey: track.key, trackKey: track.key, track: track,
                    requestedQuality: requestedQuality, actualQuality: actualQuality,
                    actualSource: actualSource, fileName: fileName,
                    sizeBytes: UInt64(data.count), createdAt: now, lastAccessedAt: now, playCount: 1
                )
                self.lock.withLock {
                    self.libraryIndex[track.key] = entry
                    if let d = try? self.encoder.encode(self.libraryIndex) {
                        try? d.write(to: self.libraryCacheDir.appendingPathComponent("index.json"), options: .atomic)
                    }
                }
            } else {
                let k = self.cacheKey(track: track, quality: requestedQuality)
                let fileName = "\(k).\(ext)"
                let target = self.audioDir.appendingPathComponent(fileName)
                try? data.write(to: target, options: .atomic)
                let entry = CachedAudioEntry(
                    cacheKey: k, trackKey: track.key, track: track,
                    requestedQuality: requestedQuality, actualQuality: actualQuality,
                    actualSource: actualSource, fileName: fileName,
                    sizeBytes: UInt64(data.count), createdAt: now, lastAccessedAt: now, playCount: 1
                )
                self.lock.withLock {
                    self.audioIndex[k] = entry
                    if let d = try? self.encoder.encode(self.audioIndex) {
                        try? d.write(to: self.cacheDir.appendingPathComponent("audio_index.json"), options: .atomic)
                    }
                }
                if maxMb > 0 { self.evictIfNeeded(maxBytes: maxMb * 1024 * 1024) }
            }
        }
    }

    func stats(settings: AppSettings) -> CacheStats {
        let fm = FileManager.default
        let audioBytes = lock.withLock { audioIndex.values.reduce(0) { $0 + $1.sizeBytes } }
        let audioCount = lock.withLock { audioIndex.count }
        let libBytes = lock.withLock { libraryIndex.values.reduce(0) { $0 + $1.sizeBytes } }
        let libCount = lock.withLock { libraryIndex.count }
        let lyricFiles = (try? fm.contentsOfDirectory(at: lyricsDir, includingPropertiesForKeys: [.fileSizeKey])) ?? []
        let lyricBytes = lyricFiles.reduce(UInt64(0)) { acc, url in
            acc + UInt64((try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        }
        return CacheStats(
            audioCount: audioCount,
            audioBytes: audioBytes,
            lyricCount: lyricFiles.count,
            lyricBytes: lyricBytes,
            totalBytes: audioBytes + lyricBytes,
            maxBytes: settings.cacheMaxMb * 1024 * 1024,
            cacheDir: cacheDir.path,
            cacheEnabled: settings.cacheEnabled,
            libraryDownloadCount: libCount,
            libraryDownloadBytes: libBytes,
            libraryDownloadDir: libraryCacheDir.path,
            libraryDownloadEnabled: settings.libraryDownloadCacheEnabled
        )
    }

    func clear(scope: String) {
        let fm = FileManager.default
        if scope == "all" || scope == "audio" {
            lock.withLock { audioIndex.removeAll() }
            try? fm.removeItem(at: audioDir)
            try? fm.createDirectory(at: audioDir, withIntermediateDirectories: true)
            try? fm.removeItem(at: cacheDir.appendingPathComponent("audio_index.json"))
        }
        if scope == "all" || scope == "lyrics" {
            try? fm.removeItem(at: lyricsDir)
            try? fm.createDirectory(at: lyricsDir, withIntermediateDirectories: true)
        }
        if scope == "library_downloads" {
            lock.withLock { libraryIndex.removeAll() }
            try? fm.removeItem(at: libraryCacheDir)
            try? fm.createDirectory(at: libraryCacheDir, withIntermediateDirectories: true)
        }
    }

    private func evictIfNeeded(maxBytes: UInt64) {
        lock.withLock {
            var total = audioIndex.values.reduce(0) { $0 + $1.sizeBytes }
            guard total > maxBytes else { return }
            let sorted = audioIndex.values.sorted { $0.lastAccessedAt < $1.lastAccessedAt }
            for entry in sorted {
                guard total > maxBytes else { break }
                try? FileManager.default.removeItem(at: audioDir.appendingPathComponent(entry.fileName))
                audioIndex.removeValue(forKey: entry.cacheKey)
                total = total > entry.sizeBytes ? (total - entry.sizeBytes) : 0
            }
            if let d = try? encoder.encode(audioIndex) {
                try? d.write(to: cacheDir.appendingPathComponent("audio_index.json"), options: .atomic)
            }
        }
    }
}
