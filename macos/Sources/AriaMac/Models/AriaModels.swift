import Foundation

// MARK: - App Metadata

enum AriaAppInfo {
    static let repoSlug = "Genlue/Aria"
    static let repoUrl = "https://github.com/Genlue/Aria"
    static let fallbackVersion = "1.7.10"

    static var currentVersion: String {
        if let v = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String {
            let trimmed = v.trimmingCharacters(in: .whitespacesAndNewlines)
            if !trimmed.isEmpty { return trimmed }
        }
        return fallbackVersion
    }

    static let accentPresets: [(key: String, label: String)] = [
        ("indigo", "靛紫"),
        ("blue", "海蓝"),
        ("pink", "品红"),
        ("orange", "琥珀"),
        ("green", "翠绿"),
        ("teal", "青碧"),
        ("purple", "紫罗兰"),
    ]

    static func normalizeAccentKey(_ raw: String) -> String {
        switch raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "blue", "#0a84ff": return "blue"
        case "pink", "rose", "#ff2d55": return "pink"
        case "orange", "amber", "#ff9f0a": return "orange"
        case "green", "#30d158": return "green"
        case "teal", "cyan", "#32ade6": return "teal"
        case "purple", "#af52de": return "purple"
        case "indigo", "#5e5ce6": return "indigo"
        default: return "indigo"
        }
    }

    static func accentLabel(_ raw: String) -> String {
        let key = normalizeAccentKey(raw)
        return accentPresets.first(where: { $0.key == key })?.label ?? "靛紫"
    }
}

// MARK: - JSON AnyCodable Helper

enum JSONValue: Codable, Hashable, Sendable {
    case null
    case bool(Bool)
    case int(Int64)
    case double(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .null
        } else if let b = try? container.decode(Bool.self) {
            self = .bool(b)
        } else if let i = try? container.decode(Int64.self) {
            self = .int(i)
        } else if let d = try? container.decode(Double.self) {
            self = .double(d)
        } else if let s = try? container.decode(String.self) {
            self = .string(s)
        } else if let arr = try? container.decode([JSONValue].self) {
            self = .array(arr)
        } else if let obj = try? container.decode([String: JSONValue].self) {
            self = .object(obj)
        } else {
            self = .null
        }
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .null: try container.encodeNil()
        case .bool(let b): try container.encode(b)
        case .int(let i): try container.encode(i)
        case .double(let d): try container.encode(d)
        case .string(let s): try container.encode(s)
        case .array(let a): try container.encode(a)
        case .object(let o): try container.encode(o)
        }
    }

    var stringValue: String? {
        switch self {
        case .string(let s): return s
        case .int(let i): return String(i)
        case .double(let d): return String(Int64(d))
        default: return nil
        }
    }

    var uint64Value: UInt64? {
        switch self {
        case .int(let i) where i >= 0: return UInt64(i)
        case .double(let d) where d >= 0: return UInt64(d)
        case .string(let s): return UInt64(s)
        default: return nil
        }
    }

    var objectValue: [String: JSONValue]? {
        if case .object(let o) = self { return o }
        return nil
    }

    func toFoundation() -> Any {
        switch self {
        case .null: return NSNull()
        case .bool(let b): return b
        case .int(let i): return i
        case .double(let d): return d
        case .string(let s): return s
        case .array(let a): return a.map { $0.toFoundation() }
        case .object(let o): return o.mapValues { $0.toFoundation() }
        }
    }
}

// MARK: - Core Music DTOs (1:1 parity with aria-core/src/models.rs)

