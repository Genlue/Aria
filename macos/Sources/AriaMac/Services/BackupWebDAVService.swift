import Foundation

/// Handles aria-backup.json export/import and WebDAV sync (Jianguoyun / standard WebDAV).
final class BackupWebDAVService: Sendable {
    private let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.outputFormatting = [.prettyPrinted, .sortedKeys]
        return e
    }()
    private let decoder = JSONDecoder()

    func buildBundle(storage: StorageService, scopes: BackupScopeSelection, includeCredentials: Bool) -> BackupBundle {
        let lib = storage.getLibrary()
        let activeIds = lib.settings.effectiveLxSourceIds
        var scopeNames: [String] = []

        var lxItems: [BackupLxSourceItem]? = nil
        var bundleActiveIds: [String]? = nil
        if scopes.sources {
            scopeNames.append("sources")
            var items: [BackupLxSourceItem] = []
            for meta in storage.listLxSources() {
                if let script = try? storage.getLxScript(id: meta.id), !script.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    let order = activeIds.firstIndex(of: meta.id)
                    items.append(BackupLxSourceItem(meta: meta, script: script, isPrimary: order == 0, activeOrder: order))
                }
            }
            lxItems = items
            bundleActiveIds = activeIds
        }

        var settingsOut: AppSettings? = nil
        if scopes.settings {
            scopeNames.append("settings")
            var s = lib.settings
            if !includeCredentials {
                s.webdavUsername = ""
                s.webdavPassword = ""
                s.webdavLastSyncAt = nil
            }
            settingsOut = s
        }

        var playlistsOut: [UserPlaylist]? = nil
        if scopes.playlists {
            scopeNames.append("playlists")
            if scopes.quickPlaylists {
                playlistsOut = lib.playlists
            } else {
                playlistsOut = lib.playlists.map { pl in
                    var copy = pl
                    copy.pinned = false
                    return copy
                }
            }
        }

        var quickPlaylistsOut: [UserPlaylist]? = nil
        if scopes.quickPlaylists {
            scopeNames.append("quick_playlists")
            quickPlaylistsOut = lib.playlists.filter(\.pinned)
        }

        var favoritesOut: [Track]? = nil
        if scopes.favorites {
            scopeNames.append("favorites")
            favoritesOut = lib.favorites
        }

        return BackupBundle(
            format: "aria-backup",
            version: 1,
            exportedAt: UInt64(Date().timeIntervalSince1970),
            appVersion: AriaAppInfo.currentVersion,
            scopes: scopeNames,
            lxSources: lxItems,
            activeLxSourceIds: bundleActiveIds,
            settings: settingsOut,
            playlists: playlistsOut,
            quickPlaylists: quickPlaylistsOut,
            favorites: favoritesOut
        )
    }

    func inspectBundle(_ bundle: BackupBundle) -> BackupInspectResult {
        let sourcesCount = bundle.lxSources?
            .filter { !$0.script.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
            .count ?? 0
        let playlistsCount = bundle.playlists?.count ?? 0
        let playlistTracksCount = bundle.playlists?.reduce(0) { $0 + $1.tracks.count } ?? 0
        let hasQuickPlaylists: Bool
        let quickPlaylistsCount: Int
        if let qp = bundle.quickPlaylists {
            hasQuickPlaylists = true
            quickPlaylistsCount = qp.count
        } else {
            let legacyPinned = bundle.playlists?.filter(\.pinned).count ?? 0
            hasQuickPlaylists = legacyPinned > 0
            quickPlaylistsCount = legacyPinned
        }
        let favoritesCount = bundle.favorites?.count ?? 0
        let hasWebdavCredentials = bundle.settings.map {
            !$0.webdavUsername.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ||
            !$0.webdavPassword.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        } ?? false

        return BackupInspectResult(
            format: bundle.format,
            version: bundle.version,
            exportedAt: bundle.exportedAt,
            appVersion: bundle.appVersion,
            hasSources: bundle.lxSources != nil,
            sourcesCount: sourcesCount,
            hasSettings: bundle.settings != nil,
            hasPlaylists: bundle.playlists != nil,
            playlistsCount: playlistsCount,
            playlistTracksCount: playlistTracksCount,
            hasQuickPlaylists: hasQuickPlaylists,
            quickPlaylistsCount: quickPlaylistsCount,
            hasFavorites: bundle.favorites != nil,
            favoritesCount: favoritesCount,
            hasWebdavCredentials: hasWebdavCredentials
        )
    }

    func exportJSON(storage: StorageService, scopes: BackupScopeSelection, includeCredentials: Bool) throws -> String {
        let bundle = buildBundle(storage: storage, scopes: scopes, includeCredentials: includeCredentials)
        let data = try encoder.encode(bundle)
        return String(data: data, encoding: .utf8) ?? "{}"
    }

    func parseBundle(_ raw: String) throws -> BackupBundle {
        let clean = raw.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "\u{feff}", with: "")
        guard let data = clean.data(using: .utf8) else { throw MusicSourceError.invalidResponse("无效备份文本") }
        let bundle = try decoder.decode(BackupBundle.self, from: data)
        if !bundle.format.isEmpty && bundle.format != "aria-backup" {
            throw MusicSourceError.invalidResponse("不支持的备份格式: \(bundle.format)")
        }
        return bundle
    }

    func applyBundle(storage: StorageService, bundle: BackupBundle, scopes: BackupScopeSelection, mode: BackupImportMode, preserveCredentials: Bool) throws {
        let doSources = scopes.sources && bundle.lxSources != nil
        var restoredActive: [String]? = nil
        if doSources, let items = bundle.lxSources {
            restoredActive = try applyLxSources(storage: storage, items: items, bundle: bundle, mode: mode)
        }

        _ = try storage.updateLibrary { lib in
            if scopes.settings, var next = bundle.settings {
                let prev = lib.settings
                if !StorageService.isValidMacOSPath(next.downloadDir) {
                    next.downloadDir = storage.defaultDownloadDir.path
                }
                next.localFolders = next.localFolders.filter { StorageService.isValidMacOSPath($0) }
                let incomingCredsEmpty = next.webdavUsername.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    && next.webdavPassword.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                if preserveCredentials || incomingCredsEmpty {
                    if !prev.webdavUrl.isEmpty { next.webdavUrl = prev.webdavUrl }
                    next.webdavUsername = prev.webdavUsername
                    next.webdavPassword = prev.webdavPassword
                    if !prev.webdavRemotePath.isEmpty { next.webdavRemotePath = prev.webdavRemotePath }
                    next.webdavLastSyncAt = prev.webdavLastSyncAt
                }
                if !doSources {
                    next.activeLxSourceId = prev.activeLxSourceId
                    next.activeLxSourceIds = prev.activeLxSourceIds
                }
                lib.settings = next
            }
            if let active = restoredActive {
                lib.settings.activeLxSourceIds = active
                lib.settings.activeLxSourceId = active.first
            }
            let doPlaylists = scopes.playlists && bundle.playlists != nil
            let legacyQuick: [UserPlaylist]? = {
                guard bundle.quickPlaylists == nil, let pls = bundle.playlists else { return nil }
                let pinned = pls.filter(\.pinned)
                return pinned.isEmpty ? nil : pinned
            }()
            let incomingQuick = bundle.quickPlaylists ?? legacyQuick
            let doQuickPlaylists = scopes.quickPlaylists && incomingQuick != nil

            if doPlaylists, let incoming = bundle.playlists {
                applyPlaylists(target: &lib.playlists, incoming: incoming, mode: mode, syncPinned: doQuickPlaylists)
            }
            if doQuickPlaylists, let quickIncoming = incomingQuick {
                applyQuickPlaylists(
                    target: &lib.playlists,
                    incoming: quickIncoming,
                    mode: mode,
                    playlistsAlreadyReplaced: doPlaylists
                )
            }
            if scopes.favorites, let incoming = bundle.favorites {
                if mode == .replace {
                    var seen = Set<String>()
                    lib.favorites = incoming.filter { seen.insert($0.key).inserted }
                } else {
                    var seen = Set(lib.favorites.map(\.key))
                    for t in incoming where seen.insert(t.key).inserted {
                        lib.favorites.append(t)
                    }
                }
            }
        }
    }

    private func deriveBundleActiveIds(items: [BackupLxSourceItem], bundle: BackupBundle) -> [String] {
        if let explicit = bundle.activeLxSourceIds {
            if !explicit.isEmpty {
                return explicit
            }
            if items.allSatisfy({ !$0.meta.enabled && $0.activeOrder == nil && !$0.isPrimary }) {
                return []
            }
        }

        let ordered = items
            .compactMap { item -> (Int, String)? in
                guard let ord = item.activeOrder else { return nil }
                return (ord, item.meta.id)
            }
            .sorted { $0.0 < $1.0 }
        if !ordered.isEmpty {
            var seen = Set<String>()
            return ordered.map(\.1).filter { seen.insert($0).inserted }
        }

        var out: [String] = []
        for item in items where item.isPrimary && !out.contains(item.meta.id) {
            out.append(item.meta.id)
        }
        for item in items where item.meta.enabled && !out.contains(item.meta.id) {
            out.append(item.meta.id)
        }
        return out
    }

    private func applyLxSources(
        storage: StorageService,
        items: [BackupLxSourceItem],
        bundle: BackupBundle,
        mode: BackupImportMode
    ) throws -> [String] {
        let validItems = items.filter { !$0.script.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        let incomingActiveRaw = deriveBundleActiveIds(items: items, bundle: bundle)

        switch mode {
        case .replace:
            var usedIds = Set<String>()
            var idMap: [String: String] = [:]
            var metas: [LxSourceMeta] = []
            var scripts: [String: String] = [:]

            for item in validItems {
                let candidateId: String
                if let validId = try? StorageService.validateLxSourceId(item.meta.id), !usedIds.contains(validId) {
                    candidateId = validId
                } else {
                    candidateId = UUID().uuidString
                }
                usedIds.insert(candidateId)
                idMap[item.meta.id] = candidateId

                var meta = item.meta
                meta.id = candidateId
                if meta.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    meta.name = "未命名音源"
                }
                metas.append(meta)
                scripts[candidateId] = item.script
            }

            var finalActive: [String] = []
            for rawId in incomingActiveRaw {
                if let mapped = idMap[rawId], !finalActive.contains(mapped) {
                    finalActive.append(mapped)
                }
            }
            for i in metas.indices {
                metas[i].enabled = finalActive.contains(metas[i].id)
            }

            try storage.replaceLxSources(metas, scripts: scripts)
            return finalActive

        case .merge:
            var existing = storage.listLxSources()
            var scripts: [String: String] = [:]
            for m in existing {
                if let s = try? storage.getLxScript(id: m.id) {
                    scripts[m.id] = s
                }
            }

            var usedIds = Set(existing.map(\.id))
            var idMap: [String: String] = [:]

            for item in validItems {
                let normIncoming = item.script.trimmingCharacters(in: .whitespacesAndNewlines)

                // 1. Match by existing ID
                if let validItemId = try? StorageService.validateLxSourceId(item.meta.id),
                   let idx = existing.firstIndex(where: { $0.id == validItemId }) {
                    let targetId = existing[idx].id
                    let changed = scripts[targetId]?.trimmingCharacters(in: .whitespacesAndNewlines) != normIncoming
                    if changed {
                        scripts[targetId] = item.script
                        if !item.meta.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            existing[idx].name = item.meta.name
                        }
                        existing[idx].version = item.meta.version
                        existing[idx].author = item.meta.author
                        existing[idx].description = item.meta.description
                        existing[idx].homepage = item.meta.homepage
                        existing[idx].originUrl = item.meta.originUrl
                    }
                    idMap[item.meta.id] = targetId
                    continue
                }

                // 2. Match by identical script body (map active state/order to existing local ID; never inject phantom ID)
                if let (matchedId, _) = scripts.first(where: {
                    $0.value.trimmingCharacters(in: .whitespacesAndNewlines) == normIncoming
                }) {
                    idMap[item.meta.id] = matchedId
                    continue
                }

                // 3. New source with sanitized/unique ID
                let finalId: String
                if let validId = try? StorageService.validateLxSourceId(item.meta.id), !usedIds.contains(validId) {
                    finalId = validId
                } else {
                    finalId = UUID().uuidString
                }
                usedIds.insert(finalId)
                idMap[item.meta.id] = finalId

                var meta = item.meta
                meta.id = finalId
                if meta.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    meta.name = "未命名音源"
                }
                existing.append(meta)
                scripts[finalId] = item.script
            }

            var finalActive = storage.getSettings().effectiveLxSourceIds.filter { usedIds.contains($0) }
            for rawId in incomingActiveRaw {
                if let mapped = idMap[rawId], !finalActive.contains(mapped) {
                    finalActive.append(mapped)
                }
            }
            for i in existing.indices {
                existing[i].enabled = finalActive.contains(existing[i].id)
            }

            try storage.replaceLxSources(existing, scripts: scripts)
            return finalActive
        }
    }

    private func dedupTracks(_ tracks: [Track]) -> [Track] {
        var seen = Set<String>()
        return tracks.filter { seen.insert($0.key).inserted }
    }

    private func applyPlaylists(target: inout [UserPlaylist], incoming: [UserPlaylist], mode: BackupImportMode, syncPinned: Bool) {
        switch mode {
        case .replace:
            let localPinnedIds = Set(target.filter { $0.pinned && !$0.id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }.map(\.id))
            let localPinnedNames = Set(target.filter { $0.pinned && !$0.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }.map { $0.name.trimmingCharacters(in: .whitespacesAndNewlines) })
            var seenIds = Set<String>()
            target = incoming.map { pl in
                var copy = pl
                if copy.id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !seenIds.insert(copy.id).inserted {
                    copy.id = UUID().uuidString
                    seenIds.insert(copy.id)
                }
                if !syncPinned {
                    let trimmedName = copy.name.trimmingCharacters(in: .whitespacesAndNewlines)
                    copy.pinned = localPinnedIds.contains(copy.id) || localPinnedNames.contains(trimmedName)
                }
                copy.tracks = dedupTracks(copy.tracks)
                return copy
            }
        case .merge:
            var usedIds = Set(target.map(\.id))
            for pl in incoming {
                let trimmedName = pl.name.trimmingCharacters(in: .whitespacesAndNewlines)
                let matchIdx = target.firstIndex(where: { !$0.id.isEmpty && $0.id == pl.id })
                    ?? (trimmedName.isEmpty ? nil : target.firstIndex(where: {
                        $0.name.trimmingCharacters(in: .whitespacesAndNewlines) == trimmedName
                    }))

                if let idx = matchIdx {
                    var seen = Set(target[idx].tracks.map(\.key))
                    for t in pl.tracks where seen.insert(t.key).inserted {
                        target[idx].tracks.append(t)
                    }
                    if syncPinned && pl.pinned && !target[idx].pinned {
                        target[idx].pinned = true
                    }
                } else {
                    var created = pl
                    if created.id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !usedIds.insert(created.id).inserted {
                        created.id = UUID().uuidString
                        usedIds.insert(created.id)
                    }
                    if !syncPinned {
                        created.pinned = false
                    }
                    created.tracks = dedupTracks(created.tracks)
                    target.append(created)
                }
            }
        }
    }

    private func applyQuickPlaylists(
        target: inout [UserPlaylist],
        incoming: [UserPlaylist],
        mode: BackupImportMode,
        playlistsAlreadyReplaced: Bool
    ) {
        if mode == .replace && !playlistsAlreadyReplaced {
            for i in target.indices {
                target[i].pinned = false
            }
        }
        var usedIds = Set(target.map(\.id))
        for pl in incoming {
            let trimmedName = pl.name.trimmingCharacters(in: .whitespacesAndNewlines)
            let matchIdx = target.firstIndex(where: { !$0.id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && $0.id == pl.id })
                ?? (trimmedName.isEmpty ? nil : target.firstIndex(where: {
                    $0.name.trimmingCharacters(in: .whitespacesAndNewlines) == trimmedName
                }))

            if let idx = matchIdx {
                target[idx].pinned = true
                var seen = Set(target[idx].tracks.map(\.key))
                for t in pl.tracks where seen.insert(t.key).inserted {
                    target[idx].tracks.append(t)
                }
            } else {
                var created = pl
                if created.id.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !usedIds.insert(created.id).inserted {
                    created.id = UUID().uuidString
                    usedIds.insert(created.id)
                }
                created.pinned = true
                created.tracks = dedupTracks(created.tracks)
                target.append(created)
            }
        }
    }

    // MARK: - WebDAV

    private func authHeader(_ cfg: WebDavConfig) throws -> String {
        let user = cfg.username.trimmingCharacters(in: .whitespacesAndNewlines)
        let pass = cfg.password.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !user.isEmpty, !pass.isEmpty else {
            throw MusicSourceError.invalidResponse("请填写 WebDAV 用户名与应用专用密码")
        }
        let creds = Data("\(user):\(pass)".utf8).base64EncodedString()
        return "Basic \(creds)"
    }

    private func normalizeUrls(_ cfg: WebDavConfig) throws -> (base: String, parents: [String], fileUrl: String) {
        let base = cfg.url.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard base.hasPrefix("http://") || base.hasPrefix("https://") else {
            throw MusicSourceError.invalidResponse("WebDAV 地址必须以 http:// 或 https:// 开头")
        }
        let segments = cfg.remotePath.replacingOccurrences(of: "\\", with: "/")
            .split(separator: "/")
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
        let finalSegs = segments.isEmpty ? ["Aria", "aria-backup.json"] : segments
        if finalSegs.contains(".") || finalSegs.contains("..") {
            throw MusicSourceError.invalidResponse("远程文件路径不能包含 . 或 ..")
        }
        let encoded = finalSegs.map { MusicHTTP.urlEncode($0) }
        var parents: [String] = []
        if encoded.count > 1 {
            var acc = base
            for seg in encoded.dropLast() {
                acc += "/\(seg)"
                parents.append("\(acc)/")
            }
        }
        return (base, parents, "\(base)/\(encoded.joined(separator: "/"))")
    }

    func testWebDAV(config: WebDavConfig) async throws -> WebDavTestResult {
        let auth = try authHeader(config)
        let (base, _, fileUrl) = try normalizeUrls(config)
        let propBody = Data(#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/></d:prop></d:propfind>"#.utf8)
        let (_, http) = try await MusicHTTP.fetchData(
            url: "\(base)/",
            method: "PROPFIND",
            headers: ["Authorization": auth, "Depth": "0", "Content-Type": "application/xml; charset=utf-8"],
            body: propBody,
            timeout: 15
        )
        guard (200..<300).contains(http.statusCode) else {
            throw MusicSourceError.httpError(http.statusCode, "WebDAV 认证或连接失败")
        }
        var exists = false
        var remoteBytes: UInt64? = nil
        if let (fData, fHttp) = try? await MusicHTTP.fetchData(
            url: fileUrl,
            method: "PROPFIND",
            headers: ["Authorization": auth, "Depth": "0", "Content-Type": "application/xml; charset=utf-8"],
            body: propBody,
            timeout: 10
        ), (200..<300).contains(fHttp.statusCode) {
            exists = true
            if let xml = String(data: fData, encoding: .utf8) {
                remoteBytes = Self.extractXmlContentLength(xml)
            }
        }
        return WebDavTestResult(
            ok: true,
            message: exists ? "连接成功，云端已存在备份文件" : "连接成功，上传时将自动创建备份文件",
            remoteExists: exists,
            remoteBytes: remoteBytes
        )
    }

    static func extractXmlContentLength(_ xml: String) -> UInt64? {
        let pattern = #"(?i)<(?:[a-z0-9_-]+:)?getcontentlength\b[^>]*>\s*(\d+)\s*</(?:[a-z0-9_-]+:)?getcontentlength>"#
        guard let regex = try? NSRegularExpression(pattern: pattern),
              let match = regex.firstMatch(in: xml, range: NSRange(xml.startIndex..., in: xml)),
              match.numberOfRanges > 1,
              let range = Range(match.range(at: 1), in: xml) else {
            return nil
        }
        return UInt64(xml[range])
    }

    func uploadWebDAV(storage: StorageService, config: WebDavConfig, scopes: BackupScopeSelection, includeCredentials: Bool) async throws -> UInt64 {
        let auth = try authHeader(config)
        let (_, parents, fileUrl) = try normalizeUrls(config)
        let bundle = buildBundle(storage: storage, scopes: scopes, includeCredentials: includeCredentials)
        let payload = try encoder.encode(bundle)

        for dirUrl in parents {
            let (_, http) = try await MusicHTTP.fetchData(url: dirUrl, method: "MKCOL", headers: ["Authorization": auth], timeout: 15)
            if !((200..<300).contains(http.statusCode) || [405, 301, 302].contains(http.statusCode)) {
                throw MusicSourceError.httpError(http.statusCode, "创建 WebDAV 目录失败")
            }
        }
        let (_, putHttp) = try await MusicHTTP.fetchData(
            url: fileUrl,
            method: "PUT",
            headers: ["Authorization": auth, "Content-Type": "application/json; charset=utf-8"],
            body: payload,
            timeout: 30
        )
        guard (200..<300).contains(putHttp.statusCode) else {
            throw MusicSourceError.httpError(putHttp.statusCode, "上传备份失败")
        }
        let ts = UInt64(Date().timeIntervalSince1970)
        _ = try storage.updateLibrary { lib in
            lib.settings.webdavUrl = config.url
            lib.settings.webdavUsername = config.username
            lib.settings.webdavPassword = config.password
            lib.settings.webdavRemotePath = config.remotePath
            lib.settings.webdavLastSyncAt = ts
        }
        return ts
    }

    private func fetchWebDAVBundle(config: WebDavConfig) async throws -> BackupBundle {
        let auth = try authHeader(config)
        let (_, _, fileUrl) = try normalizeUrls(config)
        let (data, http) = try await MusicHTTP.fetchData(url: fileUrl, method: "GET", headers: ["Authorization": auth], timeout: 30)
        guard (200..<300).contains(http.statusCode) else {
            throw MusicSourceError.httpError(http.statusCode, "拉取云端备份失败")
        }
        let raw = String(data: data, encoding: .utf8) ?? ""
        return try parseBundle(raw)
    }

    func inspectWebDAV(config: WebDavConfig) async throws -> BackupInspectResult {
        let bundle = try await fetchWebDAVBundle(config: config)
        return inspectBundle(bundle)
    }

    func downloadWebDAV(storage: StorageService, config: WebDavConfig, scopes: BackupScopeSelection, mode: BackupImportMode, preserveCredentials: Bool) async throws -> UInt64 {
        let bundle = try await fetchWebDAVBundle(config: config)
        try applyBundle(storage: storage, bundle: bundle, scopes: scopes, mode: mode, preserveCredentials: preserveCredentials)
        let ts = UInt64(Date().timeIntervalSince1970)
        _ = try storage.updateLibrary { lib in
            lib.settings.webdavUrl = config.url
            lib.settings.webdavUsername = config.username
            lib.settings.webdavPassword = config.password
            lib.settings.webdavRemotePath = config.remotePath
            lib.settings.webdavLastSyncAt = ts
        }
        return ts
    }
}
