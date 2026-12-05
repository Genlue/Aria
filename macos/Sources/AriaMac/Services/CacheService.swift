import Foundation

/// Manages audio disk cache, library offline cache, and lyric disk cache on macOS.
final class CacheService: @unchecked Sendable {
    private(set) var cacheDir: URL
    private(set) var audioDir: URL
    private(set) var lyricsDir: URL
    private(set) var libraryCacheDir: URL

    private let lock = NSLock()
    private var audioIndex: [String: CachedAudioEntry] = [:]
    private var libraryIndex: [String: CachedAudioEntry] = [:]
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    /// `cacheRoot` overrides the default app-data layout: the root hosts `cache/`
    /// (audio, lyrics, indexes) and `library_cache/` (offline library songs).
    init(baseDir: URL, cacheRoot: URL? = nil) {
        let fm = FileManager.default
        let root = cacheRoot ?? baseDir
        self.cacheDir = root.appendingPathComponent("cache", isDirectory: true)
        self.audioDir = cacheDir.appendingPathComponent("audio", isDirectory: true)
        self.lyricsDir = cacheDir.appendingPathComponent("lyrics", isDirectory: true)
        self.libraryCacheDir = root.appendingPathComponent("library_cache", isDirectory: true)

        try? fm.createDirectory(at: audioDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: lyricsDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: libraryCacheDir, withIntermediateDirectories: true)

        loadIndexesLocked()
    }

    /// Point this service at another cache root without touching the files
    /// (used on launch when the user picked a custom location earlier).
    func reopen(root: URL) {
        let fm = FileManager.default
        cacheDir = root.appendingPathComponent("cache", isDirectory: true)
        audioDir = cacheDir.appendingPathComponent("audio", isDirectory: true)
        lyricsDir = cacheDir.appendingPathComponent("lyrics", isDirectory: true)
        libraryCacheDir = root.appendingPathComponent("library_cache", isDirectory: true)

        try? fm.createDirectory(at: audioDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: lyricsDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: libraryCacheDir, withIntermediateDirectories: true)

        lock.withLock { loadIndexesLocked() }
    }

    private func loadIndexesLocked() {
        let fm = FileManager.default
        if let data = try? Data(contentsOf: cacheDir.appendingPathComponent("audio_index.json")),
           let idx = try? decoder.decode([String: CachedAudioEntry].self, from: data) {
            let valid = idx.filter { fm.fileExists(atPath: audioDir.appendingPathComponent($0.value.fileName).path) }
            audioIndex = valid
            if valid.count != idx.count {
                persistAudioIndexLocked()
            }
        }
        if let data = try? Data(contentsOf: libraryCacheDir.appendingPathComponent("index.json")),
           let idx = try? decoder.decode([String: CachedAudioEntry].self, from: data) {
            let valid = idx.filter { fm.fileExists(atPath: libraryCacheDir.appendingPathComponent($0.value.fileName).path) }
            libraryIndex = valid
            if valid.count != idx.count {
                persistLibraryIndexLocked()
            }
        }
    }

    // MARK: - Relocation

    /// Move every cached file to `root` (the folder that hosts `cache/` and
    /// `library_cache/`) and repoint this service at the new layout.
    /// Returns the number of moved and failed (locked / permission) files.
    @discardableResult
    func relocate(toRoot root: URL) -> (moved: Int, failed: Int) {
        let fm = FileManager.default
        let newCacheDir = root.appendingPathComponent("cache", isDirectory: true)
        let newAudioDir = newCacheDir.appendingPathComponent("audio", isDirectory: true)
        let newLyricsDir = newCacheDir.appendingPathComponent("lyrics", isDirectory: true)
        let newLibraryDir = root.appendingPathComponent("library_cache", isDirectory: true)

        if newCacheDir.standardizedFileURL.path == cacheDir.standardizedFileURL.path,
           newLibraryDir.standardizedFileURL.path == libraryCacheDir.standardizedFileURL.path {
            return (0, 0)
        }

        try? fm.createDirectory(at: newAudioDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: newLyricsDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: newLibraryDir, withIntermediateDirectories: true)

        let oldCacheDir = cacheDir
        let oldAudioDir = audioDir
        let oldLyricsDir = lyricsDir
        let oldLibraryDir = libraryCacheDir

        var moved = 0
        var failed = 0
        for (src, dst) in [(oldAudioDir, newAudioDir), (oldLyricsDir, newLyricsDir), (oldLibraryDir, newLibraryDir)] {
            let result = Self.moveDirectoryContents(from: src, to: dst)
            moved += result.0
            failed += result.1
        }
        // The audio index lives next to (not inside) the audio folder.
        let oldAudioIndex = oldCacheDir.appendingPathComponent("audio_index.json")
        if fm.fileExists(atPath: oldAudioIndex.path) {
            let target = newCacheDir.appendingPathComponent("audio_index.json")
            if !fm.fileExists(atPath: target.path) {
                do {
                    try fm.moveItem(at: oldAudioIndex, to: target)
                    moved += 1
                } catch {
                    failed += 1
                }
            }
        }

        cacheDir = newCacheDir
        audioDir = newAudioDir
        lyricsDir = newLyricsDir
        libraryCacheDir = newLibraryDir

        lock.withLock {
            persistAudioIndexLocked()
            persistLibraryIndexLocked()
        }

        for dir in [oldAudioDir, oldLyricsDir, oldLibraryDir, oldCacheDir] {
            Self.removeIfEmpty(dir, fm: fm)
        }
        return (moved, failed)
    }

