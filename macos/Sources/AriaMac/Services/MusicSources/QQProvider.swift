import Foundation

struct QQProvider: MusicProvider {
    let id = "tx"

    private func musicu(_ payload: [String: Any]) async throws -> [String: Any] {
        let body = try JSONSerialization.data(withJSONObject: payload)
        return try await MusicHTTP.fetchJSON(
            url: "https://u.y.qq.com/cgi-bin/musicu.fcg",
            method: "POST",
            headers: [
                "Referer": "https://y.qq.com/",
                "Content-Type": "application/json",
            ],
            body: body,
            timeout: 7
        )
    }

    func search(keyword: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let url = "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?p=\(page)&n=\(limit)&w=\(MusicHTTP.urlEncode(keyword))&format=json&inCharset=utf8&outCharset=utf-8&t=0"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["Referer": "https://y.qq.com/"])
        let songObj = (data["data"] as? [String: Any])?["song"] as? [String: Any] ?? [:]
        let total = UInt32(jsonUInt64Value(songObj["totalnum"]) ?? 0)
        var tracks: [Track] = []
        for item in (songObj["list"] as? [[String: Any]] ?? []) {
            if let t = Self.parseTrack(item) { tracks.append(t) }
            for sub in (item["grp"] as? [[String: Any]] ?? []) {
                if tracks.count >= Int(limit) { break }
                if let st = Self.parseTrack(sub), !tracks.contains(where: { $0.id == st.id }) {
                    tracks.append(st)
                }
            }
            if tracks.count >= Int(limit) { break }
        }
        return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "tx")
    }

    func getCharts() async throws -> [ChartInfo] {
        let url = "https://c.y.qq.com/v8/fcg-bin/fcg_myqq_toplist.fcg?g_tk=1928093487&inCharset=utf-8&outCharset=utf-8&notice=0&format=json&uin=0&needNewCode=1&platform=h5"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["Referer": "https://y.qq.com/"])
        let topList = (data["data"] as? [String: Any])?["topList"] as? [[String: Any]] ?? []
        return topList.prefix(24).compactMap { item in
            guard let id = jsonStringValue(item["id"]),
                  let rawTitle = item["topTitle"] as? String else { return nil }
            let cover = (item["picUrl"] as? String)?.replacingOccurrences(of: "http://", with: "https://")
            return ChartInfo(id: id, source: "tx", name: cleanMusicText(rawTitle), description: "", coverUrl: cover, updateFreq: "")
        }
    }

    func getChartTracks(chartId: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let parts = chartId.split(separator: ":", maxSplits: 1)
        let idStr = String(parts.first ?? "")
        let period = parts.count > 1 ? String(parts[1]) : ""
        guard let topId = UInt64(idStr) else {
            throw MusicSourceError.invalidResponse("无效 QQ 榜单 ID: \(chartId)")
        }
        let offset = (max(page, 1) - 1) * limit

        let v8Url = "https://c.y.qq.com/v8/fcg-bin/fcg_v8_toplist_cp.fcg?tpl=3&page=detail&topid=\(topId)&type=top&song_begin=\(offset)&song_num=\(limit)&g_tk=5381&loginUin=0&hostUin=0&format=json&inCharset=utf8&outCharset=utf-8&notice=0&platform=yqq&needNewCode=0"
        if let v8Data = try? await MusicHTTP.fetchJSON(url: v8Url, headers: ["Referer": "https://y.qq.com/"]),
           let songlist = v8Data["songlist"] as? [[String: Any]] {
            let tracks = songlist.compactMap { ($0["data"] as? [String: Any]).flatMap(Self.parseTrack) }
            if !tracks.isEmpty {
                let total = UInt32(jsonUInt64Value(v8Data["total_song_num"]) ?? UInt64(tracks.count))
                return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "tx")
            }
        }

        let payload: [String: Any] = [
            "comm": ["ct": 24, "cv": 0],
            "toplist": [
                "module": "musicToplist.ToplistInfoServer",
                "method": "GetDetail",
                "param": ["topid": topId, "offset": offset, "num": limit, "period": period]
            ]
        ]
        let data = try await musicu(payload)
        let detail = (data["toplist"] as? [String: Any])?["data"] as? [String: Any] ?? [:]
        let total = UInt32(jsonUInt64Value((detail["data"] as? [String: Any])?["totalNum"]) ?? 0)
        let tracks = (detail["songInfoList"] as? [[String: Any]] ?? []).compactMap(Self.parseTrack)
        return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "tx")
    }

    func getHotPlaylists(page: UInt32, limit: UInt32) async throws -> [PlaylistSummary] {
        let payload: [String: Any] = [
            "comm": ["ct": 24, "cv": 0],
            "playlist": [
                "module": "playlist.HotRecommendServer",
                "method": "get_hot_recommend",
                "param": ["async": 1, "cmd": 2, "page": page, "page_size": limit]
            ]
        ]
        let data = try await musicu(payload)
        let vHot = ((data["playlist"] as? [String: Any])?["data"] as? [String: Any])?["v_hot"] as? [[String: Any]] ?? []
        return vHot.prefix(Int(limit)).compactMap { item in
            guard let id = jsonStringValue(item["content_id"]),
                  let rawTitle = item["title"] as? String else { return nil }
            return PlaylistSummary(
                id: id,
                source: "tx",
                name: cleanMusicText(rawTitle),
                creator: item["username"] as? String ?? "QQ Music",
                coverUrl: item["cover"] as? String,
                playCount: jsonUInt64Value(item["listen_num"]) ?? 0,
                trackCount: 0
            )
        }
    }

    func getPlaylistTracks(playlistId: String) async throws -> PlaylistDetail {
        guard let disstid = UInt64(playlistId) else {
            throw MusicSourceError.invalidResponse("无效 QQ 歌单 ID: \(playlistId)")
        }
        let payload: [String: Any] = [
            "comm": ["ct": 24, "cv": 0],
            "req_0": [
                "module": "music.srfDissInfo.aiDissInfo",
                "method": "uniform_get_Dissinfo",
                "param": ["disstid": disstid, "enc_host_uin": "", "tag": 1, "userinfo": 1, "song_begin": 0, "song_num": 100]
            ]
        ]
        let data = try await musicu(payload)
        let info = (data["req_0"] as? [String: Any])?["data"] as? [String: Any] ?? [:]
        let dir = info["dirinfo"] as? [String: Any] ?? [:]
        let tracks = (info["songlist"] as? [[String: Any]] ?? []).compactMap(Self.parseTrack)
        let creator = (dir["creator"] as? [String: Any])?["nick"] as? String ?? "QQ Music"
        let summary = PlaylistSummary(
            id: playlistId,
            source: "tx",
            name: (dir["title"] as? String).map(cleanMusicText) ?? "QQ Playlist",
            creator: creator,
            coverUrl: dir["picurl"] as? String,
            playCount: jsonUInt64Value(dir["listennum"]) ?? 0,
            trackCount: UInt32(tracks.count)
        )
        return PlaylistDetail(summary: summary, tracks: tracks)
    }

    func getUrl(track: Track, quality: String) async throws -> ResolvedUrl {
        let extra = track.extra.objectValue
        let songmid = extra?["songmid"]?.stringValue.flatMap { $0.isEmpty ? nil : $0 } ?? track.id
        let mediaMid = extra?["mediaMid"]?.stringValue.flatMap { $0.isEmpty ? nil : $0 }
            ?? extra?["strMediaMid"]?.stringValue.flatMap { $0.isEmpty ? nil : $0 }
            ?? songmid

        let tiers: [(String, String, String)]
        switch quality.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "flac", "flac24bit":
            tiers = [("F000", "flac", "flac"), ("M800", "mp3", "320k"), ("M500", "mp3", "128k"), ("C400", "m4a", "128k")]
        case "320k":
            tiers = [("M800", "mp3", "320k"), ("M500", "mp3", "128k"), ("C400", "m4a", "128k")]
        default:
            tiers = [("M500", "mp3", "128k"), ("C400", "m4a", "128k")]
        }

        let filenames = tiers.map { "\($0.0)\(mediaMid).\($0.1)" }
        let songmids = Array(repeating: songmid, count: tiers.count)
        let songtypes = Array(repeating: 0, count: tiers.count)

        let payload: [String: Any] = [
            "req_0": [
                "module": "vkey.GetVkeyServer",
                "method": "CgiGetVkey",
                "param": [
                    "guid": "10000",
                    "songmid": songmids,
                    "songtype": songtypes,
                    "uin": "0",
                    "loginflag": 1,
                    "platform": "20",
                    "filename": filenames,
                ]
            ],
            "comm": ["uin": 0, "format": "json", "ct": 24, "cv": 0]
        ]
        let data = try await musicu(payload)
        let reqData = (data["req_0"] as? [String: Any])?["data"] as? [String: Any] ?? [:]
        let sip = (reqData["sip"] as? [String])?.first(where: { !$0.isEmpty }) ?? "https://ws.stream.qqmusic.qq.com/"
        let midurlinfo = reqData["midurlinfo"] as? [[String: Any]] ?? []

        for (idx, item) in midurlinfo.enumerated() {
            if let purl = (item["purl"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !purl.isEmpty {
                let fullUrl = (purl.hasPrefix("http://") || purl.hasPrefix("https://")) ? purl : "\(sip)\(purl)"
                let q = idx < tiers.count ? tiers[idx].2 : "128k"
                return ResolvedUrl(url: fullUrl, quality: q, headers: ["Referer": "https://y.qq.com/"])
            }
        }
        throw MusicSourceError.unavailable("QQ音乐未返回有效播放地址")
    }

    func getLyric(track: Track) async throws -> LyricData {
        let songmid = track.extra.objectValue?["songmid"]?.stringValue ?? track.id
        func decodeB64(_ obj: [String: Any], _ key: String) -> String? {
            guard let raw = (obj[key] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !raw.isEmpty,
                  let data = Data(base64Encoded: raw),
                  let str = String(data: data, encoding: .utf8) else { return nil }
            let cleaned = cleanMusicText(str)
            return cleaned.isEmpty ? nil : cleaned
        }

        let payload: [String: Any] = [
            "comm": ["ct": 24, "cv": 0],
            "lyric": [
                "module": "music.musichallSong.PlayLyricInfo",
                "method": "GetPlayLyricInfo",
                "param": ["songMID": songmid, "trans": 1, "roma": 1]
            ]
        ]
        if let mu = try? await musicu(payload),
           let ldata = (mu["lyric"] as? [String: Any])?["data"] as? [String: Any],
           let lyric = decodeB64(ldata, "lyric"), !lyric.isEmpty {
            return LyricData(lyric: lyric, tlyric: decodeB64(ldata, "trans"), rlyric: decodeB64(ldata, "roma"))
        }

        let url = "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid=\(MusicHTTP.urlEncode(songmid))&format=json&nobase64=0"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["Referer": "https://y.qq.com/"])
        return LyricData(lyric: decodeB64(data, "lyric") ?? "", tlyric: decodeB64(data, "trans"), rlyric: nil)
    }

    static func parseTrack(_ item: [String: Any]) -> Track? {
        guard let songmid = ((item["mid"] as? String) ?? (item["songmid"] as? String))?
            .trimmingCharacters(in: .whitespacesAndNewlines), !songmid.isEmpty else { return nil }
        let songId = jsonStringValue(item["id"]) ?? jsonStringValue(item["songid"]) ?? songmid
        guard let rawName = (item["name"] as? String) ?? (item["title"] as? String) ?? (item["songname"] as? String) else { return nil }
        let name = cleanMusicText(rawName)
        guard !name.isEmpty else { return nil }

        let singers = (item["singer"] as? [[String: Any]] ?? []).compactMap { ($0["name"] as? String).map(cleanMusicText) }.filter { !$0.isEmpty }
        let artist = singers.isEmpty ? "Unknown Artist" : singers.joined(separator: " / ")

        let albumObj = item["album"] as? [String: Any]
        let album = ((albumObj?["name"] as? String) ?? (item["albumname"] as? String)).map(cleanMusicText) ?? ""
        let albumMid = (albumObj?["mid"] as? String) ?? (item["albummid"] as? String) ?? ""
        let coverUrl = albumMid.isEmpty ? nil : "https://y.gtimg.cn/music/photo_new/T002R500x500M000\(albumMid).jpg"
        let durationSecs = jsonUInt64Value(item["interval"]) ?? 0

        let file = item["file"] as? [String: Any]
        let mediaMid = ((file?["media_mid"] as? String) ?? (item["media_mid"] as? String) ?? (item["strMediaMid"] as? String))?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let finalMediaMid = (mediaMid?.isEmpty == false) ? mediaMid! : songmid

        let size128 = jsonUInt64Value(file?["size_128mp3"]) ?? jsonUInt64Value(item["size128"]) ?? 0
        let size320 = jsonUInt64Value(file?["size_320mp3"]) ?? jsonUInt64Value(item["size320"]) ?? 0
        let sizeFlac = jsonUInt64Value(file?["size_flac"]) ?? jsonUInt64Value(item["sizeflac"]) ?? 0

        var qualities = ["128k"]
        if size320 > 0 { qualities.append("320k") }
        if sizeFlac > 0 { qualities.append("flac") }

        return Track(
            id: songmid,
            source: "tx",
            name: name,
            artist: artist,
            album: album,
            durationMs: durationSecs * 1000,
            coverUrl: coverUrl,
            qualities: qualities,
            extra: .object([
                "songId": .string(songId),
                "songmid": .string(songmid),
                "mediaMid": .string(finalMediaMid),
                "strMediaMid": .string(finalMediaMid),
                "albumMid": .string(albumMid),
                "albumId": .string(albumMid),
                "size128": .int(Int64(size128)),
                "size320": .int(Int64(size320)),
                "sizeFlac": .int(Int64(sizeFlac)),
            ])
        )
    }
}
