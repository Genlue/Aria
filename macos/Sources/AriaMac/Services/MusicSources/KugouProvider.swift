import CommonCrypto
import Foundation
import zlib

struct KugouProvider: MusicProvider {
    let id = "kg"

    func search(keyword: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let url = "http://mobilecdn.kugou.com/api/v3/search/song?format=json&keyword=\(MusicHTTP.urlEncode(keyword))&page=\(page)&pagesize=\(limit)&showtype=1"
        let data = try await MusicHTTP.fetchJSON(url: url)
        let infoObj = data["data"] as? [String: Any] ?? [:]
        let total = UInt32(jsonUInt64Value(infoObj["total"]) ?? 0)
        let tracks = (infoObj["info"] as? [[String: Any]] ?? []).compactMap(Self.parseTrack)
        return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "kg")
    }

    func getCharts() async throws -> [ChartInfo] {
        let url = "http://mobilecdnbj.kugou.com/api/v3/rank/list?version=9108&plat=0&showtype=2&parentid=0&apiver=6&area_code=1&withsong=1"
        let data = try await MusicHTTP.fetchJSON(url: url)
        let arr = (data["data"] as? [String: Any])?["info"] as? [[String: Any]] ?? []
        return arr.prefix(24).compactMap { item in
            guard let id = jsonStringValue(item["rankid"]),
                  let rawName = item["rankname"] as? String else { return nil }
            return ChartInfo(
                id: id,
                source: "kg",
                name: cleanMusicText(rawName),
                description: item["intro"] as? String ?? "",
                coverUrl: (item["imgurl"] as? String).map(Self.normalizeImg),
                updateFreq: item["update_frequency"] as? String ?? ""
            )
        }
    }

    func getChartTracks(chartId: String, page: UInt32, limit: UInt32) async throws -> SearchResult {
        let url = "http://mobilecdnbj.kugou.com/api/v3/rank/song?version=9108&ranktype=1&rankid=\(MusicHTTP.urlEncode(chartId))&page=\(page)&pagesize=\(limit)"
        let data = try await MusicHTTP.fetchJSON(url: url)
        let d = data["data"] as? [String: Any] ?? [:]
        let total = UInt32(jsonUInt64Value(d["total"]) ?? 0)
        let tracks = (d["info"] as? [[String: Any]] ?? []).compactMap(Self.parseTrack)
        return SearchResult(tracks: tracks, total: total, page: page, limit: limit, source: "kg")
    }

    func getHotPlaylists(page: UInt32, limit: UInt32) async throws -> [PlaylistSummary] {
        let url = "http://m.kugou.com/plist/index?json=true&page=\(page)"
        let data = try await MusicHTTP.fetchJSON(url: url)
        let arr = ((data["plist"] as? [String: Any])?["list"] as? [String: Any])?["info"] as? [[String: Any]] ?? []
        return arr.prefix(Int(limit)).compactMap { item in
            guard let id = jsonStringValue(item["specialid"]),
                  let rawName = item["specialname"] as? String else { return nil }
            return PlaylistSummary(
                id: id,
                source: "kg",
                name: cleanMusicText(rawName),
                creator: item["username"] as? String ?? "Kugou",
                coverUrl: (item["imgurl"] as? String).map(Self.normalizeImg),
                playCount: jsonUInt64Value(item["playcount"]) ?? 0,
                trackCount: UInt32(jsonUInt64Value(item["songcount"]) ?? 0)
            )
        }
    }

    func getPlaylistTracks(playlistId: String) async throws -> PlaylistDetail {
        let url = "http://m.kugou.com/plist/list/\(MusicHTTP.urlEncode(playlistId))?json=true"
        let data = try await MusicHTTP.fetchJSON(url: url)
        let info = (data["info"] as? [String: Any])?["list"] as? [String: Any] ?? [:]
        let rawTracks = ((data["list"] as? [String: Any])?["list"] as? [String: Any])?["info"] as? [[String: Any]] ?? []
        let tracks = rawTracks.compactMap(Self.parseTrack)
        let summary = PlaylistSummary(
            id: playlistId,
            source: "kg",
            name: (info["specialname"] as? String).map(cleanMusicText) ?? "Kugou Playlist",
            creator: (info["nickname"] as? String) ?? (info["username"] as? String) ?? "Kugou",
            coverUrl: (info["imgurl"] as? String).map(Self.normalizeImg),
            playCount: jsonUInt64Value(info["playcount"]) ?? 0,
            trackCount: UInt32(tracks.count)
        )
        return PlaylistDetail(summary: summary, tracks: tracks)
    }

    func getUrl(track: Track, quality: String) async throws -> ResolvedUrl {
        let extra = track.extra.objectValue
        let hash128 = (extra?["hash"]?.stringValue.flatMap { $0.isEmpty ? nil : $0 } ?? track.id).lowercased()
        let hash320 = (extra?["320hash"]?.stringValue ?? extra?["hash320"]?.stringValue ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let hashFlac = (extra?["sqhash"]?.stringValue ?? extra?["hashFlac"]?.stringValue ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()

        var candidates: [(String, String)] = []
        switch quality.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "flac", "flac24bit":
            if !hashFlac.isEmpty { candidates.append(("flac", hashFlac)) }
            if !hash320.isEmpty { candidates.append(("320k", hash320)) }
            candidates.append(("128k", hash128))
        case "320k":
            if !hash320.isEmpty { candidates.append(("320k", hash320)) }
            candidates.append(("128k", hash128))
        default:
            candidates.append(("128k", hash128))
        }

        let isLong = track.durationMs == 0 || track.durationMs > 60_000
        var lastErr = "no playable url"

        for (qLabel, h) in candidates {
            let key = Self.md5Hex("\(h)kgcloudv2")
            let trackerUrl = "http://trackercdn.kugou.com/i/v2/?cmd=25&hash=\(MusicHTTP.urlEncode(h))&key=\(key)&pid=1&behavior=play"
            if let data = try? await MusicHTTP.fetchJSON(url: trackerUrl, timeout: 6) {
                let tp = data["trans_param"] as? [String: Any]
                let hasTrial = tp?["hash_offset"] != nil && !(tp?["hash_offset"] is NSNull)
                let timeLen = jsonUInt64Value(data["timeLength"]) ?? 0
                let truncated = isLong && timeLen > 0 && timeLen < 45
                if !hasTrial && !truncated {
                    let urlStr = ((data["url"] as? [String])?.first ?? (data["url"] as? String))?.trimmingCharacters(in: .whitespacesAndNewlines)
                    if let u = urlStr, !u.isEmpty {
                        return ResolvedUrl(url: u, quality: qLabel, headers: [:])
                    }
                }
            }

            let mobileUrl = "https://m.kugou.com/app/i/getSongInfo.php?cmd=playInfo&hash=\(MusicHTTP.urlEncode(h))"
            if let data = try? await MusicHTTP.fetchJSON(url: mobileUrl, headers: ["Referer": "https://m.kugou.com/"], timeout: 6) {
                let timeLen = jsonUInt64Value(data["timeLength"]) ?? 0
                let truncated = isLong && timeLen > 0 && timeLen < 45
                if !truncated, let u = (data["url"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !u.isEmpty {
                    return ResolvedUrl(url: u, quality: qLabel, headers: [:])
                }
                if let err = data["error"] as? String, !err.isEmpty { lastErr = err }
            }
        }
        throw MusicSourceError.unavailable("酷狗不可用: \(lastErr)")
    }

    func getLyric(track: Track) async throws -> LyricData {
        let hash = track.extra.objectValue?["hash"]?.stringValue ?? track.id
        let duration = max(track.durationMs, 1000)
        let kw = "\(track.artist) - \(track.name)"
        let searchUrl = "http://lyrics.kugou.com/search?ver=1&man=yes&client=pc&keyword=\(MusicHTTP.urlEncode(kw))&hash=\(MusicHTTP.urlEncode(hash))&timelength=\(duration)&lrctxt=1"
        let searchData = try await MusicHTTP.fetchJSON(
            url: searchUrl,
            headers: [
                "KG-RC": "1",
                "KG-THash": "expand_search_manager.cpp:852736169:451",
                "User-Agent": "KuGou2012-9020-ExpandSearchManager",
            ]
        )
        guard let candidate = (searchData["candidates"] as? [[String: Any]])?.first,
              let cid = jsonStringValue(candidate["id"]),
              let accesskey = candidate["accesskey"] as? String else {
            throw MusicSourceError.unavailable("酷狗未找到歌词")
        }

        let krcUrl = "http://lyrics.kugou.com/download?ver=1&client=pc&id=\(MusicHTTP.urlEncode(cid))&accesskey=\(MusicHTTP.urlEncode(accesskey))&fmt=krc&charset=utf8"
        if let dl = try? await MusicHTTP.fetchJSON(url: krcUrl),
           let b64 = (dl["content"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !b64.isEmpty,
           let parsed = Self.decodeKrcToLyric(b64), !parsed.lyric.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return parsed
        }

        let lrcUrl = "http://lyrics.kugou.com/download?ver=1&client=pc&id=\(MusicHTTP.urlEncode(cid))&accesskey=\(MusicHTTP.urlEncode(accesskey))&fmt=lrc&charset=utf8"
        let dl = try await MusicHTTP.fetchJSON(url: lrcUrl)
        let b64 = dl["content"] as? String ?? ""
        let rawData = Data(base64Encoded: b64) ?? Data()
        let lyric = cleanMusicText(String(data: rawData, encoding: .utf8) ?? "")
        return LyricData(lyric: lyric, tlyric: nil, rlyric: nil)
    }

    // MARK: - KRC Decryption & Parsing

    private static let krcKey: [UInt8] = [
        0x40, 0x47, 0x61, 0x77, 0x5e, 0x32, 0x74, 0x47,
        0x51, 0x36, 0x31, 0x2d, 0xce, 0xd2, 0x6e, 0x69,
    ]

    static func decodeKrcToLyric(_ rawB64: String) -> LyricData? {
        guard let encrypted = Data(base64Encoded: rawB64.trimmingCharacters(in: .whitespacesAndNewlines)),
              encrypted.count > 4,
              Array(encrypted.prefix(4)) == Array("krc1".utf8) else { return nil }
        let xored = Data(encrypted.dropFirst(4).enumerated().map { idx, byte in
            byte ^ krcKey[idx % krcKey.count]
        })
        guard let decompressed = inflateZlib(xored),
              let text = String(data: decompressed, encoding: .utf8) else { return nil }
        return parseKrcText(text)
    }

    static func parseKrcText(_ krcText: String) -> LyricData {
        var transLines: [String] = []
        var romaLines: [String] = []
        var lyricLines: [(UInt64, String)] = []

        for rawLine in krcText.components(separatedBy: .newlines) {
            let line = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !line.isEmpty else { continue }
            if line.hasPrefix("[language:") && line.hasSuffix("]") {
                let b64 = String(line.dropFirst(10).dropLast(1)).trimmingCharacters(in: .whitespaces)
                if let langData = Data(base64Encoded: b64),
                   let obj = try? JSONSerialization.jsonObject(with: langData) as? [String: Any],
                   let arr = obj["content"] as? [[String: Any]] {
                    for item in arr {
                        let kind = (item["type"] as? NSNumber)?.intValue ?? -1
                        let rows = (item["lyricContent"] as? [[Any]] ?? []).map { parts in
                            parts.compactMap { $0 as? String }.joined()
                        }
                        if kind == 1 && transLines.isEmpty { transLines = rows }
                        else if kind == 0 && romaLines.isEmpty { romaLines = rows }
                    }
                }
                continue
            }
            if line.hasPrefix("["), let closeIdx = line.firstIndex(of: "]") {
                let tag = String(line[line.index(after: line.startIndex)..<closeIdx])
                let parts = tag.split(separator: ",", maxSplits: 1)
                if parts.count == 2, let startMs = UInt64(parts[0].trimmingCharacters(in: .whitespaces)) {
                    let content = String(line[line.index(after: closeIdx)...])
                    lyricLines.append((startMs, stripKrcWordTags(content)))
                }
            }
        }

        var lrc = "", tlrc = "", rlrc = ""
        for (idx, item) in lyricLines.enumerated() {
            let ts = formatMsTag(item.0)
            let txt = item.1.trimmingCharacters(in: .whitespaces)
            if !txt.isEmpty { lrc += "\(ts)\(txt)\n" }
            if idx < transLines.count {
                let t = cleanMusicText(transLines[idx])
                if !t.isEmpty && t != "//" { tlrc += "\(ts)\(t)\n" }
            }
            if idx < romaLines.count {
                let r = cleanMusicText(romaLines[idx])
                if !r.isEmpty && r != "//" { rlrc += "\(ts)\(r)\n" }
            }
        }
        return LyricData(lyric: lrc, tlyric: tlrc.isEmpty ? nil : tlrc, rlyric: rlrc.isEmpty ? nil : rlrc)
    }

    private static func inflateZlib(_ data: Data) -> Data? {
        guard !data.isEmpty else { return Data() }
        var stream = z_stream()
        guard inflateInit_(&stream, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else { return nil }
        defer { inflateEnd(&stream) }

        var output = Data()
        let chunkSize = 16384
        var buffer = [UInt8](repeating: 0, count: chunkSize)

        let ok = data.withUnsafeBytes { rawBuf -> Bool in
            guard let base = rawBuf.bindMemory(to: Bytef.self).baseAddress else { return false }
            stream.next_in = UnsafeMutablePointer(mutating: base)
            stream.avail_in = uInt(data.count)
            var status: Int32 = Z_OK
            repeat {
                let bufCount = uInt(chunkSize)
                status = buffer.withUnsafeMutableBufferPointer { outPtr in
                    stream.next_out = outPtr.baseAddress
                    stream.avail_out = bufCount
                    return zlib.inflate(&stream, Z_NO_FLUSH)
                }
                let written = chunkSize - Int(stream.avail_out)
                if written > 0 { output.append(buffer, count: written) }
            } while status == Z_OK
            return status == Z_STREAM_END
        }
        return ok ? output : nil
    }

    private static func stripKrcWordTags(_ raw: String) -> String {
        cleanMusicText(raw.replacingOccurrences(of: #"<[^>]*>"#, with: "", options: .regularExpression))
    }

    private static func formatMsTag(_ ms: UInt64) -> String {
        let totalCs = ms / 10
        let mins = totalCs / 6000
        let rem = totalCs % 6000
        return String(format: "[%02d:%02d.%02d]", mins, rem / 100, rem % 100)
    }

    static func md5Hex(_ input: String) -> String {
        let data = Data(input.utf8)
        var digest = [UInt8](repeating: 0, count: Int(CC_MD5_DIGEST_LENGTH))
        data.withUnsafeBytes { _ = CC_MD5($0.baseAddress, CC_LONG(data.count), &digest) }
        return digest.map { String(format: "%02x", $0) }.joined()
    }

    private static func normalizeImg(_ raw: String) -> String {
        raw.trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "{size}", with: "400")
            .replacingOccurrences(of: "http://", with: "https://")
    }

    static func parseTrack(_ item: [String: Any]) -> Track? {
        guard let hash = (item["hash"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
              !hash.isEmpty else { return nil }
        let rawFilename = (item["filename"] as? String).map(cleanMusicText) ?? ""
        let parts = rawFilename.components(separatedBy: " - ")
        let parsedArtist = parts.count >= 2 ? parts[0].trimmingCharacters(in: .whitespaces) : ""
        let parsedName = parts.count >= 2 ? parts.dropFirst().joined(separator: " - ").trimmingCharacters(in: .whitespaces) : rawFilename

        let songName = (item["songname"] as? String).map(cleanMusicText)
        let name = (songName?.isEmpty == false) ? songName! : parsedName
        guard !name.isEmpty else { return nil }

        let singerName = (item["singername"] as? String).map(cleanMusicText)
        let artist = (singerName?.isEmpty == false) ? singerName! : (parsedArtist.isEmpty ? "Unknown Artist" : parsedArtist)
        let album = (item["album_name"] as? String).map(cleanMusicText) ?? ""
        let durationSecs = jsonUInt64Value(item["duration"]) ?? 0

        let hash320 = (item["320hash"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() ?? ""
        let hashFlac = (item["sqhash"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() ?? ""
        let size128 = jsonUInt64Value(item["filesize"]) ?? 0
        let size320 = jsonUInt64Value(item["320filesize"]) ?? 0
        let sizeFlac = jsonUInt64Value(item["sqfilesize"]) ?? 0

        var qualities = ["128k"]
        if !hash320.isEmpty { qualities.append("320k") }
        if !hashFlac.isEmpty { qualities.append("flac") }

        let albumId = jsonStringValue(item["album_id"]) ?? ""
        let audioId = jsonStringValue(item["audio_id"]) ?? ""
        let albumAudioId = jsonStringValue(item["album_audio_id"]) ?? ""
        let coverRaw = ((item["trans_param"] as? [String: Any])?["union_cover"] as? String)
            ?? (item["imgurl"] as? String)
            ?? (item["img"] as? String)
        let coverUrl = coverRaw.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.flatMap { $0.isEmpty ? nil : normalizeImg($0) }

        return Track(
            id: hash,
            source: "kg",
            name: name,
            artist: artist,
            album: album,
            durationMs: durationSecs * 1000,
            coverUrl: coverUrl,
            qualities: qualities,
            extra: .object([
                "hash": .string(hash),
                "320hash": .string(hash320),
                "sqhash": .string(hashFlac),
                "hash320": .string(hash320),
                "hashFlac": .string(hashFlac),
                "size128": .int(Int64(size128)),
                "size320": .int(Int64(size320)),
                "sizeFlac": .int(Int64(sizeFlac)),
                "albumId": .string(albumId),
                "audioId": .string(audioId),
                "albumAudioId": .string(albumAudioId),
                "songmid": .string(albumAudioId.isEmpty ? audioId : albumAudioId),
            ])
        )
    }
}