    private static func moveDirectoryContents(from src: URL, to dst: URL) -> (Int, Int) {
        let fm = FileManager.default
        guard let entries = try? fm.contentsOfDirectory(
            at: src,
            includingPropertiesForKeys: [.isRegularFileKey],
            options: [.skipsHiddenFiles]
        ) else {
            return (0, 0)
        }
        var moved = 0
        var failed = 0
        for url in entries {
            let name = url.lastPathComponent.lowercased()
            if name.hasSuffix(".part") || name.hasSuffix(".tmp") { continue }
            guard (try? url.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true else { continue }
            let target = dst.appendingPathComponent(url.lastPathComponent)
            if fm.fileExists(atPath: target.path) { continue }
            do {
                try fm.moveItem(at: url, to: target)
                moved += 1
            } catch {
                do {
                    try fm.copyItem(at: url, to: target)
                    try? fm.removeItem(at: url)
                    moved += 1
                } catch {
                    failed += 1
                }
            }
        }
        return (moved, failed)
    }

    private static func removeIfEmpty(_ url: URL, fm: FileManager) {
        guard let items = try? fm.contentsOfDirectory(atPath: url.path), items.isEmpty else { return }
        try? fm.removeItem(at: url)
    }

    private func cacheKey(track: Track, quality: String) -> String {
        KugouProvider.md5Hex("\(track.source):\(track.id):\(quality.lowercased())")
    }

    private func lyricKey(track: Track) -> String {
        KugouProvider.md5Hex("\(track.source):\(track.id)")
    }

    private static func qualityRank(_ quality: String) -> Int {
        switch quality.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "128k": return 1
        case "320k", "hq": return 2
        case "flac", "sq", "wav", "ape": return 3
        case "flac24bit", "hires", "hi-res": return 4
        default: return 2
        }
    }