struct Track: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var source: String
    var name: String
    var artist: String
    var album: String
    var durationMs: UInt64
    var coverUrl: String?
    var qualities: [String]
    var extra: JSONValue

    var key: String { "\(source):\(id)" }

    enum CodingKeys: String, CodingKey {
        case id, source, name, artist, album, durationMs, coverUrl, qualities, extra
    }

    init(
        id: String,
        source: String,
        name: String,
        artist: String,
        album: String = "",
        durationMs: UInt64 = 0,
        coverUrl: String? = nil,
        qualities: [String] = ["128k"],
        extra: JSONValue = .object([:])
    ) {
        self.id = id
        self.source = source
        self.name = name
        self.artist = artist
        self.album = album
        self.durationMs = durationMs
        self.coverUrl = coverUrl
        self.qualities = qualities
        self.extra = extra
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        source = try c.decode(String.self, forKey: .source)
        name = try c.decode(String.self, forKey: .name)
        artist = try c.decode(String.self, forKey: .artist)
        album = try c.decodeIfPresent(String.self, forKey: .album) ?? ""
        durationMs = try c.decodeIfPresent(UInt64.self, forKey: .durationMs) ?? 0
        coverUrl = try c.decodeIfPresent(String.self, forKey: .coverUrl)
        qualities = try c.decodeIfPresent([String].self, forKey: .qualities) ?? []
        extra = try c.decodeIfPresent(JSONValue.self, forKey: .extra) ?? .object([:])
    }
}

struct SearchResult: Codable, Hashable, Sendable {
    var tracks: [Track]
    var total: UInt32
    var page: UInt32
    var limit: UInt32
    var source: String
}

struct ChartInfo: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var source: String
    var name: String
    var description: String
    var coverUrl: String?
    var updateFreq: String
}

struct PlaylistSummary: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var source: String
    var name: String
    var creator: String
    var coverUrl: String?
    var playCount: UInt64
    var trackCount: UInt32
}

struct PlaylistDetail: Codable, Hashable, Sendable {
    var summary: PlaylistSummary
    var tracks: [Track]
}

struct StreamInfo: Codable, Hashable, Sendable {
    var url: String
    var proxyUrl: String
    var quality: String
    var source: String
    var headers: [String: String]
    var cached: Bool
    var cacheKind: String?
}

struct LyricData: Codable, Hashable, Sendable {
    var lyric: String
    var tlyric: String?
    var rlyric: String?
}

struct LyricLine: Identifiable, Hashable, Sendable {
    var id: String { "\(timeMs)-\(text)" }
    var timeMs: UInt64
    var text: String
    var translation: String?
}

struct UserPlaylist: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var createdAt: UInt64
    var updatedAt: UInt64
    var description: String
    var coverUrl: String?
    var pinned: Bool
    var tracks: [Track]

    init(
        id: String = UUID().uuidString,
        name: String,
        createdAt: UInt64 = UInt64(Date().timeIntervalSince1970),
        updatedAt: UInt64 = UInt64(Date().timeIntervalSince1970),
        description: String = "",
        coverUrl: String? = nil,
        pinned: Bool = false,
        tracks: [Track] = []
    ) {
        self.id = id
        self.name = name
        self.createdAt = createdAt
        self.updatedAt = updatedAt
        self.description = description
        self.coverUrl = coverUrl
        self.pinned = pinned
        self.tracks = tracks
    }

    var effectiveCoverUrl: String? {
        if let custom = coverUrl?.trimmingCharacters(in: .whitespacesAndNewlines), !custom.isEmpty {
            return custom
        }
        return tracks.compactMap { $0.coverUrl?.trimmingCharacters(in: .whitespacesAndNewlines) }.first { !$0.isEmpty }
    }
}

struct AppSettings: Codable, Hashable, Sendable {
    var defaultSource: String = "all"
    var quality: String = "320k"
    var themeMode: String = "system"
    var accentColor: String = "indigo"
    var showTranslation: Bool = true
    var downloadDir: String = ""
    /// Custom cache root (hosts `cache/` and `library_cache/`). Empty = default app data dir.
    var cacheDir: String = ""
    var localFolders: [String] = []
    var activeLxSourceId: String? = nil
    var activeLxSourceIds: [String]? = nil
    var protectFavoriteCache: Bool = true
    var libraryDownloadCacheEnabled: Bool = false
    var favoritesSort: String = "added_desc"
    var pageSize: UInt32 = 50
    var cacheEnabled: Bool = true
    var cacheMaxMb: UInt64 = 1024
    var prefetchNext: Bool = true
    var volume: Double = 0.8
    var playMode: String = "loop_list"
    var eqPreset: String = "flat"
    var eqBands: [Double] = Array(repeating: 0.0, count: 10)
    var lyricFontSize: Double = 26.0
    var lyricLineGap: Double = 22.0
    var lyricBlurStrength: Double = 0.85
    var lyricAlign: String = "left"
    var lyricAnchorOffset: Double = 0.0
    var lyricActiveScale: Double = 1.08
    var lyricDimStrength: Double = 1.0
    var navBgStyle: String = "accent"
    var npBgFlow: Bool = true
    var npBgEffect: String = "fluid"
    var npBgIntensity: Double = 1.0
    var npBgSpeed: Double = 1.0
    var npCoverMode: String = "square"
    var webdavUrl: String = "https://dav.jianguoyun.com/dav/"
    var webdavUsername: String = ""
    var webdavPassword: String = ""
    var webdavRemotePath: String = "Aria/aria-backup.json"
    var webdavLastSyncAt: UInt64? = nil
    var showMenuBarIcon: Bool = true
    var menuBarShowTitle: Bool = false
    var menuBarIconStyle: String = "auto"

