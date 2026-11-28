import Foundation

struct KuwoProvider: MusicProvider {
    let id = "kw"
    private let kuwoUA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36"

    func search(keyword: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let pn = max(page, 1) - 1
        let enc = MusicHTTP.urlEncode(keyword)
        let endpoints = [
            "https://search.kuwo.cn/r.s?client=kt&all=\(enc)&pn=\(pn)&rn=\(limit)&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1",
            "http://kuwo.cn/search/searchMusicBykeyWord?vipver=1&client=kt&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&mobi=1&issubtitle=1&show_copyright_off=1&pn=\(pn)&rn=\(limit)&all=\(enc)",
            "http://search.kuwo.cn/r.s?client=kt&all=\(enc)&pn=\(pn)&rn=\(limit)&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1",
        ]

        var bodyText: String?
        for url in endpoints {
            if let (data, http) = try? await MusicHTTP.fetchData(url: url, headers: ["User-Agent": kuwoUA, "Referer": "https://www.kuwo.cn/"], timeout: 6),
               (200..<300).contains(http.statusCode),
               let txt = String(data: data, encoding: .utf8), !txt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                bodyText = txt
                break
            }
        }
        guard let text = bodyText else {
            throw MusicSourceError.unavailable("酷我音乐搜索连接超时，请稍后重试")
        }
        let data = try Self.parseKuwoJSON(text)
        let total = UInt32(jsonUInt64Value(data["TOTAL"]) ?? 0)
        let tracks = (data["abslist"] as? [[String: Any]] ?? []).compactMap(Self.parseSearchTrack)
        return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "kw")
    }

    func getCharts() async throws -> [ChartInfo] {
        guard let data = try? await MusicHTTP.fetchJSON(url: "http://wapi.kuwo.cn/api/pc/bang/list", headers: ["User-Agent": kuwoUA], timeout: 7) else {
            return Self.defaultCharts()
        }
        var items: [[String: Any]] = data["list"] as? [[String: Any]] ?? []
        for g in (data["child"] as? [[String: Any]] ?? []) {
            if let children = g["child"] as? [[String: Any]] { items.append(contentsOf: children) }
            else { items.append(g) }
        }
        var charts: [ChartInfo] = []
        for item in items {
            guard let id = jsonStringValue(item["sourceid"]) ?? jsonStringValue(item["id"]), !id.isEmpty,
                  let rawName = item["name"] as? String else { continue }
            let name = cleanMusicText(rawName)
            guard !name.isEmpty else { continue }
            let pic = ((item["pic"] as? String) ?? (item["pic2"] as? String))?
                .replacingOccurrences(of: "http://", with: "https://")
            charts.append(ChartInfo(
                id: id,
                source: "kw",
                name: name,
                description: item["intro"] as? String ?? "",
                coverUrl: (pic?.isEmpty == false) ? pic : nil,
                updateFreq: (item["pub"] as? String) ?? (item["pubTime"] as? String) ?? ""
            ))
            if charts.count >= 24 { break }
        }
        return charts.isEmpty ? Self.defaultCharts() : charts
    }

    func getChartTracks(chartId: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let pn = max(page, 1) - 1
        let url = "http://kbangserver.kuwo.cn/ksong.s?from=pc&fmt=json&pn=\(pn)&rn=\(limit)&type=bang&data=content&id=\(MusicHTTP.urlEncode(chartId))&show_copyright_off=0&pcmp4=1&isbang=1"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["User-Agent": kuwoUA], timeout: 8)
        let total = UInt32(jsonUInt64Value(data["num"]) ?? 0)
        let tracks = (data["musiclist"] as? [[String: Any]] ?? []).compactMap(Self.parseListTrack)
        return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "kw")
    }

    func getHotPlaylists(page: UInt32, limit: UInt32) async throws -> [PlaylistSummary] {
        let pn = max(page, 1) - 1
        let url = "http://wapi.kuwo.cn/api/pc/classify/playlist/getRcmPlayList?loginUid=0&loginSid=0&appUid=76039576&&pn=\(pn)&rn=\(limit)&order=hot"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["User-Agent": kuwoUA], timeout: 8)
        let list = (data["data"] as? [String: Any])?["data"] as? [[String: Any]] ?? []
        return list.compactMap { item in
            guard let id = jsonStringValue(item["id"]),
                  let rawName = item["name"] as? String else { return nil }
            return PlaylistSummary(
                id: id,
                source: "kw",
                name: cleanMusicText(rawName),
                creator: item["uname"] as? String ?? "Kuwo",
                coverUrl: item["img"] as? String,
                playCount: jsonUInt64Value(item["listencnt"]) ?? 0,
                trackCount: UInt32(jsonUInt64Value(item["total"]) ?? 0)
            )
        }
    }

    func getPlaylistTracks(playlistId: String) async throws -> PlaylistDetail {
        let url = "http://nplserver.kuwo.cn/pl.svc?op=getlistinfo&pid=\(MusicHTTP.urlEncode(playlistId))&pn=0&rn=100&encode=utf8&keyset=pl2012&identity=kuwo&pcmp4=1&vipver=MUSIC_9.0.5.0_W1&newver=1"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["User-Agent": kuwoUA], timeout: 8)
        let tracks = (data["musiclist"] as? [[String: Any]] ?? []).compactMap(Self.parseListTrack)
        let summary = PlaylistSummary(
            id: playlistId,
            source: "kw",
            name: (data["title"] as? String).map(cleanMusicText) ?? "Kuwo Playlist",
            creator: data["uname"] as? String ?? "Kuwo",
            coverUrl: data["pic"] as? String,
            playCount: jsonUInt64Value(data["playnum"]) ?? 0,
            trackCount: UInt32(tracks.count)
        )
        return PlaylistDetail(summary: summary, tracks: tracks)
    }

    func getUrl(track: Track, quality: String) async throws -> ResolvedUrl {
        let tiers: [(String, String)]
        switch quality.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "flac", "flac24bit": tiers = [("2000kflac", "flac"), ("320kmp3", "320k"), ("128kmp3", "128k")]
        case "320k": tiers = [("320kmp3", "320k"), ("128kmp3", "128k")]
        default: tiers = [("128kmp3", "128k")]
        }
        let targetRid = track.id.hasPrefix("MUSIC_") ? String(track.id.dropFirst(6)).trimmingCharacters(in: .whitespaces) : track.id
        let minValidSecs: UInt64 = (track.durationMs > 0 && track.durationMs < 35_000) ? 5 : 30

        for (br, qLabel) in tiers {
            let url = "https://nmobi.kuwo.cn/mobi.s?f=web&source=kwplayercar_ar_6.0.0.9_apk_keluze.apk&from=pc&type=convert_url_with_sign&br=\(br)&rid=\(MusicHTTP.urlEncode(targetRid))"
            if let json = try? await MusicHTTP.fetchJSON(url: url, headers: ["User-Agent": "okhttp/3.10.0"], timeout: 5) {
                let d = json["data"] as? [String: Any] ?? [:]
                let duration = jsonUInt64Value(d["duration"]) ?? 0
                let bitrate = jsonUInt64Value(d["bitrate"]) ?? 0
                let respRid = jsonStringValue(d["rid"]) ?? ""
                if (respRid.isEmpty || respRid == targetRid) && duration >= minValidSecs && bitrate > 1,
                   let u = (d["url"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !u.isEmpty {
                    let actualQ = (bitrate >= 1000 || u.contains(".flac")) ? "flac" : (bitrate >= 250 ? "320k" : qLabel)
                    return ResolvedUrl(url: u, quality: actualQ, headers: [:])
                }
            }
        }
        throw MusicSourceError.unavailable("酷我未返回完整可播放链接")
    }

    func getLyric(track: Track) async throws -> LyricData {
        let url = "https://m.kuwo.cn/newh5/singles/songinfoandlrc?musicId=\(MusicHTTP.urlEncode(track.id))"
        let data = try await MusicHTTP.fetchJSON(url: url, headers: ["User-Agent": kuwoUA], timeout: 8)
        guard let lrclist = (data["data"] as? [String: Any])?["lrclist"] as? [[String: Any]] else {
            throw MusicSourceError.unavailable("酷我未返回歌词")
        }
        let entries: [(Double, String)] = lrclist.map { item in
            let sec: Double
            if let s = item["time"] as? String, let v = Double(s) { sec = max(0, v) }
            else if let n = item["time"] as? NSNumber { sec = max(0, n.doubleValue) }
            else { sec = 0 }
            let text = (item["lineLyric"] as? String).map(cleanMusicText) ?? ""
            return (sec, text)
        }
        return Self.parseLrclist(entries)
    }

    static func parseLrclist(_ entries: [(Double, String)]) -> LyricData {
        var evenSame = 0, oddSame = 0
        for k in 0..<(entries.count / 2) {
            let i = k * 2
            if abs(entries[i].0 - entries[i + 1].0) <= 0.02 { evenSame += 1 }
            if i + 2 < entries.count && abs(entries[i + 1].0 - entries[i + 2].0) <= 0.02 { oddSame += 1 }
        }
        let isBilingual = entries.count >= 6 && (oddSame >= 3 || evenSame >= 3)
        if isBilingual {
            var lrc = "", tlrc = ""
            var i = 0
            while i + 1 < entries.count {
                let ts = formatLrcTime(entries[i].0)
                let orig = entries[i].1.trimmingCharacters(in: .whitespaces)
                let trans = entries[i + 1].1.trimmingCharacters(in: .whitespaces)
                if !orig.isEmpty { lrc += "\(ts)\(orig)\n" }
                if !trans.isEmpty { tlrc += "\(ts)\(trans)\n" }
                i += 2
            }
            if i < entries.count {
                let txt = entries[i].1.trimmingCharacters(in: .whitespaces)
                if !txt.isEmpty { lrc += "\(formatLrcTime(entries[i].0))\(txt)\n" }
            }
            return LyricData(lyric: lrc, tlyric: tlrc.isEmpty ? nil : tlrc, rlyric: nil)
        }
        var lrc = ""
        for (sec, txt) in entries {
            let t = txt.trimmingCharacters(in: .whitespaces)
            if !t.isEmpty { lrc += "\(formatLrcTime(sec))\(t)\n" }
        }
        return LyricData(lyric: lrc, tlyric: nil, rlyric: nil)
    }

    private static func formatLrcTime(_ sec: Double) -> String {
        let totalCs = UInt64((max(0, sec) * 100.0).rounded())
        let mins = totalCs / 6000
        let rem = totalCs % 6000
        return String(format: "[%02d:%02d.%02d]", mins, rem / 100, rem % 100)
    }

    static func parseKuwoJSON(_ raw: String) throws -> [String: Any] {
        if let d = raw.data(using: .utf8),
           let obj = try? JSONSerialization.jsonObject(with: d) as? [String: Any] {
            return obj
        }
        let norm = convertSingleQuoteJSON(raw)
        guard let d = norm.data(using: .utf8),
              let obj = try JSONSerialization.jsonObject(with: d) as? [String: Any] else {
            throw MusicSourceError.invalidResponse("酷我 JSON 解析失败")
        }
        return obj
    }

    private static func convertSingleQuoteJSON(_ raw: String) -> String {
        let chars = Array(raw)
        var out = ""
        out.reserveCapacity(chars.count + 64)
        var inSingle = false, inDouble = false, i = 0
        while i < chars.count {
            let c = chars[i]
            if c == "\\" && i + 1 < chars.count {
                let next = chars[i + 1]
                if inSingle && next == "'" { out.append("'") }
                else { out.append("\\"); out.append(next) }
                i += 2; continue
            }
            if !inSingle && !inDouble {
                if c == "'" { inSingle = true; out.append("\"") }
                else if c == "\"" { inDouble = true; out.append("\"") }
                else { out.append(c) }
            } else if inDouble {
                if c == "\"" { inDouble = false }
                out.append(c)
            } else {
                if c == "\"" { out.append("\\\"") }
                else if c == "'" {
                    var j = i + 1
                    while j < chars.count && chars[j].isWhitespace { j += 1 }
                    if j >= chars.count || [":", ",", "}", "]"].contains(String(chars[j])) {
                        inSingle = false; out.append("\"")
                    } else { out.append("'") }
                } else if c == "\n" { out.append("\\n") }
                else if c == "\r" { out.append("\\r") }
                else if c == "\t" { out.append("\\t") }
                else { out.append(c) }
            }
            i += 1
        }
        return out
    }

    private static func normalizeArtist(_ raw: String) -> String {
        let cleaned = cleanMusicText(raw)
        if cleaned.isEmpty { return "Unknown Artist" }
        if cleaned.contains("&") && !cleaned.contains(" & ") {
            return cleaned.split(separator: "&").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }.joined(separator: " / ")
        }
        return cleaned
    }

    private static func parseQualities(_ minfo: String) -> [String] {
        var q = ["128k"]
        let lower = minfo.lowercased()
        if lower.isEmpty || lower.contains("320k") || lower.contains("bitrate:320") { q.append("320k") }
        if lower.contains("flac") || lower.contains("bitrate:2000") { q.append("flac") }
        return q
    }

    static func parseSearchTrack(_ item: [String: Any]) -> Track? {
        guard let rawId = item["MUSICRID"] as? String else { return nil }
        let id = (rawId.hasPrefix("MUSIC_") ? String(rawId.dropFirst(6)) : rawId).trimmingCharacters(in: .whitespaces)
        guard !id.isEmpty, let rawName = item["SONGNAME"] as? String else { return nil }
        let name = cleanMusicText(rawName)
        guard !name.isEmpty else { return nil }
        let artist = (item["ARTIST"] as? String).map(normalizeArtist) ?? "Unknown Artist"
        let album = (item["ALBUM"] as? String).map(cleanMusicText) ?? ""
        let albumId = jsonStringValue(item["ALBUMID"]) ?? ""
        let durationSecs = jsonUInt64Value(item["DURATION"]) ?? 0
        let picRaw = ((item["hts_MVPIC"] as? String) ?? (item["web_albumpic_short"] as? String))?.trimmingCharacters(in: .whitespacesAndNewlines)
        let coverUrl = picRaw.flatMap { $0.isEmpty ? nil : ($0.hasPrefix("http") ? $0.replacingOccurrences(of: "http://", with: "https://") : "https://img1.kuwo.cn/star/albumcover/\($0)") }
        let minfo = (item["MINFO"] as? String) ?? (item["N_MINFO"] as? String) ?? ""

        return Track(
            id: id,
            source: "kw",
            name: name,
            artist: artist,
            album: album,
            durationMs: durationSecs * 1000,
            coverUrl: coverUrl,
            qualities: parseQualities(minfo),
            extra: .object(["songId": .string(id), "songmid": .string(id), "albumId": .string(albumId)])
        )
    }

    static func parseListTrack(_ item: [String: Any]) -> Track? {
        guard let rawId = jsonStringValue(item["id"]) ?? jsonStringValue(item["musicrid"]) else { return nil }
        let id = (rawId.hasPrefix("MUSIC_") ? String(rawId.dropFirst(6)) : rawId).trimmingCharacters(in: .whitespaces)
        guard !id.isEmpty, let rawName = item["name"] as? String else { return nil }
        let name = cleanMusicText(rawName)
        guard !name.isEmpty else { return nil }
        let artist = (item["artist"] as? String).map(normalizeArtist) ?? "Unknown Artist"
        let album = (item["album"] as? String).map(cleanMusicText) ?? ""
        let albumId = jsonStringValue(item["albumid"]) ?? ""
        let durationMs = (jsonUInt64Value(item["duration"]) ?? 0) * 1000
        let picRaw = ((item["img"] as? String) ?? (item["pic"] as? String) ?? (item["albumpic"] as? String))?.trimmingCharacters(in: .whitespacesAndNewlines)
        let coverUrl = picRaw.flatMap { $0.isEmpty ? nil : $0.replacingOccurrences(of: "http://", with: "https://") }
        let minfo = (item["n_minfo"] as? String) ?? (item["minfo"] as? String) ?? (item["N_MINFO"] as? String) ?? (item["MINFO"] as? String) ?? ""

        return Track(
            id: id,
            source: "kw",
            name: name,
            artist: artist,
            album: album,
            durationMs: durationMs,
            coverUrl: coverUrl,
            qualities: parseQualities(minfo),
            extra: .object(["songId": .string(id), "songmid": .string(id), "albumId": .string(albumId)])
        )
    }

    private static func defaultCharts() -> [ChartInfo] {
        [
            ("16", "酷我热歌榜"), ("93", "酷我飙升榜"), ("17", "酷我新歌榜"),
            ("158", "短视频酷我排行榜"), ("26", "经典怀旧榜"), ("64", "影视金曲榜"),
        ].map { ChartInfo(id: $0.0, source: "kw", name: $0.1, description: "", coverUrl: nil, updateFreq: "每日更新") }
    }
}