    private static func sanitizeFileComponent(_ text: String) -> String {
        text
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: ":", with: "_")
            .replacingOccurrences(of: "\0", with: "_")
    }

    private func persistAudioIndexLocked() {
        if let data = try? encoder.encode(audioIndex) {
            try? data.write(to: cacheDir.appendingPathComponent("audio_index.json"), options: .atomic)
        }
    }

    private func persistLibraryIndexLocked() {
        if let data = try? encoder.encode(libraryIndex) {
            try? data.write(to: libraryCacheDir.appendingPathComponent("index.json"), options: .atomic)
        }
    }

    func lookupAudio(track: Track, quality: String, libraryEnabled: Bool) -> (URL, CachedAudioEntry)? {
        guard track.source.lowercased() != "local" else { return nil }
        let fm = FileManager.default
        let now = UInt64(Date().timeIntervalSince1970)

        if libraryEnabled {
            let libHit: (URL, CachedAudioEntry)? = lock.withLock {
                guard var entry = libraryIndex[track.key] else { return nil }
                let file = libraryCacheDir.appendingPathComponent(entry.fileName)
                guard fm.fileExists(atPath: file.path) else {
                    libraryIndex.removeValue(forKey: track.key)
                    persistLibraryIndexLocked()
                    return nil
                }
                entry.lastAccessedAt = now
                entry.playCount = entry.playCount &+ 1
                libraryIndex[track.key] = entry
                persistLibraryIndexLocked()
                return (file, entry)
            }
            if let libHit { return libHit }
        }

        let exactKey = cacheKey(track: track, quality: quality)
        let wantedRank = Self.qualityRank(quality)
        return lock.withLock {
            var chosenKey: String? = nil
            var staleKeys: [String] = []

            if let entry = audioIndex[exactKey] {
                let file = audioDir.appendingPathComponent(entry.fileName)
                if fm.fileExists(atPath: file.path) {
                    chosenKey = exactKey
                } else {
                    staleKeys.append(exactKey)
                }
            }

            if chosenKey == nil {
                var best: (key: String, rank: Int, ts: UInt64)? = nil
                for (k, entry) in audioIndex where entry.trackKey == track.key {
                    let file = audioDir.appendingPathComponent(entry.fileName)
                    guard fm.fileExists(atPath: file.path) else {
                        staleKeys.append(k)
                        continue
                    }
                    let rank = max(Self.qualityRank(entry.actualQuality), Self.qualityRank(entry.requestedQuality))
                    guard rank >= wantedRank else { continue }
                    if best == nil || rank > best!.rank || (rank == best!.rank && entry.lastAccessedAt > best!.ts) {
                        best = (k, rank, entry.lastAccessedAt)
                    }
                }
                chosenKey = best?.key
            }

            for k in staleKeys {
                audioIndex.removeValue(forKey: k)
            }

            guard let key = chosenKey, var entry = audioIndex[key] else {
                if !staleKeys.isEmpty { persistAudioIndexLocked() }
                return nil
            }

            entry.lastAccessedAt = now
            entry.playCount = entry.playCount &+ 1
            audioIndex[key] = entry
            persistAudioIndexLocked()
            return (audioDir.appendingPathComponent(entry.fileName), entry)
        }
    }

    func isLibraryCached(track: Track) -> Bool {
        guard track.source.lowercased() != "local" else { return false }
        let fm = FileManager.default
        return lock.withLock {
            guard let entry = libraryIndex[track.key] else { return false }
            return fm.fileExists(atPath: libraryCacheDir.appendingPathComponent(entry.fileName).path)
        }
    }

    func isAudioCached(track: Track, quality: String) -> Bool {
        guard track.source.lowercased() != "local" else { return false }
        let exactKey = cacheKey(track: track, quality: quality)
        let wantedRank = Self.qualityRank(quality)
        let fm = FileManager.default
        return lock.withLock {
            if let entry = audioIndex[exactKey],
               fm.fileExists(atPath: audioDir.appendingPathComponent(entry.fileName).path) {
                return true
            }
            return audioIndex.values.contains { entry in
                entry.trackKey == track.key
                    && max(Self.qualityRank(entry.actualQuality), Self.qualityRank(entry.requestedQuality)) >= wantedRank
                    && fm.fileExists(atPath: audioDir.appendingPathComponent(entry.fileName).path)
            }
        }
    }

    func listAudioEntries() -> [CachedAudioEntry] {
        lock.withLock {
            audioIndex.values.sorted {
                if $0.lastAccessedAt != $1.lastAccessedAt {
                    return $0.lastAccessedAt > $1.lastAccessedAt
                }
                return $0.createdAt > $1.createdAt
            }
        }
    }

    func deleteAudioEntry(cacheKey: String) {
        let removedFileName: String? = lock.withLock {
            guard let removed = audioIndex.removeValue(forKey: cacheKey) else { return nil }
            persistAudioIndexLocked()
            return removed.fileName
        }
        if let fileName = removedFileName {
            try? FileManager.default.removeItem(at: audioDir.appendingPathComponent(fileName))
        }
    }

    func deleteLibraryEntry(trackKey: String) {
        let removedFileName: String? = lock.withLock {
            guard let removed = libraryIndex.removeValue(forKey: trackKey) else { return nil }
            persistLibraryIndexLocked()
            return removed.fileName
        }
        if let fileName = removedFileName {
            try? FileManager.default.removeItem(at: libraryCacheDir.appendingPathComponent(fileName))
        }
    }

    /// Copies an existing regular audio cache file into `library_cache` if not already present.
    /// Returns `true` if a new library cache entry was created, or `false` if already cached or unavailable.
    func promoteToLibraryCache(track: Track, quality: String) -> Bool {
        guard track.source.lowercased() != "local" else { return false }
        if isLibraryCached(track: track) {
            return false
        }

        let fm = FileManager.default
        let exactKey = cacheKey(track: track, quality: quality)

        let sourceEntry: CachedAudioEntry? = lock.withLock {
            if let exact = audioIndex[exactKey],
               fm.fileExists(atPath: audioDir.appendingPathComponent(exact.fileName).path) {
                return exact
            }
            var best: (entry: CachedAudioEntry, rank: Int)? = nil
            for entry in audioIndex.values where entry.trackKey == track.key {
                guard fm.fileExists(atPath: audioDir.appendingPathComponent(entry.fileName).path) else {
                    continue
                }
                let rank = max(Self.qualityRank(entry.actualQuality), Self.qualityRank(entry.requestedQuality))
                if best == nil || rank > best!.rank || (rank == best!.rank && entry.lastAccessedAt > best!.entry.lastAccessedAt) {
                    best = (entry, rank)
                }
            }
            return best?.entry
        }

        guard let bestEntry = sourceEntry else { return false }
        let srcUrl = audioDir.appendingPathComponent(bestEntry.fileName)
        let ext = srcUrl.pathExtension.isEmpty ? "mp3" : srcUrl.pathExtension
        let safeName = Self.sanitizeFileComponent("\(track.artist) - \(track.name)")
        let fileName = "\(safeName) [\(KugouProvider.md5Hex(track.key).prefix(6))].\(ext)"
        let targetUrl = libraryCacheDir.appendingPathComponent(fileName)
        let partUrl = libraryCacheDir.appendingPathComponent("\(fileName).\(UUID().uuidString).part")

        do {
            try fm.copyItem(at: srcUrl, to: partUrl)
            if fm.fileExists(atPath: targetUrl.path) {
                try fm.removeItem(at: targetUrl)
            }
            try fm.moveItem(at: partUrl, to: targetUrl)
        } catch {
            try? fm.removeItem(at: partUrl)
            return false
        }

        let fileSize = (try? targetUrl.resourceValues(forKeys: [.fileSizeKey]).fileSize).map { UInt64(max(0, $0)) } ?? bestEntry.sizeBytes
        let now = UInt64(Date().timeIntervalSince1970)
        let libEntry = CachedAudioEntry(
            cacheKey: track.key,
            trackKey: track.key,
            track: track,
            requestedQuality: bestEntry.requestedQuality,
            actualQuality: bestEntry.actualQuality,
            actualSource: bestEntry.actualSource,
            fileName: fileName,
            sizeBytes: fileSize,
            createdAt: now,
            lastAccessedAt: now,
            playCount: max(bestEntry.playCount, 1)
        )

        lock.withLock {
            libraryIndex[track.key] = libEntry
            persistLibraryIndexLocked()
        }
        return true
    }

    func lookupLyric(track: Track) -> LyricData? {
        let file = lyricsDir.appendingPathComponent("\(lyricKey(track: track)).json")
        guard let data = try? Data(contentsOf: file) else { return nil }
        return lock.withLock {
            try? decoder.decode(LyricData.self, from: data)
        }
    }

    func saveLyric(track: Track, lyric: LyricData) {
        guard !lyric.lyric.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        let file = lyricsDir.appendingPathComponent("\(lyricKey(track: track)).json")
        let data = lock.withLock {
            try? encoder.encode(lyric)
        }
        if let data {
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
                let safeName = Self.sanitizeFileComponent("\(track.artist) - \(track.name)")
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
                    self.persistLibraryIndexLocked()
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
                    self.persistAudioIndexLocked()
                }
                if maxMb > 0 { self.evictIfNeeded(maxBytes: maxMb * 1024 * 1024) }
            }
        }
    }

    func stats(settings: AppSettings) -> CacheStats {
        let fm = FileManager.default
        let (audioCount, audioBytes, libCount, libBytes) = lock.withLock {
            (
                audioIndex.count,
                audioIndex.values.reduce(UInt64(0)) { $0 + $1.sizeBytes },
                libraryIndex.count,
                libraryIndex.values.reduce(UInt64(0)) { $0 + $1.sizeBytes }
            )
        }
        let lyricFiles = (try? fm.contentsOfDirectory(at: lyricsDir, includingPropertiesForKeys: [.fileSizeKey])) ?? []
        let lyricBytes = lyricFiles.reduce(UInt64(0)) { acc, url in
            acc + UInt64((try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        }

        var result = CacheStats()
        result.audioCount = audioCount
        result.audioBytes = audioBytes
        result.lyricCount = lyricFiles.count
        result.lyricBytes = lyricBytes
        result.apiEntryCount = 0
        result.totalBytes = audioBytes + lyricBytes
        result.maxBytes = settings.cacheMaxMb * 1024 * 1024
        result.cacheDir = cacheDir.path
        result.cacheEnabled = settings.cacheEnabled
        result.libraryDownloadCount = libCount
        result.libraryDownloadBytes = libBytes
        result.libraryDownloadDir = libraryCacheDir.path
        result.libraryDownloadEnabled = settings.libraryDownloadCacheEnabled
        return result
    }

    func clear(scope: String, protectedTrackKeys: Set<String> = []) {
        let fm = FileManager.default
        let normalized = scope.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()

        if normalized == "all" || normalized == "audio" {
            if protectedTrackKeys.isEmpty {
                lock.withLock { audioIndex.removeAll() }
                try? fm.removeItem(at: audioDir)
                try? fm.createDirectory(at: audioDir, withIntermediateDirectories: true)
                try? fm.removeItem(at: cacheDir.appendingPathComponent("audio_index.json"))
            } else {
                let removedFiles: [String] = lock.withLock {
                    var toDelete: [String] = []
                    audioIndex = audioIndex.filter { _, entry in
                        if protectedTrackKeys.contains(entry.trackKey) {
                            return true
                        }
                        toDelete.append(entry.fileName)
                        return false
                    }
                    persistAudioIndexLocked()
                    return toDelete
                }
                for fileName in removedFiles {
                    try? fm.removeItem(at: audioDir.appendingPathComponent(fileName))
                }
            }
        }

        if normalized == "all" || normalized == "lyrics" {
            if normalized == "all" && !protectedTrackKeys.isEmpty {
                let protectedLyricFiles = Set(protectedTrackKeys.map { "\(KugouProvider.md5Hex($0)).json" })
                let files = (try? fm.contentsOfDirectory(at: lyricsDir, includingPropertiesForKeys: nil)) ?? []
                for fileUrl in files where !protectedLyricFiles.contains(fileUrl.lastPathComponent) {
                    try? fm.removeItem(at: fileUrl)
                }
            } else {
                try? fm.removeItem(at: lyricsDir)
                try? fm.createDirectory(at: lyricsDir, withIntermediateDirectories: true)
            }
        }

        if normalized == "library_downloads" {
            lock.withLock { libraryIndex.removeAll() }
            try? fm.removeItem(at: libraryCacheDir)
            try? fm.createDirectory(at: libraryCacheDir, withIntermediateDirectories: true)
        }
    }

    @discardableResult
    func adoptExistingLibraryFiles(tracks: [Track]) -> Int {
        guard !tracks.isEmpty else { return 0 }
        let fm = FileManager.default
        guard let urls = try? fm.contentsOfDirectory(
            at: libraryCacheDir,
            includingPropertiesForKeys: [.isRegularFileKey, .fileSizeKey],
            options: [.skipsHiddenFiles]
        ) else {
            return 0
        }

        let audioExts: Set<String> = ["mp3", "flac", "m4a", "ogg", "opus", "wav", "aac"]
        struct DiskCandidate {
            let fileName: String
            let sizeBytes: UInt64
            let stemNorm: String
        }

        var candidates: [DiskCandidate] = []
        var byStem: [String: [Int]] = [:]

        for url in urls {
            let vals = try? url.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
            guard vals?.isRegularFile == true else { continue }
            let sz = UInt64(max(0, vals?.fileSize ?? 0))
            guard sz >= 4096 else { continue }
            let fileName = url.lastPathComponent
            let ext = url.pathExtension.lowercased()
            guard audioExts.contains(ext) else { continue }

            let noExt = url.deletingPathExtension().lastPathComponent
            let cleanStem: String
            if let openRange = noExt.range(of: " [", options: .backwards),
               noExt.hasSuffix("]") {
                // Cache tags look like " [wy_1001]" — the underscore is the reliable marker,
                // keeping legitimate brackets such as "Song [Live]" intact.
                let inner = String(noExt[noExt.index(openRange.lowerBound, offsetBy: 2)..<noExt.index(before: noExt.endIndex)])
                if !inner.isEmpty, inner.count <= 40, inner.contains("_") {
                    cleanStem = String(noExt[..<openRange.lowerBound]).trimmingCharacters(in: .whitespaces)
                } else {
                    cleanStem = noExt
                }
            } else {
                cleanStem = noExt
            }
            let norm = Self.normalizeMatchKey(cleanStem)
            let idx = candidates.count
            candidates.append(DiskCandidate(fileName: fileName, sizeBytes: sz, stemNorm: norm))
            if !norm.isEmpty {
                byStem[norm, default: []].append(idx)
            }
        }

        guard !candidates.isEmpty else { return 0 }

        let now = UInt64(Date().timeIntervalSince1970)
        return lock.withLock {
            var used = Set(libraryIndex.values.map { $0.fileName.lowercased() })
            var adopted = 0

            for track in tracks where track.source.lowercased() != "local" {
                if let existing = libraryIndex[track.key],
                   fm.fileExists(atPath: libraryCacheDir.appendingPathComponent(existing.fileName).path) {
                    continue
                }

                let title = track.name.trimmingCharacters(in: .whitespacesAndNewlines)
                let artist = track.artist.trimmingCharacters(in: .whitespacesAndNewlines)
                let primaryArtist = artist.split(whereSeparator: { "/,、&".contains($0) }).first.map {
                    String($0).trimmingCharacters(in: .whitespacesAndNewlines)
                } ?? ""

                var stems: [String] = []
                if !artist.isEmpty {
                    stems.append(Self.normalizeMatchKey("\(artist) - \(title)"))
                    stems.append(Self.normalizeMatchKey(Self.sanitizeFileComponent("\(artist) - \(title)")))
                    stems.append(Self.normalizeMatchKey("\(title) - \(artist)"))
                }
                if !primaryArtist.isEmpty && primaryArtist != artist {
                    stems.append(Self.normalizeMatchKey("\(primaryArtist) - \(title)"))
                }

                var matchedIdx: Int? = nil
                for stem in stems where !stem.isEmpty {
                    if let hits = byStem[stem]?.filter({ !used.contains(candidates[$0].fileName.lowercased()) }),
                       let best = hits.max(by: { candidates[$0].sizeBytes < candidates[$1].sizeBytes }) {
                        matchedIdx = best
                        break
                    }
                }

                if matchedIdx == nil {
                    let titleNorm = Self.normalizeMatchKey(title)
                    if titleNorm.count >= 2,
                       let hits = byStem[titleNorm]?.filter({ !used.contains(candidates[$0].fileName.lowercased()) }),
                       hits.count == 1 {
                        matchedIdx = hits[0]
                    }
                }

                if let idx = matchedIdx {
                    let cand = candidates[idx]
                    let quality = cand.fileName.lowercased().hasSuffix(".flac") ? "flac" : "320k"
                    used.insert(cand.fileName.lowercased())
                    libraryIndex[track.key] = CachedAudioEntry(
                        cacheKey: track.key,
                        trackKey: track.key,
                        track: track,
                        requestedQuality: quality,
                        actualQuality: quality,
                        actualSource: track.source,
                        fileName: cand.fileName,
                        sizeBytes: cand.sizeBytes,
                        createdAt: now,
                        lastAccessedAt: now,
                        playCount: 1
                    )
                    adopted += 1
                }
            }

            if adopted > 0 {
                persistLibraryIndexLocked()
            }
            return adopted
        }
    }

    private static func normalizeMatchKey(_ raw: String) -> String {
        // Mirrors Rust `normalize_cache_match_key`: drop whitespace/punctuation plus the
        // decorative separators commonly found in artist names, then case-fold.
        let disallowed = CharacterSet.whitespacesAndNewlines.union(.punctuationCharacters)
        let separators: Set<Unicode.Scalar> = ["\u{00B7}", "\u{2022}", "\u{2014}", "\u{2013}"]
        let scalars = raw.unicodeScalars.filter {
            !disallowed.contains($0) && !separators.contains($0)
        }
        return String(String.UnicodeScalarView(scalars)).lowercased()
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
            persistAudioIndexLocked()
        }
    }
}