    var effectiveLxSourceIds: [String] {
        if let ids = activeLxSourceIds { return ids }
        return activeLxSourceId.map { [$0] } ?? []
    }
}

struct LibraryState: Codable, Hashable, Sendable {
    var favorites: [Track] = []
    var playlists: [UserPlaylist] = []
    var history: [Track] = []
    var settings: AppSettings = AppSettings()
}

struct LxSourceMeta: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var name: String
    var version: String = "1.0.0"
    var author: String = ""
    var description: String = ""
    var homepage: String = ""
    var originUrl: String? = nil
    var enabled: Bool = true
    var createdAt: UInt64 = 0
}

struct DownloadRecord: Codable, Identifiable, Hashable, Sendable {
    var id: String
    var track: Track
    var filePath: String
    var sizeBytes: UInt64
    var quality: String
    var downloadedAt: UInt64
}

struct TrackPlayStat: Codable, Identifiable, Hashable, Sendable {
    var id: String { track.key }
    var track: Track
    var playCount: UInt64 = 0
    var lastPlayedAt: UInt64 = 0
    var totalPlayedMs: UInt64 = 0
}

struct PlayStats: Codable, Hashable, Sendable {
    var tracks: [TrackPlayStat] = []
    var updatedAt: UInt64 = 0
}

struct CachedAudioEntry: Codable, Identifiable, Hashable, Sendable {
    var id: String { cacheKey }
    var cacheKey: String
    var trackKey: String
    var track: Track
    var requestedQuality: String
    var actualQuality: String
    var actualSource: String
    var fileName: String
    var sizeBytes: UInt64
    var createdAt: UInt64
    var lastAccessedAt: UInt64
    var playCount: UInt32
}

struct CacheStats: Codable, Hashable, Sendable {
    var audioCount: Int = 0
    var audioBytes: UInt64 = 0
    var lyricCount: Int = 0
    var lyricBytes: UInt64 = 0
    var apiEntryCount: Int = 0
    var totalBytes: UInt64 = 0
    var maxBytes: UInt64 = 0
    var cacheDir: String = ""
    var cacheEnabled: Bool = true
    var libraryDownloadCount: Int = 0
    var libraryDownloadBytes: UInt64 = 0
    var libraryDownloadDir: String = ""
    var libraryDownloadEnabled: Bool = true
}

struct UpdateInfo: Codable, Hashable, Sendable {
    var currentVersion: String
    var latestVersion: String
    var hasUpdate: Bool
    var releaseName: String = ""
    var releaseNotes: String = ""
    var publishedAt: String = ""
    var htmlUrl: String = ""
    var assetName: String? = nil
    var downloadUrl: String? = nil
    var assetSize: UInt64 = 0
}

// MARK: - Backup & WebDAV DTOs

struct BackupScopeSelection: Codable, Hashable, Sendable {
    var sources: Bool = true
    var settings: Bool = true
    var playlists: Bool = true
    var quickPlaylists: Bool = true
    var favorites: Bool = true
}

enum BackupImportMode: String, Codable, Sendable {
    case merge
    case replace
}

struct BackupLxSourceItem: Codable, Hashable, Sendable {
    var meta: LxSourceMeta
    var script: String
    var isPrimary: Bool = false
    var activeOrder: Int? = nil
}

