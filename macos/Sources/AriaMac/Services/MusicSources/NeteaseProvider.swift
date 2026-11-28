import Foundation

struct NeteaseProvider: MusicProvider {
    let id = "wy"
    private let minFullSongBytes: UInt64 = 650_000

    private var defaultHeaders: [String: String] {
        [
            "Referer": "https://music.163.com/",
            "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        ]
    }

    func search(keyword: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let offset = (max(page, 1) - 1) * limit
        let url = "https://music.163.com/api/cloudsearch/pc?s=\(MusicHTTP.urlEncode(keyword))&type=1&offset=\(offset)&limit=\(limit)"
        let data = try await MusicHTTP.fetchJSON(url: url, method: "POST", headers: defaultHeaders)
        let result = data["result"] as? [String: Any] ?? [:]
        let total = UInt32(jsonUInt64Value(result["songCount"]) ?? 0)
        let songs = result["songs"] as? [[String: Any]] ?? []
        return SearchResult(
            tracks: songs.compactMap(Self.parseTrack),
            total: total,
            page: page,
            limit: limit,
            source: "wy"
        )
    }

    func getCharts() async throws -> [ChartInfo] {
        let data = try await MusicHTTP.fetchJSON(url: "https://music.163.com/api/toplist", headers: defaultHeaders)
        let list = data["list"] as? [[String: Any]] ?? []
        return list.prefix(24).compactMap { item in
            guard let id = jsonStringValue(item["id"]),
                  let rawName = item["name"] as? String else { return nil }
            return ChartInfo(
                id: id,
                source: "wy",
                name: cleanMusicText(rawName),
                description: item["description"] as? String ?? "",
                coverUrl: (item["coverImgUrl"] as? String).map(Self.toHttps),
                updateFreq: item["updateFrequency"] as? String ?? ""
            )
        }
    }

    func getChartTracks(chartId: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let detail = try await getPlaylistTracks(playlistId: chartId)
        let offset = Int((max(page, 1) - 1) * limit)
        let end = min(offset + Int(limit), detail.tracks.count)
        let sliced = offset < detail.tracks.count ? Array(detail.tracks[offset..<end]) : []
        return SearchResult(tracks: sliced, total: UInt32(detail.tracks.count), page: page, limit: limit, source: "wy")
    }

    func getHotPlaylists(page: UInt32, limit: UInt32) async throws -> [PlaylistSummary] {
        let offset = (max(page, 1) - 1) * limit
        let url = "https://music.163.com/api/playlist/list?cat=\(MusicHTTP.urlEncode("全部"))&order=hot&offset=\(offset)&limit=\(limit)"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: defaultHeaders)
        let playlists = data["playlists"] as? [[String: Any]] ?? []
        return playlists.compactMap { item in
            guard let id = jsonStringValue(item["id"]),
                  let rawName = item["name"] as? String else { return nil }
            let creator = (item["creator"] as? [String: Any])?["nickname"] as? String ?? "NetEase"
            return PlaylistSummary(
                id: id,
                source: "wy",
                name: cleanMusicText(rawName),
                creator: creator,
                coverUrl: (item["coverImgUrl"] as? String).map(Self.toHttps),
                playCount: jsonUInt64Value(item["playCount"]) ?? 0,
                trackCount: UInt32(jsonUInt64Value(item["trackCount"]) ?? 0)
            )
        }
    }

    func getPlaylistTracks(playlistId: String) async throws -> PlaylistDetail {
        let url = "https://music.163.com/api/v6/playlist/detail?id=\(MusicHTTP.urlEncode(playlistId))&n=100&s=0"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: defaultHeaders)
        guard let pl = data["playlist"] as? [String: Any] else {
            throw MusicSourceError.invalidResponse("网易云歌单数据缺失")
        }
        let creator = (pl["creator"] as? [String: Any])?["nickname"] as? String ?? "NetEase"
        let summary = PlaylistSummary(
            id: jsonStringValue(pl["id"]) ?? playlistId,
            source: "wy",
            name: (pl["name"] as? String).map(cleanMusicText) ?? "Playlist",
            creator: creator,
            coverUrl: (pl["coverImgUrl"] as? String).map(Self.toHttps),
            playCount: jsonUInt64Value(pl["playCount"]) ?? 0,
            trackCount: UInt32(jsonUInt64Value(pl["trackCount"]) ?? 0)
        )

