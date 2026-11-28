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
            playlistsOut = lib.playlists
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
            appVersion: "1.2.0",
            scopes: scopeNames,
            lxSources: lxItems,
            activeLxSourceIds: bundleActiveIds,
            settings: settingsOut,
            playlists: playlistsOut,
            favorites: favoritesOut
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
        var restoredActive: [String]? = nil
        if scopes.sources, let items = bundle.lxSources {
            if mode == .replace {
                var metas: [LxSourceMeta] = []
                var scripts: [String: String] = [:]
                for item in items where !item.script.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    metas.append(item.meta)
                    scripts[item.meta.id] = item.script
                }
                try storage.replaceLxSources(metas, scripts: scripts)
                restoredActive = bundle.activeLxSourceIds ?? metas.filter(\.enabled).map(\.id)
            } else {
                var existing = storage.listLxSources()
                var scripts: [String: String] = [:]
                for m in existing {
                    if let s = try? storage.getLxScript(id: m.id) { scripts[m.id] = s }
                }
                var active = storage.getSettings().effectiveLxSourceIds
                for item in items where !item.script.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    if let idx = existing.firstIndex(where: { $0.id == item.meta.id }) {
                        existing[idx] = item.meta
                        scripts[item.meta.id] = item.script
                    } else if !scripts.values.contains(where: { $0.trimmingCharacters(in: .whitespacesAndNewlines) == item.script.trimmingCharacters(in: .whitespacesAndNewlines) }) {
                        existing.append(item.meta)
                        scripts[item.meta.id] = item.script
                    }
                    if item.meta.enabled && !active.contains(item.meta.id) { active.append(item.meta.id) }
                }
                try storage.replaceLxSources(existing, scripts: scripts)
                restoredActive = active
            }
        }

        _ = try storage.updateLibrary { lib in
            if scopes.settings, var next = bundle.settings {
                let prev = lib.settings
                if next.downloadDir.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    next.downloadDir = prev.downloadDir
                }
                if preserveCredentials || (next.webdavUsername.isEmpty && next.webdavPassword.isEmpty) {
                    if !prev.webdavUrl.isEmpty { next.webdavUrl = prev.webdavUrl }
                    next.webdavUsername = prev.webdavUsername
                    next.webdavPassword = prev.webdavPassword
                    if !prev.webdavRemotePath.isEmpty { next.webdavRemotePath = prev.webdavRemotePath }
                    next.webdavLastSyncAt = prev.webdavLastSyncAt
                }
                lib.settings = next
            }
            if let active = restoredActive {
                lib.settings.activeLxSourceIds = active
                lib.settings.activeLxSourceId = active.first
            }
            if scopes.playlists, let incoming = bundle.playlists {
                if mode == .replace {
                    lib.playlists = incoming
                } else {
                    for pl in incoming {
                        if let idx = lib.playlists.firstIndex(where: { $0.id == pl.id || $0.name == pl.name }) {
                            var seen = Set(lib.playlists[idx].tracks.map(\.key))
                            for t in pl.tracks where seen.insert(t.key).inserted {
                                lib.playlists[idx].tracks.append(t)
                            }
                        } else {
                            lib.playlists.append(pl)
                        }
                    }
                }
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
        if let (_, fHttp) = try? await MusicHTTP.fetchData(
            url: fileUrl,
            method: "PROPFIND",
            headers: ["Authorization": auth, "Depth": "0", "Content-Type": "application/xml; charset=utf-8"],
            body: propBody,
            timeout: 10
        ), (200..<300).contains(fHttp.statusCode) {
            exists = true
        }
        return WebDavTestResult(
            ok: true,
            message: exists ? "连接成功，云端已存在备份文件" : "连接成功，上传时将自动创建备份文件",
            remoteExists: exists,
            remoteBytes: nil
        )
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

    func downloadWebDAV(storage: StorageService, config: WebDavConfig, scopes: BackupScopeSelection, mode: BackupImportMode, preserveCredentials: Bool) async throws -> UInt64 {
        let auth = try authHeader(config)
        let (_, _, fileUrl) = try normalizeUrls(config)
        let (data, http) = try await MusicHTTP.fetchData(url: fileUrl, method: "GET", headers: ["Authorization": auth], timeout: 30)
        guard (200..<300).contains(http.statusCode) else {
            throw MusicSourceError.httpError(http.statusCode, "拉取云端备份失败")
        }
        let raw = String(data: data, encoding: .utf8) ?? ""
        let bundle = try parseBundle(raw)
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