struct BackupBundle: Codable, Hashable, Sendable {
    var format: String = "aria-backup"
    var version: UInt32 = 1
    var exportedAt: UInt64 = 0
    var appVersion: String = AriaAppInfo.currentVersion
    var scopes: [String] = []
    var lxSources: [BackupLxSourceItem]? = nil
    var activeLxSourceIds: [String]? = nil
    var settings: AppSettings? = nil
    var playlists: [UserPlaylist]? = nil
    var quickPlaylists: [UserPlaylist]? = nil
    var favorites: [Track]? = nil
}

struct BackupInspectResult: Codable, Hashable, Sendable {
    var format: String
    var version: UInt32
    var exportedAt: UInt64
    var appVersion: String
    var hasSources: Bool
    var sourcesCount: Int
    var hasSettings: Bool
    var hasPlaylists: Bool
    var playlistsCount: Int
    var playlistTracksCount: Int
    var hasQuickPlaylists: Bool = false
    var quickPlaylistsCount: Int = 0
    var hasFavorites: Bool
    var favoritesCount: Int
    var hasWebdavCredentials: Bool
}

struct WebDavConfig: Codable, Hashable, Sendable {
    var url: String = "https://dav.jianguoyun.com/dav/"
    var username: String = ""
    var password: String = ""
    var remotePath: String = "Aria/aria-backup.json"
}

struct WebDavTestResult: Codable, Hashable, Sendable {
    var ok: Bool
    var message: String
    var remoteExists: Bool
    var remoteBytes: UInt64?
}

// MARK: - Playback Enums & Helpers

enum PlayMode: String, CaseIterable, Codable, Sendable {
    case loopList = "loop_list"
    case loopOne = "loop_one"
    case shuffle = "shuffle"
    case sequential = "sequential"

    var label: String {
        switch self {
        case .loopList: return "列表循环"
        case .loopOne: return "单曲循环"
        case .shuffle: return "随机播放"
        case .sequential: return "顺序播放"
        }
    }

    var systemImage: String {
        switch self {
        case .loopList: return "repeat"
        case .loopOne: return "repeat.1"
        case .shuffle: return "shuffle"
        case .sequential: return "arrow.right"
        }
    }

    var next: PlayMode {
        switch self {
        case .loopList: return .loopOne
        case .loopOne: return .shuffle
        case .shuffle: return .sequential
        case .sequential: return .loopList
        }
    }
}

enum PlaySourceOverride: Hashable, Sendable {
    case auto
    case builtinOnly
    case lxSource(String)
}

enum PlaylistSortOption: String, CaseIterable, Identifiable, Codable, Sendable {
    case nameAsc = "name_asc"
    case artistAsc = "artist_asc"
    case albumAsc = "album_asc"
    case durationDesc = "duration_desc"
    case source = "source"
    case reverse = "reverse"

    var id: String { rawValue }

    var label: String {
        switch self {
        case .nameAsc: return "按歌名 (A-Z)"
        case .artistAsc: return "按歌手 (A-Z)"
        case .albumAsc: return "按专辑 (A-Z)"
        case .durationDesc: return "按时长 (长→短)"
        case .source: return "按平台来源"
        case .reverse: return "倒序排列"
        }
    }
}

enum AppSidebarPage: String, CaseIterable, Identifiable, Hashable {
    case discover
    case search
    case favorites
    case playlists
    case stats
    case local
    case sources
    case settings

    var id: String { rawValue }

    var title: String {
        switch self {
        case .discover: return "发现音乐"
        case .search: return "搜索"
        case .favorites: return "我喜欢的"
        case .playlists: return "自建歌单"
        case .stats: return "听歌统计"
        case .local: return "本地与下载"
        case .sources: return "自定义音源"
        case .settings: return "设置"
        }
    }

    var systemImage: String {
        switch self {
        case .discover: return "sparkles"
        case .search: return "magnifyingglass"
        case .favorites: return "heart.fill"
        case .playlists: return "music.note.list"
        case .stats: return "chart.bar.fill"
        case .local: return "folder.fill"
        case .sources: return "puzzlepiece.extension.fill"
        case .settings: return "gearshape.fill"
        }
    }
}