        var tracks = (pl["tracks"] as? [[String: Any]] ?? []).compactMap(Self.parseTrack)
        let trackIds = (pl["trackIds"] as? [[String: Any]] ?? []).prefix(50).compactMap { jsonUInt64Value($0["id"]) }
        if trackIds.count > tracks.count {
            if let full = try? await fetchSongsByIds(trackIds), !full.isEmpty {
                tracks = full
            }
        }
        return PlaylistDetail(summary: summary, tracks: tracks)
    }

    private func fetchSongsByIds(_ ids: [UInt64]) async throws -> [Track] {
        guard !ids.isEmpty else { return [] }
        let cArr = ids.map { ["id": $0] }
        let cData = try JSONSerialization.data(withJSONObject: cArr)
        let cJson = String(data: cData, encoding: .utf8) ?? "[]"
        let url = "https://music.163.com/api/v3/song/detail?c=\(MusicHTTP.urlEncode(cJson))"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: defaultHeaders)
        let songs = data["songs"] as? [[String: Any]] ?? []
        return songs.compactMap(Self.parseTrack)
    }

    func getUrl(track: Track, quality: String) async throws -> ResolvedUrl {
        let (gdBr, wyBr, normQ) = Self.mapQuality(quality)
        let isLong = track.durationMs == 0 || track.durationMs > 60_000
        let headers = ["Referer": "https://music.163.com/"]

        let brCandidates: [UInt32] = gdBr == 999 ? [999, 320, 128] : (gdBr == 320 ? [320, 128] : [128])
        for br in brCandidates {
            let gdUrl = "https://music-api.gdstudio.xyz/api.php?types=url&source=netease&id=\(MusicHTTP.urlEncode(track.id))&br=\(br)"
            if let data = try? await MusicHTTP.fetchJSON(url: gdUrl, timeout: 7) {
                let size = jsonUInt64Value(data["size"]) ?? 0
                if isLong && size > 0 && size < minFullSongBytes { continue }
                if let u = (data["url"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !u.isEmpty {
                    let actualBr = jsonUInt64Value(data["br"]) ?? UInt64(br)
                    let actualQ = (actualBr >= 900 || u.contains(".flac")) ? "flac" : (actualBr <= 160 ? "128k" : "320k")
                    return ResolvedUrl(url: u, quality: actualQ, headers: headers)
                }
            }
        }

        let apiUrl = "https://music.163.com/api/song/enhance/player/url?ids=[\(MusicHTTP.urlEncode(track.id))]&br=\(wyBr)"
        if let data = try? await MusicHTTP.fetchJSON(url: apiUrl, headers: defaultHeaders),
           let arr = data["data"] as? [[String: Any]], let item = arr.first {
            let isTrial = item["freeTrialInfo"] != nil && !(item["freeTrialInfo"] is NSNull)
            let size = jsonUInt64Value(item["size"]) ?? 0
            let tooSmall = isLong && size > 0 && size < minFullSongBytes
            if !isTrial && !tooSmall,
               let u = (item["url"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !u.isEmpty {
                return ResolvedUrl(url: u, quality: normQ, headers: headers)
            }
        }

        let fee = track.extra.objectValue?["fee"]?.uint64Value ?? 0
        if fee != 1 && fee != 4 {
            let outer = "https://music.163.com/song/media/outer/url?id=\(track.id).mp3"
            if let (_, http) = try? await MusicHTTP.fetchData(url: outer, method: "HEAD", headers: defaultHeaders, timeout: 6) {
                let finalUrl = http.url?.absoluteString ?? outer
                let len = http.value(forHTTPHeaderField: "Content-Length").flatMap(UInt64.init) ?? 0
                let sizeOk = !isLong || len == 0 || len >= minFullSongBytes
                if (200..<400).contains(http.statusCode) && !finalUrl.contains("404") && sizeOk {
                    return ResolvedUrl(url: finalUrl, quality: "128k", headers: headers)
                }
            }
        }

        throw MusicSourceError.unavailable("网易云未返回完整可播放链接")
    }

    func getLyric(track: Track) async throws -> LyricData {
        let url = "https://music.163.com/api/song/lyric?id=\(MusicHTTP.urlEncode(track.id))&lv=1&kv=1&tv=-1&rv=1"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: defaultHeaders)
        let lrc = (data["lrc"] as? [String: Any])?["lyric"] as? String ?? ""
        let tlyric = ((data["tlyric"] as? [String: Any])?["lyric"] as? String)?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let rlyric = ((data["romalrc"] as? [String: Any])?["lyric"] as? String)?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        return LyricData(
            lyric: lrc,
            tlyric: (tlyric?.isEmpty == false) ? tlyric : nil,
            rlyric: (rlyric?.isEmpty == false) ? rlyric : nil
        )
    }

    static func parseTrack(_ song: [String: Any]) -> Track? {
        guard let id = jsonStringValue(song["id"]),
              let rawName = song["name"] as? String else { return nil }
        let name = cleanMusicText(rawName)
        guard !name.isEmpty else { return nil }

        let arArr = (song["ar"] as? [[String: Any]]) ?? (song["artists"] as? [[String: Any]]) ?? []
        let artistNames = arArr.compactMap { ($0["name"] as? String).map(cleanMusicText) }.filter { !$0.isEmpty }
        let artist = artistNames.isEmpty ? "Unknown Artist" : artistNames.joined(separator: " / ")

        let al = (song["al"] as? [String: Any]) ?? (song["album"] as? [String: Any]) ?? [:]
        let album = (al["name"] as? String).map(cleanMusicText) ?? ""
        let albumId = jsonStringValue(al["id"]) ?? ""
        let coverUrl = (al["picUrl"] as? String).map(toHttps)
        let durationMs = jsonUInt64Value(song["dt"]) ?? jsonUInt64Value(song["duration"]) ?? 0

        var qualities = ["128k"]
        if song["h"] != nil && !(song["h"] is NSNull) { qualities.append("320k") }
        if song["sq"] != nil && !(song["sq"] is NSNull) { qualities.append("flac") }
        if song["hr"] != nil && !(song["hr"] is NSNull) { qualities.append("flac24bit") }

        let fee = jsonUInt64Value(song["fee"]) ?? 0
        let mv = jsonUInt64Value(song["mv"]) ?? 0
        let noCopyright = song["noCopyrightRcmd"] != nil && !(song["noCopyrightRcmd"] is NSNull)

        return Track(
            id: id,
            source: "wy",
            name: name,
            artist: artist,
            album: album,
            durationMs: durationMs,
            coverUrl: coverUrl,
            qualities: qualities,
            extra: .object([
                "songId": .string(id),
                "songmid": .string(id),
                "albumId": .string(albumId),
                "fee": .int(Int64(fee)),
                "mv": .int(Int64(mv)),
                "noCopyright": .bool(noCopyright),
            ])
        )
    }

    private static func mapQuality(_ q: String) -> (UInt32, UInt32, String) {
        switch q.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "128k": return (128, 128000, "128k")
        case "192k": return (192, 192000, "320k")
        case "flac", "flac24bit": return (999, 999000, "flac")
        default: return (320, 320000, "320k")
        }
    }

    private static func toHttps(_ url: String) -> String {
        var https = url.hasPrefix("http://") ? "https://" + url.dropFirst(7) : url
        if https.contains("music.126.net") && !https.contains("param=") {
            https += https.contains("?") ? "&param=500y500" : "?param=500y500"
        }
        return https
    }
}
