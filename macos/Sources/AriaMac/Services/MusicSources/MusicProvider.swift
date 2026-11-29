import Foundation

struct ResolvedUrl: Sendable {
    let url: String
    let quality: String
    let headers: [String: String]
}

enum MusicSourceError: LocalizedError {
    case invalidResponse(String)
    case httpError(Int, String)
    case unavailable(String)

    var errorDescription: String? {
        switch self {
        case .invalidResponse(let msg): return msg
        case .httpError(let code, let msg): return "HTTP \(code): \(msg)"
        case .unavailable(let msg): return msg
        }
    }
}

protocol MusicProvider: Sendable {
    var id: String { get }
    func search(keyword: String, page: UInt32, limit: UInt32) async throws -> SearchResult
    func getCharts() async throws -> [ChartInfo]
    func getChartTracks(chartId: String, page: UInt32, limit: UInt32) async throws -> SearchResult
    func getHotPlaylists(page: UInt32, limit: UInt32) async throws -> [PlaylistSummary]
    func getPlaylistTracks(playlistId: String) async throws -> PlaylistDetail
    func getUrl(track: Track, quality: String) async throws -> ResolvedUrl
    func getLyric(track: Track) async throws -> LyricData
}

// MARK: - Shared HTTP & Text Utilities

enum MusicHTTP {
    static let session: URLSession = {
        let cfg = URLSessionConfiguration.default
        cfg.timeoutIntervalForRequest = 12
        cfg.timeoutIntervalForResource = 25
        cfg.httpCookieAcceptPolicy = .never
        return URLSession(configuration: cfg)
    }()

    static func fetchData(
        url: String,
        method: String = "GET",
        headers: [String: String] = [:],
        body: Data? = nil,
        timeout: TimeInterval = 8
    ) async throws -> (Data, HTTPURLResponse) {
        guard let targetUrl = URL(string: url) else {
            throw MusicSourceError.invalidResponse("无效 URL: \(url)")
        }
        var req = URLRequest(url: targetUrl)
        req.httpMethod = method
        req.timeoutInterval = timeout
        req.httpBody = body
        for (k, v) in headers {
            req.setValue(v, forHTTPHeaderField: k)
        }
        if req.value(forHTTPHeaderField: "User-Agent") == nil {
            req.setValue(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
                forHTTPHeaderField: "User-Agent"
            )
        }
        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse else {
            throw MusicSourceError.invalidResponse("非 HTTP 响应")
        }
        return (data, http)
    }

    static func fetchJSON(
        url: String,
        method: String = "GET",
        headers: [String: String] = [:],
        body: Data? = nil,
        timeout: TimeInterval = 8
    ) async throws -> [String: Any] {
        let (data, http) = try await fetchData(url: url, method: method, headers: headers, body: body, timeout: timeout)
        guard (200..<300).contains(http.statusCode) else {
            throw MusicSourceError.httpError(http.statusCode, url)
        }
        guard let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw MusicSourceError.invalidResponse("JSON 根节点格式无效")
        }
        return obj
    }

    static func urlEncode(_ str: String) -> String {
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "&+=?/#")
        return str.addingPercentEncoding(withAllowedCharacters: allowed) ?? str
    }
}

func cleanMusicText(_ raw: String) -> String {
    guard !raw.isEmpty else { return "" }
    var s = raw
        .replacingOccurrences(of: "<em>", with: "")
        .replacingOccurrences(of: "</em>", with: "")
        .replacingOccurrences(of: "<font>", with: "")
        .replacingOccurrences(of: "</font>", with: "")
        .replacingOccurrences(of: "&nbsp;", with: " ")
        .replacingOccurrences(of: "&#160;", with: " ")
        .replacingOccurrences(of: "&apos;", with: "'")
        .replacingOccurrences(of: "&#039;", with: "'")
        .replacingOccurrences(of: "&#39;", with: "'")
        .replacingOccurrences(of: "&quot;", with: "\"")
        .replacingOccurrences(of: "&#34;", with: "\"")
        .replacingOccurrences(of: "&lt;", with: "<")
        .replacingOccurrences(of: "&#60;", with: "<")
        .replacingOccurrences(of: "&gt;", with: ">")
        .replacingOccurrences(of: "&#62;", with: ">")
        .replacingOccurrences(of: "&amp;", with: "&")
        .replacingOccurrences(of: "&#38;", with: "&")
    if s.contains("  ") {
        s = s.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }
    return s.trimmingCharacters(in: .whitespacesAndNewlines)
}