enum AriaFormatting {
    static func sourceLabel(_ source: String) -> String {
        switch source.lowercased() {
        case "wy", "netease": return "网易云"
        case "tx", "qq": return "QQ音乐"
        case "kg", "kugou": return "酷狗"
        case "kw", "kuwo": return "酷我"
        case "local": return "本地"
        case "all": return "全平台"
        default: return source.uppercased()
        }
    }

    static func formatDuration(_ ms: UInt64) -> String {
        let totalSecs = ms / 1000
        let mins = totalSecs / 60
        let secs = totalSecs % 60
        return String(format: "%02d:%02d", mins, secs)
    }

    static func formatBytes(_ bytes: UInt64) -> String {
        if bytes >= 1024 * 1024 * 1024 {
            return String(format: "%.2f GB", Double(bytes) / (1024 * 1024 * 1024))
        } else if bytes >= 1024 * 1024 {
            return String(format: "%.1f MB", Double(bytes) / (1024 * 1024))
        } else if bytes >= 1024 {
            return String(format: "%.0f KB", Double(bytes) / 1024)
        } else {
            return "\(bytes) B"
        }
    }

    static func formatRelativeOrDate(_ timestamp: UInt64) -> String {
        guard timestamp > 0 else { return "未知" }
        let date = Date(timeIntervalSince1970: TimeInterval(timestamp))
        let diff = Date().timeIntervalSince(date)
        if diff >= 0 {
            if diff < 60 { return "刚刚" }
            if diff < 3600 { return "\(Int(diff / 60)) 分钟前" }
            if diff < 86_400 { return "\(Int(diff / 3600)) 小时前" }
            if diff < 7 * 86_400 { return "\(Int(diff / 86_400)) 天前" }
        }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "zh_CN")
        formatter.dateFormat = "yyyy-MM-dd HH:mm"
        return formatter.string(from: date)
    }
}

// MARK: - Defensive Decodable Conformance (Parity with aria-core/src/models.rs)

extension UserPlaylist {
    enum CodingKeys: String, CodingKey {
        case id, name, createdAt, updatedAt, description, coverUrl, pinned, tracks
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        createdAt = try c.decodeIfPresent(UInt64.self, forKey: .createdAt) ?? 0
        updatedAt = try c.decodeIfPresent(UInt64.self, forKey: .updatedAt) ?? 0
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        coverUrl = try c.decodeIfPresent(String.self, forKey: .coverUrl)
        pinned = try c.decodeIfPresent(Bool.self, forKey: .pinned) ?? false
        tracks = try c.decodeIfPresent([Track].self, forKey: .tracks) ?? []
    }
}

extension AppSettings {
    enum CodingKeys: String, CodingKey {
        case defaultSource, quality, themeMode, accentColor, showTranslation
        case downloadDir, cacheDir, localFolders, activeLxSourceId, activeLxSourceIds
        case protectFavoriteCache, libraryDownloadCacheEnabled, favoritesSort, pageSize
        case cacheEnabled, cacheMaxMb, prefetchNext, volume, playMode, eqPreset, eqBands
        case lyricFontSize, lyricLineGap, lyricBlurStrength, lyricAlign, lyricAnchorOffset
        case lyricActiveScale, lyricDimStrength, navBgStyle
        case npBgFlow, npBgEffect, npBgIntensity, npBgSpeed, npCoverMode
        case webdavUrl, webdavUsername, webdavPassword, webdavRemotePath, webdavLastSyncAt
        case showMenuBarIcon, menuBarShowTitle, menuBarIconStyle
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = AppSettings()
        defaultSource = try c.decodeIfPresent(String.self, forKey: .defaultSource) ?? d.defaultSource
        quality = try c.decodeIfPresent(String.self, forKey: .quality) ?? d.quality
        themeMode = try c.decodeIfPresent(String.self, forKey: .themeMode) ?? d.themeMode
        let rawAccent = try c.decodeIfPresent(String.self, forKey: .accentColor) ?? d.accentColor
        accentColor = AriaAppInfo.normalizeAccentKey(rawAccent)
        showTranslation = try c.decodeIfPresent(Bool.self, forKey: .showTranslation) ?? d.showTranslation
        downloadDir = try c.decodeIfPresent(String.self, forKey: .downloadDir) ?? d.downloadDir
        cacheDir = try c.decodeIfPresent(String.self, forKey: .cacheDir) ?? d.cacheDir
        localFolders = try c.decodeIfPresent([String].self, forKey: .localFolders) ?? d.localFolders
        activeLxSourceId = try c.decodeIfPresent(String.self, forKey: .activeLxSourceId)
        activeLxSourceIds = try c.decodeIfPresent([String].self, forKey: .activeLxSourceIds)
        protectFavoriteCache = try c.decodeIfPresent(Bool.self, forKey: .protectFavoriteCache) ?? d.protectFavoriteCache
        libraryDownloadCacheEnabled = try c.decodeIfPresent(Bool.self, forKey: .libraryDownloadCacheEnabled) ?? d.libraryDownloadCacheEnabled
        favoritesSort = try c.decodeIfPresent(String.self, forKey: .favoritesSort) ?? d.favoritesSort
        pageSize = try c.decodeIfPresent(UInt32.self, forKey: .pageSize) ?? d.pageSize
        cacheEnabled = try c.decodeIfPresent(Bool.self, forKey: .cacheEnabled) ?? d.cacheEnabled
        cacheMaxMb = try c.decodeIfPresent(UInt64.self, forKey: .cacheMaxMb) ?? d.cacheMaxMb
        prefetchNext = try c.decodeIfPresent(Bool.self, forKey: .prefetchNext) ?? d.prefetchNext
        volume = try c.decodeIfPresent(Double.self, forKey: .volume) ?? d.volume
        playMode = try c.decodeIfPresent(String.self, forKey: .playMode) ?? d.playMode
        eqPreset = try c.decodeIfPresent(String.self, forKey: .eqPreset) ?? d.eqPreset
        eqBands = try c.decodeIfPresent([Double].self, forKey: .eqBands) ?? d.eqBands
        lyricFontSize = try c.decodeIfPresent(Double.self, forKey: .lyricFontSize) ?? d.lyricFontSize
        lyricLineGap = try c.decodeIfPresent(Double.self, forKey: .lyricLineGap) ?? d.lyricLineGap
        lyricBlurStrength = try c.decodeIfPresent(Double.self, forKey: .lyricBlurStrength) ?? d.lyricBlurStrength
        lyricAlign = try c.decodeIfPresent(String.self, forKey: .lyricAlign) ?? d.lyricAlign
        lyricAnchorOffset = try c.decodeIfPresent(Double.self, forKey: .lyricAnchorOffset) ?? d.lyricAnchorOffset
        lyricActiveScale = try c.decodeIfPresent(Double.self, forKey: .lyricActiveScale) ?? d.lyricActiveScale
        lyricDimStrength = try c.decodeIfPresent(Double.self, forKey: .lyricDimStrength) ?? d.lyricDimStrength
        navBgStyle = try c.decodeIfPresent(String.self, forKey: .navBgStyle) ?? d.navBgStyle
        npBgFlow = try c.decodeIfPresent(Bool.self, forKey: .npBgFlow) ?? d.npBgFlow
        npBgEffect = try c.decodeIfPresent(String.self, forKey: .npBgEffect) ?? d.npBgEffect
        npBgIntensity = try c.decodeIfPresent(Double.self, forKey: .npBgIntensity) ?? d.npBgIntensity
        npBgSpeed = try c.decodeIfPresent(Double.self, forKey: .npBgSpeed) ?? d.npBgSpeed
        npCoverMode = try c.decodeIfPresent(String.self, forKey: .npCoverMode) ?? d.npCoverMode
        webdavUrl = try c.decodeIfPresent(String.self, forKey: .webdavUrl) ?? d.webdavUrl
        webdavUsername = try c.decodeIfPresent(String.self, forKey: .webdavUsername) ?? d.webdavUsername
        webdavPassword = try c.decodeIfPresent(String.self, forKey: .webdavPassword) ?? d.webdavPassword
        webdavRemotePath = try c.decodeIfPresent(String.self, forKey: .webdavRemotePath) ?? d.webdavRemotePath
        webdavLastSyncAt = try c.decodeIfPresent(UInt64.self, forKey: .webdavLastSyncAt)
        showMenuBarIcon = try c.decodeIfPresent(Bool.self, forKey: .showMenuBarIcon) ?? d.showMenuBarIcon
        menuBarShowTitle = try c.decodeIfPresent(Bool.self, forKey: .menuBarShowTitle) ?? d.menuBarShowTitle
        let rawMenuStyle = try c.decodeIfPresent(String.self, forKey: .menuBarIconStyle) ?? d.menuBarIconStyle
        menuBarIconStyle = rawMenuStyle == "brand" ? "brand" : "auto"
    }
}