func jsonStringValue(_ val: Any?) -> String? {
    if let s = val as? String { return s }
    if let n = val as? NSNumber { return n.stringValue }
    return nil
}

func jsonUInt64Value(_ val: Any?) -> UInt64? {
    if let n = val as? NSNumber { return n.uint64Value }
    if let s = val as? String { return UInt64(s) }
    return nil
}

// MARK: - MusicEngine (Aggregated Search, Fallback Matching, Lyric Enrichment)

actor MusicEngine {
    private let wy = NeteaseProvider()
    private let tx = QQProvider()
    private let kg = KugouProvider()
    private let kw = KuwoProvider()

    private var allProviders: [any MusicProvider] { [wy, tx, kg, kw] }

    func provider(for source: String) -> (any MusicProvider)? {
        switch source.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "wy", "netease": return wy
        case "tx", "qq": return tx
        case "kg", "kugou": return kg
        case "kw", "kuwo": return kw
        default: return nil
        }
    }

    func search(source: String, keyword: String, page: UInt32 = 1, limit: UInt32 = 30) async throws -> SearchResult {
        let kw = keyword.trimmingCharacters(in: .whitespacesAndNewlines)
        if kw.isEmpty {
            return SearchResult(tracks: [], total: 0, page: page, limit: limit, source: source)
        }
        if let p = provider(for: source) {
            return try await p.search(keyword: kw, page: page, limit: limit)
        }
        let perSource = min(max(limit / 2, 10), 30)
        var lists: [[Track]] = []
        var total: UInt32 = 0
        var errors: [String] = []

        await withTaskGroup(of: Result<SearchResult, Error>.self) { group in
            for p in allProviders {
                group.addTask {
                    do {
                        return .success(try await p.search(keyword: kw, page: page, limit: perSource))
                    } catch {
                        return .failure(error)
                    }
                }
            }
            for await res in group {
                switch res {
                case .success(let sr):
                    total = total &+ sr.total
                    if !sr.tracks.isEmpty { lists.append(sr.tracks) }
                case .failure(let err):
                    errors.append(err.localizedDescription)
                }
            }
        }

        if lists.isEmpty && !errors.isEmpty {
            throw MusicSourceError.unavailable(errors.joined(separator: "; "))
        }
        let merged = Self.mergeAndRankSearch(keyword: kw, lists: lists, limit: Int(limit))
        return SearchResult(tracks: merged, total: total, page: page, limit: limit, source: "all")
    }

    func getCharts(source: String) async throws -> [ChartInfo] {
        if let p = provider(for: source) {
            return try await p.getCharts()
        }
        var charts: [ChartInfo] = []
        await withTaskGroup(of: [ChartInfo].self) { group in
            for p in allProviders {
                group.addTask { (try? await p.getCharts()) ?? [] }
            }
            for await list in group { charts.append(contentsOf: list) }
        }
        return charts
    }

    func getChartTracks(source: String, chartId: String, page: UInt32 = 1, limit: UInt32 = 50) async throws -> SearchResult {
        guard let p = provider(for: source) else {
            throw MusicSourceError.unavailable("未知音源: \(source)")
        }
        return try await p.getChartTracks(chartId: chartId, page: page, limit: limit)
    }

    func getHotPlaylists(source: String, page: UInt32 = 1, limit: UInt32 = 12) async throws -> [PlaylistSummary] {
        if let p = provider(for: source) {
            return try await p.getHotPlaylists(page: page, limit: limit)
        }
        let perSource = min(max(limit / 2, 6), 20)
        var lists: [[PlaylistSummary]] = []
        await withTaskGroup(of: [PlaylistSummary].self) { group in
            for p in allProviders {
                group.addTask { (try? await p.getHotPlaylists(page: page, limit: perSource)) ?? [] }
            }
            for await list in group where !list.isEmpty { lists.append(list) }
        }
        var merged: [PlaylistSummary] = []
        let maxLen = lists.map(\.count).max() ?? 0
        for idx in 0..<maxLen {
            for list in lists where idx < list.count {
                merged.append(list[idx])
                if merged.count >= Int(limit) { return merged }
            }
        }
        return merged
    }

    func getPlaylistTracks(source: String, playlistId: String) async throws -> PlaylistDetail {
        guard let p = provider(for: source) else {
            throw MusicSourceError.unavailable("未知音源: \(source)")
        }
        return try await p.getPlaylistTracks(playlistId: playlistId)
    }

    func findFallbackCandidates(for track: Track) async -> [Track] {
        let cleanName = cleanMusicText(track.name)
        let cleanArtist = cleanMusicText(track.artist)
        let query: String
        if cleanArtist.isEmpty || Self.isUnknownArtist(cleanArtist) {
            query = cleanName
        } else {
            query = "\(cleanName) \(cleanArtist)".trimmingCharacters(in: .whitespacesAndNewlines)
        }
        guard !query.isEmpty else { return [] }

        let others = allProviders.filter { $0.id.caseInsensitiveCompare(track.source) != .orderedSame }
        var scored: [(score: Int, rank: Int, track: Track)] = []

        await withTaskGroup(of: SearchResult?.self) { group in
            for p in others {
                group.addTask { try? await p.search(keyword: query, page: 1, limit: 10) }
            }
            for await srOpt in group {
                guard let sr = srOpt else { continue }
                let ranked = Self.rankCandidates(target: track, candidates: sr.tracks)
                for (idx, item) in ranked.prefix(2).enumerated() {
                    scored.append((item.score, idx, item.track))
                }
            }
        }
        scored.sort {
            if $0.score != $1.score { return $0.score > $1.score }
            return $0.rank < $1.rank
        }
        return scored.map(\.track)
    }

    func getUrl(track: Track, quality: String) async throws -> StreamInfo {
        if track.source == "local" {
            let localPath = track.extra.objectValue?["filePath"]?.stringValue ?? track.id
            return StreamInfo(
                url: localPath,
                proxyUrl: localPath,
                quality: track.qualities.first ?? "320k",
                source: "local",
                headers: [:],
                cached: false,
                cacheKind: nil
            )
        }

        var errors: [String] = []
        if let p = provider(for: track.source) {
            do {
                let resolved = try await p.getUrl(track: track, quality: quality)
                if !resolved.url.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    return StreamInfo(
                        url: resolved.url,
                        proxyUrl: resolved.url,
                        quality: resolved.quality,
                        source: p.id,
                        headers: resolved.headers,
                        cached: false,
                        cacheKind: nil
                    )
                }
            } catch {
                errors.append("\(p.id): \(error.localizedDescription)")
            }
        }

        let candidates = await findFallbackCandidates(for: track)
        for cand in candidates {
            if let p = provider(for: cand.source) {
                do {
                    let resolved = try await p.getUrl(track: cand, quality: quality)
                    if !resolved.url.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        return StreamInfo(
                            url: resolved.url,
                            proxyUrl: resolved.url,
                            quality: resolved.quality,
                            source: p.id,
                            headers: resolved.headers,
                            cached: false,
                            cacheKind: nil
                        )
                    }
                } catch {
                    errors.append("\(p.id) fallback: \(error.localizedDescription)")
                }
            }
        }

        throw MusicSourceError.unavailable("未能解析 '\(track.name)' 的可用音源：\(errors.joined(separator: " | "))")
    }

    func getLyric(track: Track) async -> LyricData {
        if track.source != "local", let p = provider(for: track.source) {
            if let lyric = try? await p.getLyric(track: track), !lyric.lyric.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                let hasTrans = !(lyric.tlyric?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
                if !hasTrans && Self.needsTranslationEnrichment(lyric.lyric) {
                    if let enriched = await enrichLyricTranslation(for: track, primary: lyric) {
                        return enriched
                    }
                }
                return lyric
            }
        }
        return await searchLyricFallback(for: track)
    }

    private func enrichLyricTranslation(for track: Track, primary: LyricData) async -> LyricData? {
        var candidates = await findFallbackCandidates(for: track)
        guard !candidates.isEmpty else { return nil }
        let order: [String: Int] = ["wy": 0, "tx": 1, "kg": 2]
        candidates.sort { (order[$0.source] ?? 3) < (order[$1.source] ?? 3) }
        for cand in candidates.prefix(4) {
            guard let p = provider(for: cand.source),
                  let fb = try? await p.getLyric(track: cand),
                  let tl = fb.tlyric, !tl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { continue }
            if Self.timestampsAlign(primary.lyric, tl) {
                return LyricData(lyric: primary.lyric, tlyric: tl, rlyric: primary.rlyric ?? fb.rlyric)
            }
            return fb
        }
        return nil
    }

    private func searchLyricFallback(for track: Track) async -> LyricData {
        var candidates = await findFallbackCandidates(for: track)
        let order: [String: Int] = ["wy": 0, "tx": 1, "kg": 2]
        candidates.sort { (order[$0.source] ?? 3) < (order[$1.source] ?? 3) }
        var found: [LyricData] = []
        for cand in candidates.prefix(4) {
            if let p = provider(for: cand.source),
               let lyric = try? await p.getLyric(track: cand),
               !lyric.lyric.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                found.append(lyric)
            }
        }
        if let withTrans = found.first(where: { !($0.tlyric?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true) }) {
            return withTrans
        }
        return found.first ?? LyricData(lyric: "", tlyric: nil, rlyric: nil)
    }

    // MARK: - Search Ranking & Strict Cross-Source Matching

    static func mergeAndRankSearch(keyword: String, lists: [[Track]], limit: Int) -> [Track] {
        let kwClean = cleanMusicText(keyword)
        let kwTokens = kwClean.split(whereSeparator: \.isWhitespace).map { normalizeKey(String($0)) }.filter { !$0.isEmpty }
        let kwFull = normalizeKey(kwClean)

        var seen = Set<String>()
        var candidates: [(tier: Int, row: Int, src: Int, track: Track)] = []
        let maxLen = lists.map(\.count).max() ?? 0

        for rowIdx in 0..<maxLen {
            for (srcIdx, list) in lists.enumerated() where rowIdx < list.count {
                let t = list[rowIdx]
                let key = "\(t.source.lowercased())|\(normalizeKey(t.name))|\(normalizeKey(t.artist))|\(normalizeKey(t.album))"
                if seen.insert(key).inserted {
                    let tier = scoreSearchRelevance(track: t, kwFull: kwFull, kwTokens: kwTokens)
                    candidates.append((tier, rowIdx, srcIdx, t))
                }
            }
        }

        candidates.sort {
            if $0.tier != $1.tier { return $0.tier > $1.tier }
            if $0.row != $1.row { return $0.row < $1.row }
            return $0.src < $1.src
        }
        return Array(candidates.prefix(limit).map(\.track))
    }

    private struct VersionFlags {
        var isLive = false
        var isInstrumental = false
        var isCover = false
        var isRemix = false
        var isSnippetOrMedley = false
    }

    private static func detectVersionFlags(name: String, album: String) -> VersionFlags {
        let n = name.lowercased()
        let a = album.lowercased()
        var f = VersionFlags()
        f.isInstrumental = ["伴奏", "纯音乐", "卡拉ok", "karaoke", "ktv", "instrumental", "inst.", "off vocal", "offvocal", "消音", "无人声"].contains { n.contains($0) }
        f.isCover = ["翻唱", "原唱", "cover", "女声版", "男声版", "童声版", "钢琴版", "吉他版", "古筝版", "二胡版", "笛子版", "小提琴版", "萨克斯", "八音盒", "尤克里里"].contains { n.contains($0) }
        f.isRemix = ["dj", "remix", "bootleg", "mashup", "慢摇", "加速", "倍速", "降调", "升调", "0.8x", "0.9x", "1.1x", "1.2x", "1.3x", "sped up", "slowed"].contains { n.contains($0) }
        f.isSnippetOrMedley = ["片段", "铃声", "串烧", "medley", "试听版"].contains { n.contains($0) } || n.contains("+")
        f.isLive = ["live", "现场", "演唱会", "音乐节", "音乐会", "巡演"].contains { n.contains($0) || a.contains($0) }
        return f
    }

    private static func scoreSearchRelevance(track: Track, kwFull: String, kwTokens: [String]) -> Int {
        guard !kwFull.isEmpty else { return 0 }
        let nameNorm = normalizeKey(track.name)
        let baseName = normalizeKey(stripBracketSuffixes(track.name))
        let artistNorm = normalizeKey(track.artist)
        let flags = detectVersionFlags(name: track.name, album: track.album)
        var score = 0

        if kwTokens.count >= 2 {
            var nameHit = false
            var artistHit = false
            for tok in kwTokens {
                if baseName == tok || nameNorm == tok {
                    nameHit = true; score += 15
                } else if baseName.contains(tok) {
                    nameHit = true; score += 8
                }
                if artistNorm == tok || artistNorm.contains(tok) {
                    artistHit = true; score += 15
                }
            }
            if nameHit && artistHit { score += 25 } else if !artistHit { score -= 20 }
        } else {
            if baseName == kwFull || nameNorm == kwFull { score += 25 }
            else if artistNorm == kwFull { score += 22 }
            else if baseName.contains(kwFull) || artistNorm.contains(kwFull) { score += 10 }
        }

        let kwFlags = detectVersionFlags(name: kwFull, album: "")
        if flags.isCover && !kwFlags.isCover { score -= 30 }
        if flags.isInstrumental && !kwFlags.isInstrumental { score -= 25 }
        if flags.isRemix && !kwFlags.isRemix { score -= 20 }
        if flags.isLive && !kwFlags.isLive { score -= 8 }
        return score / 10
    }

    static func rankCandidates(target: Track, candidates: [Track]) -> [(score: Int, track: Track)] {
        var ranked: [(score: Int, idx: Int, track: Track)] = []
        for (idx, cand) in candidates.enumerated() {
            if let s = matchTrackScore(target: target, cand: cand), s >= 35 {
                ranked.append((s, idx, cand))
            }
        }
        ranked.sort { $0.score != $1.score ? $0.score > $1.score : $0.idx < $1.idx }
        return ranked.map { ($0.score, $0.track) }
    }

    static func matchTrackScore(target: Track, cand: Track) -> Int? {
        let tClean = cleanMusicText(target.name)
        let cClean = cleanMusicText(cand.name)
        let tFull = normalizeKey(tClean)
        let cFull = normalizeKey(cClean)
        guard !tFull.isEmpty && !cFull.isEmpty else { return nil }

        let tFlags = detectVersionFlags(name: tClean, album: target.album)
        let cFlags = detectVersionFlags(name: cClean, album: cand.album)
        if !tFlags.isInstrumental && cFlags.isInstrumental { return nil }
        if !tFlags.isCover && cFlags.isCover { return nil }
        if !tFlags.isRemix && cFlags.isRemix { return nil }
        if !tFlags.isSnippetOrMedley && cFlags.isSnippetOrMedley { return nil }

        let tBase = { let s = normalizeKey(stripBracketSuffixes(tClean)); return s.isEmpty ? tFull : s }()
        let cBase = { let s = normalizeKey(stripBracketSuffixes(cClean)); return s.isEmpty ? cFull : s }()

        var score = 0
        if cFull == tFull { score += 30 }
        else if cBase == tBase { score += 24 }
        else {
            let minLen = min(tBase.count, cBase.count)
            let maxLen = max(tBase.count, cBase.count, 1)
            if minLen >= 2 && (minLen * 100 / maxLen) >= 60 && (cBase.contains(tBase) || tBase.contains(cBase)) {
                score += 14
            } else {
                return nil
            }
        }

        let tArt = cleanMusicText(target.artist)
        let cArt = cleanMusicText(cand.artist)
        if !tArt.isEmpty && !isUnknownArtist(tArt) {
            if cArt.isEmpty || isUnknownArtist(cArt) { return nil }
            let pts = scoreArtistMatch(tArt, cArt)
            if pts <= 0 { return nil }
            score += pts
        }

        if target.durationMs > 0 && cand.durationMs > 0 {
            let diff = target.durationMs > cand.durationMs ? target.durationMs - cand.durationMs : cand.durationMs - target.durationMs
            if diff > 45_000 { return nil }
            if !tFlags.isLive && cFlags.isLive && diff > 15_000 { return nil }
            if diff <= 2_000 { score += 10 }
            else if diff <= 5_000 { score += 6 }
            else if diff <= 12_000 { score += 2 }
            else if diff <= 25_000 { score -= 5 }
            else { score -= 12 }
        }

        if tFlags.isLive == cFlags.isLive { score += 6 }
        else if !tFlags.isLive && cFlags.isLive { score -= 14 }
        else { score -= 8 }

        let tAlb = normalizeKey(cleanMusicText(target.album))
        let cAlb = normalizeKey(cleanMusicText(cand.album))
        if !tAlb.isEmpty && !cAlb.isEmpty && tAlb != "localmusic" {
            if tAlb == cAlb { score += 6 }
            else if tAlb.contains(cAlb) || cAlb.contains(tAlb) { score += 3 }
        }
        return score
    }

    static func isUnknownArtist(_ artist: String) -> Bool {
        let n = normalizeKey(artist)
        return n.isEmpty || ["unknownartist", "unknown", "未知歌手", "未知", "群星", "variousartists"].contains(n)
    }

    private static func scoreArtistMatch(_ t: String, _ c: String) -> Int {
        let tn = normalizeKey(t), cn = normalizeKey(c)
        if tn.isEmpty || cn.isEmpty { return 0 }
        if tn == cn { return 25 }
        let tt = extractArtistTokens(t), ct = extractArtistTokens(c)
        guard !tt.isEmpty && !ct.isEmpty else { return 0 }
        var hits = 0
        for a in tt {
            if ct.contains(where: { b in
                a == b || (min(a.count, b.count) >= 2 && (a.contains(b) || b.contains(a)))
            }) { hits += 1 }
        }
        if hits == 0 { return 0 }
        if hits >= tt.count && hits >= ct.count { return 24 }
        if hits >= tt.count { return 20 }
        return 15
    }

    private static func extractArtistTokens(_ artist: String) -> [String] {
        let delims = CharacterSet(charactersIn: "/&、,，;；|()（）[]")
        var out: [String] = []
        for part in artist.components(separatedBy: delims) {
            let trimmed = part.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { continue }
            let n = normalizeKey(trimmed)
            if !n.isEmpty && !["feat", "ft", "with", "vs"].contains(n) && !out.contains(n) {
                out.append(n)
            }
        }
        return out
    }

    static func stripBracketSuffixes(_ s: String) -> String {
        var out = ""
        var depth = 0
        for ch in s {
            if ch == "(" || ch == "（" || ch == "[" || ch == "【" { depth += 1 }
            else if ch == ")" || ch == "）" || ch == "]" || ch == "】" { if depth > 0 { depth -= 1 } }
            else if depth == 0 { out.append(ch) }
        }
        return out.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    static func normalizeKey(_ s: String) -> String {
        let dropped = Set("()（）[]【】《》-_/&、,，.·:：'\"“”’‘")
        return s.trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased()
            .filter { !$0.isWhitespace && !dropped.contains($0) }
    }

    private static func needsTranslationEnrichment(_ lrc: String) -> Bool {
        var hanzi = 0, kanaOrHangul = 0, latin = 0
        for line in lrc.split(separator: "\n") {
            let text = line.replacingOccurrences(of: #"^\[\d+:\d+(?:\.\d+)?\]"#, with: "", options: .regularExpression)
                .trimmingCharacters(in: .whitespaces)
            if text.isEmpty || text.hasPrefix("作词") || text.hasPrefix("作曲") || text.hasPrefix("编曲") { continue }
            for scalar in text.unicodeScalars {
                let v = scalar.value
                if (0x3040...0x30FF).contains(v) || (0xAC00...0xD7AF).contains(v) { kanaOrHangul += 1 }
                else if (0x4E00...0x9FFF).contains(v) { hanzi += 1 }
                else if (0x41...0x5A).contains(v) || (0x61...0x7A).contains(v) { latin += 1 }
            }
        }
        if kanaOrHangul >= 4 { return true }
        let total = hanzi + latin
        return total >= 16 && latin * 10 >= total * 4
    }

    private static func timestampsAlign(_ primary: String, _ trans: String) -> Bool {
        let p = LrcParser.extractTimestampsMs(primary)
        let t = LrcParser.extractTimestampsMs(trans)
        guard !p.isEmpty && !t.isEmpty else { return false }
        let matched = t.filter { tt in p.contains { abs(Int64($0) - Int64(tt)) <= 800 } }.count
        return matched * 10 >= t.count * 3
    }
}

// MARK: - LRC Parser

enum LrcParser {
    static func parse(lrc: String, tlyric: String?) -> [LyricLine] {
        var transMap: [UInt64: String] = [:]
        if let tlyric, !tlyric.isEmpty {
            for (ms, text) in parseRaw(tlyric) where !text.isEmpty && text != "//" {
                transMap[ms] = text
            }
        }
        let rawMain = parseRaw(lrc).filter { !$0.1.isEmpty }
        var lines: [LyricLine] = []
        if transMap.isEmpty {
            // Merge duplicate-timestamp inline bilingual lines (e.g. English + Chinese on same ms)
            var i = 0
            let sorted = rawMain.sorted { $0.0 < $1.0 }
            while i < sorted.count {
                let (ms, text) = sorted[i]
                if i + 1 < sorted.count && sorted[i + 1].0 == ms && sorted[i + 1].1 != text {
                    lines.append(LyricLine(timeMs: ms, text: text, translation: sorted[i + 1].1))
                    i += 2
                } else {
                    lines.append(LyricLine(timeMs: ms, text: text, translation: nil))
                    i += 1
                }
            }
        } else {
            for (ms, text) in rawMain {
                let trans = transMap[ms] ?? transMap.min(by: {
                    abs(Int64($0.key) - Int64(ms)) < abs(Int64($1.key) - Int64(ms))
                }).flatMap { abs(Int64($0.key) - Int64(ms)) <= 600 ? $0.value : nil }
                lines.append(LyricLine(timeMs: ms, text: text, translation: trans))
            }
            lines.sort { $0.timeMs < $1.timeMs }
        }
        return lines
    }

    static func extractTimestampsMs(_ raw: String) -> [UInt64] {
        parseRaw(raw).map(\.0)
    }

    private static func parseRaw(_ raw: String) -> [(UInt64, String)] {
        var offsetMs: Int64 = 0
        let allLines = raw.components(separatedBy: .newlines)
        for line in allLines {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.lowercased().hasPrefix("[offset:"), trimmed.hasSuffix("]") {
                let inner = trimmed.dropFirst("[offset:".count).dropLast()
                if let parsed = Int64(inner.trimmingCharacters(in: .whitespaces)) {
                    offsetMs = parsed
                }
            }
        }

        var out: [(UInt64, String)] = []
        for line in allLines {
            var rest = line.trimmingCharacters(in: .whitespaces)
            var times: [UInt64] = []
            while rest.hasPrefix("["), let endIdx = rest.firstIndex(of: "]") {
                let tag = String(rest[rest.index(after: rest.startIndex)..<endIdx])
                let parts = tag.split(separator: ":", maxSplits: 1)
                if parts.count == 2,
                   let mins = UInt64(parts[0].trimmingCharacters(in: .whitespaces)),
                   let secs = Double(parts[1].trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ":", with: ".")) {
                    let baseMs = Int64(mins * 60_000) + Int64((secs * 1000.0).rounded())
                    let adjusted = max(0, baseMs - offsetMs)
                    times.append(UInt64(adjusted))
                    rest = String(rest[rest.index(after: endIdx)...]).trimmingCharacters(in: .whitespaces)
                } else {
                    break
                }
            }
            if !times.isEmpty {
                let cleaned = cleanMusicText(rest)
                for ms in times {
                    out.append((ms, cleaned))
                }
            }
        }
        return out
    }
}