extension LibraryState {
    enum CodingKeys: String, CodingKey {
        case favorites, playlists, history, settings
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        favorites = try c.decodeIfPresent([Track].self, forKey: .favorites) ?? []
        playlists = try c.decodeIfPresent([UserPlaylist].self, forKey: .playlists) ?? []
        history = try c.decodeIfPresent([Track].self, forKey: .history) ?? []
        settings = try c.decodeIfPresent(AppSettings.self, forKey: .settings) ?? AppSettings()
    }
}

extension LxSourceMeta {
    enum CodingKeys: String, CodingKey {
        case id, name, version, author, description, homepage, originUrl, enabled, createdAt
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? ""
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? ""
        version = try c.decodeIfPresent(String.self, forKey: .version) ?? "1.0.0"
        author = try c.decodeIfPresent(String.self, forKey: .author) ?? ""
        description = try c.decodeIfPresent(String.self, forKey: .description) ?? ""
        homepage = try c.decodeIfPresent(String.self, forKey: .homepage) ?? ""
        originUrl = try c.decodeIfPresent(String.self, forKey: .originUrl)
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        createdAt = try c.decodeIfPresent(UInt64.self, forKey: .createdAt) ?? 0
    }
}

extension TrackPlayStat {
    enum CodingKeys: String, CodingKey {
        case track, playCount, lastPlayedAt, totalPlayedMs
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        track = try c.decode(Track.self, forKey: .track)
        playCount = try c.decodeIfPresent(UInt64.self, forKey: .playCount) ?? 0
        lastPlayedAt = try c.decodeIfPresent(UInt64.self, forKey: .lastPlayedAt) ?? 0
        totalPlayedMs = try c.decodeIfPresent(UInt64.self, forKey: .totalPlayedMs) ?? 0
    }
}

extension PlayStats {
    enum CodingKeys: String, CodingKey {
        case tracks, updatedAt
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        tracks = try c.decodeIfPresent([TrackPlayStat].self, forKey: .tracks) ?? []
        updatedAt = try c.decodeIfPresent(UInt64.self, forKey: .updatedAt) ?? 0
    }
}

extension BackupLxSourceItem {
    enum CodingKeys: String, CodingKey {
        case meta, script, isPrimary, activeOrder
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        meta = try c.decodeIfPresent(LxSourceMeta.self, forKey: .meta) ?? LxSourceMeta(id: "", name: "")
        script = try c.decodeIfPresent(String.self, forKey: .script) ?? ""
        isPrimary = try c.decodeIfPresent(Bool.self, forKey: .isPrimary) ?? false
        activeOrder = try c.decodeIfPresent(Int.self, forKey: .activeOrder)
    }
}

extension BackupBundle {
    enum CodingKeys: String, CodingKey {
        case format, version, exportedAt, appVersion, scopes
        case lxSources, activeLxSourceIds, settings, playlists, favorites
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        format = try c.decodeIfPresent(String.self, forKey: .format) ?? "aria-backup"
        version = try c.decodeIfPresent(UInt32.self, forKey: .version) ?? 1
        exportedAt = try c.decodeIfPresent(UInt64.self, forKey: .exportedAt) ?? 0
        appVersion = try c.decodeIfPresent(String.self, forKey: .appVersion) ?? ""
        scopes = try c.decodeIfPresent([String].self, forKey: .scopes) ?? []
        lxSources = try c.decodeIfPresent([BackupLxSourceItem].self, forKey: .lxSources)
        activeLxSourceIds = try c.decodeIfPresent([String].self, forKey: .activeLxSourceIds)
        settings = try c.decodeIfPresent(AppSettings.self, forKey: .settings)
        playlists = try c.decodeIfPresent([UserPlaylist].self, forKey: .playlists)
        favorites = try c.decodeIfPresent([Track].self, forKey: .favorites)
    }
}
