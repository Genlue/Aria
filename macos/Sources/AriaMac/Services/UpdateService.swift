import AppKit
import Foundation

/// Checks GitHub Releases for newer macOS builds, downloads installers with progress, and opens them.
final class UpdateService: Sendable {
    private struct GitHubReleaseAsset: Decodable {
        let name: String?
        let browserDownloadUrl: String?
        let size: UInt64?

        enum CodingKeys: String, CodingKey {
            case name
            case browserDownloadUrl = "browser_download_url"
            case size
        }
    }

    private struct GitHubReleasePayload: Decodable {
        let tagName: String?
        let name: String?
        let body: String?
        let publishedAt: String?
        let htmlUrl: String?
        let assets: [GitHubReleaseAsset]?

        enum CodingKeys: String, CodingKey {
            case tagName = "tag_name"
            case name
            case body
            case publishedAt = "published_at"
            case htmlUrl = "html_url"
            case assets
        }
    }

    private struct WebLatestPayload: Decodable {
        let tagName: String?
        let updateUrl: String?

        enum CodingKeys: String, CodingKey {
            case tagName = "tag_name"
            case updateUrl = "update_url"
        }
    }

    struct AtomReleaseEntry: Sendable, Equatable {
        let tagName: String
        let title: String
        let notes: String
        let publishedAt: String
        let htmlUrl: String
    }

    init() {}

    /// Parses version strings such as `"v1.3.0"` or `"V1.3.0-beta.1+42"` into `(major, minor, patch)`.
    static func parseSemverTuple(_ raw: String) -> (Int, Int, Int)? {
        let core = stripVersionPrefix(raw)
            .split(whereSeparator: { $0 == "-" || $0 == "+" })
            .first
            .map { String($0).trimmingCharacters(in: .whitespacesAndNewlines) } ?? ""
        guard !core.isEmpty else { return nil }

        let parts = core.split(separator: ".", omittingEmptySubsequences: false)
        guard let majorStr = parts.first, let major = Int(majorStr), major >= 0 else { return nil }

        let minor: Int
        if parts.count > 1 {
            guard let m = Int(parts[1]), m >= 0 else { return nil }
            minor = m
        } else {
            minor = 0
        }

        let patch: Int
        if parts.count > 2 {
            guard let p = Int(parts[2]), p >= 0 else { return nil }
            patch = p
        } else {
            patch = 0
        }

        return (major, minor, patch)
    }

    static func isNewerVersion(current: String, latest: String) -> Bool {
        if let curTuple = parseSemverTuple(current), let latestTuple = parseSemverTuple(latest) {
            return curTuple < latestTuple
        }
        return current.trimmingCharacters(in: .whitespacesAndNewlines)
            < latest.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func checkForUpdates() async throws -> UpdateInfo {
        let cur = AriaAppInfo.currentVersion
        let repoSlug = AriaAppInfo.repoSlug
        let apiUrlString = "https://api.github.com/repos/\(repoSlug)/releases/latest"
        let releasesHtml = "\(AriaAppInfo.repoUrl)/releases"
        let userAgent = "Aria-Music-Player/\(cur)"

        var apiErrorMessage: String?

        // Tier 1: GitHub Releases REST API
        if let apiUrl = URL(string: apiUrlString) {
            do {
                let (data, http) = try await performGet(
                    url: apiUrl,
                    headers: [
                        "Accept": "application/vnd.github+json",
                        "User-Agent": userAgent
                    ],
                    timeout: 12
                )
                if (200..<300).contains(http.statusCode) {
                    do {
                        let payload = try JSONDecoder().decode(GitHubReleasePayload.self, from: data)
                        return buildUpdateInfo(from: payload, currentVersion: cur, releasesHtml: releasesHtml)
                    } catch {
                        apiErrorMessage = "解析 GitHub Release 数据失败: \(error.localizedDescription)"
                    }
                } else {
                    apiErrorMessage = "GitHub Releases API 返回 HTTP \(http.statusCode)"
                }
            } catch {
                apiErrorMessage = error.localizedDescription
            }
        }

        // Tier 2: GitHub Web endpoints (avoids api.github.com unauthenticated 403 rate limit)
        do {
            return try await checkViaGitHubWeb(currentVersion: cur, repoSlug: repoSlug, userAgent: userAgent)
        } catch {
            let webErr = error.localizedDescription
            if let apiErr = apiErrorMessage, !apiErr.isEmpty {
                throw MusicSourceError.unavailable("\(apiErr)；\(webErr)")
            }
            throw error
        }
    }

    private func buildUpdateInfo(
        from payload: GitHubReleasePayload,
        currentVersion cur: String,
        releasesHtml: String
    ) -> UpdateInfo {
        let rawTag = (payload.tagName ?? cur).trimmingCharacters(in: .whitespacesAndNewlines)
        let strippedTag = Self.stripVersionPrefix(rawTag)
        let latestVersion = strippedTag.isEmpty ? cur : strippedTag
        let hasUpdate = Self.isNewerVersion(current: cur, latest: latestVersion)

        let releaseName = (payload.name?.trimmingCharacters(in: .whitespacesAndNewlines))
            .flatMap { $0.isEmpty ? nil : $0 } ?? rawTag
        let releaseNotes = (payload.body ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let publishedAt = (payload.publishedAt ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let htmlUrl = (payload.htmlUrl?.trimmingCharacters(in: .whitespacesAndNewlines))
            .flatMap { $0.isEmpty ? nil : $0 } ?? releasesHtml

        let candidates = (payload.assets ?? []).compactMap { asset -> (name: String, downloadUrl: String, size: UInt64)? in
            guard let name = asset.name?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty,
                  let downloadUrl = asset.browserDownloadUrl?.trimmingCharacters(in: .whitespacesAndNewlines), !downloadUrl.isEmpty else {
                return nil
            }
            return (name, downloadUrl, asset.size ?? 0)
        }
        let bestAsset = Self.selectBestMacOSAsset(from: candidates)

        return UpdateInfo(
            currentVersion: cur,
            latestVersion: latestVersion,
            hasUpdate: hasUpdate,
            releaseName: releaseName,
            releaseNotes: releaseNotes,
            publishedAt: publishedAt,
            htmlUrl: htmlUrl,
            assetName: bestAsset?.name,
            downloadUrl: bestAsset?.downloadUrl,
            assetSize: bestAsset?.size ?? 0
        )
    }

    private func noReleaseUpdateInfo(currentVersion cur: String, releasesHtml: String) -> UpdateInfo {
        UpdateInfo(
            currentVersion: cur,
            latestVersion: cur,
            hasUpdate: false,
            releaseName: "",
            releaseNotes: "仓库暂未发布 Release 版本",
            publishedAt: "",
            htmlUrl: releasesHtml,
            assetName: nil,
            downloadUrl: nil,
            assetSize: 0
        )
    }

    private func checkViaGitHubWeb(
        currentVersion cur: String,
        repoSlug: String,
        userAgent: String
    ) async throws -> UpdateInfo {
        let releasesHtml = "https://github.com/\(repoSlug)/releases"
        let latestWebUrlString = "https://github.com/\(repoSlug)/releases/latest"
        let atomUrlString = "https://github.com/\(repoSlug)/releases.atom"

        var resolvedTag: String?
        var atomEntries: [AtomReleaseEntry]?

        if let latestWebUrl = URL(string: latestWebUrlString) {
            if let (data, http) = try? await performGet(
                url: latestWebUrl,
                headers: [
                    "Accept": "application/json, text/html;q=0.9, */*;q=0.8",
                    "User-Agent": userAgent
                ],
                timeout: 12
            ), (200..<300).contains(http.statusCode) {
                let body = String(data: data, encoding: .utf8) ?? ""
                let finalUrl = http.url?.absoluteString ?? ""
                if Self.isNoReleasesWebResponse(body: body, finalUrl: finalUrl) {
                    return noReleaseUpdateInfo(currentVersion: cur, releasesHtml: releasesHtml)
                }
                resolvedTag = Self.extractTagFromWebLatest(data: data, body: body, finalUrl: finalUrl, repoSlug: repoSlug)
            }
        }

        if resolvedTag == nil || resolvedTag?.isEmpty == true {
            guard let atomUrl = URL(string: atomUrlString) else {
                throw MusicSourceError.invalidResponse("无效的更新检查地址")
            }
            let (atomData, atomHttp) = try await performGet(
                url: atomUrl,
                headers: [
                    "Accept": "application/atom+xml, application/xml, text/xml;q=0.9, */*;q=0.8",
                    "User-Agent": userAgent
                ],
                timeout: 10
            )
            guard (200..<300).contains(atomHttp.statusCode) else {
                throw MusicSourceError.httpError(atomHttp.statusCode, "GitHub Releases 页面返回 HTTP \(atomHttp.statusCode)")
            }
            let atomXml = String(data: atomData, encoding: .utf8) ?? ""
            let parsedAtom = Self.parseReleasesAtom(xml: atomXml, repoSlug: repoSlug)
            atomEntries = parsedAtom
            guard let first = parsedAtom.first else {
                return noReleaseUpdateInfo(currentVersion: cur, releasesHtml: releasesHtml)
            }
            resolvedTag = first.tagName
        }

        guard let rawTag = resolvedTag?.trimmingCharacters(in: .whitespacesAndNewlines), !rawTag.isEmpty else {
            return noReleaseUpdateInfo(currentVersion: cur, releasesHtml: releasesHtml)
        }

        let encodedTag = Self.encodePathSegment(rawTag)
        let tagHtmlUrl = "https://github.com/\(repoSlug)/releases/tag/\(encodedTag)"
        let strippedTag = Self.stripVersionPrefix(rawTag)
        let latestVersion = strippedTag.isEmpty ? cur : strippedTag
        let hasUpdate = Self.isNewerVersion(current: cur, latest: latestVersion)

        var candidates: [(name: String, downloadUrl: String, size: UInt64)] = []
        if let assetsUrl = URL(string: "https://github.com/\(repoSlug)/releases/expanded_assets/\(encodedTag)"),
           let (assetsData, assetsHttp) = try? await performGet(
               url: assetsUrl,
               headers: [
                   "Accept": "text/html, */*",
                   "X-Requested-With": "XMLHttpRequest",
                   "User-Agent": userAgent
               ],
               timeout: 12
           ),
           (200..<300).contains(assetsHttp.statusCode),
           let assetsHtml = String(data: assetsData, encoding: .utf8) {
            candidates = Self.parseExpandedAssetsHtml(html: assetsHtml, repoSlug: repoSlug)
        }

        let bestAsset = Self.selectBestMacOSAsset(from: candidates)

        if atomEntries == nil, let atomUrl = URL(string: atomUrlString) {
            if let (atomData, atomHttp) = try? await performGet(
                url: atomUrl,
                headers: [
                    "Accept": "application/atom+xml, application/xml, text/xml;q=0.9, */*;q=0.8",
                    "User-Agent": userAgent
                ],
                timeout: 8
            ), (200..<300).contains(atomHttp.statusCode),
               let atomXml = String(data: atomData, encoding: .utf8) {
                atomEntries = Self.parseReleasesAtom(xml: atomXml, repoSlug: repoSlug)
            }
        }

        let matchingEntry = atomEntries?.first(where: { $0.tagName.caseInsensitiveCompare(rawTag) == .orderedSame })
        let releaseName = matchingEntry.flatMap { $0.title.isEmpty ? nil : $0.title } ?? rawTag
        let releaseNotes = matchingEntry?.notes ?? ""
        let publishedAt = matchingEntry?.publishedAt ?? ""
        let htmlUrl = matchingEntry.flatMap { $0.htmlUrl.isEmpty ? nil : $0.htmlUrl } ?? tagHtmlUrl

        return UpdateInfo(
            currentVersion: cur,
            latestVersion: latestVersion,
            hasUpdate: hasUpdate,
            releaseName: releaseName,
            releaseNotes: releaseNotes,
            publishedAt: publishedAt,
            htmlUrl: htmlUrl,
            assetName: bestAsset?.name,
            downloadUrl: bestAsset?.downloadUrl,
            assetSize: bestAsset?.size ?? 0
        )
    }

    private func performGet(
        url: URL,
        headers: [String: String],
        timeout: TimeInterval
    ) async throws -> (Data, HTTPURLResponse) {
        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        req.timeoutInterval = timeout
        for (k, v) in headers {
            req.setValue(v, forHTTPHeaderField: k)
        }

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await URLSession.shared.data(for: req)
        } catch {
            throw MusicSourceError.unavailable("检查更新网络请求失败: \(error.localizedDescription)")
        }

        guard let http = response as? HTTPURLResponse else {
            throw MusicSourceError.invalidResponse("非 HTTP 响应")
        }
        return (data, http)
    }

    static func isNoReleasesWebResponse(body: String, finalUrl: String) -> Bool {
        let trimmedUrl = finalUrl.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        if trimmedUrl.lowercased().hasSuffix("/releases") {
            return true
        }
        return body.contains("releasesIndexRoute")
            || body.contains("There aren’t any releases here")
            || body.contains("There aren't any releases here")
    }

    static func extractTagFromWebLatest(
        data: Data,
        body: String,
        finalUrl: String,
        repoSlug: String
    ) -> String? {
        if let decoded = try? JSONDecoder().decode(WebLatestPayload.self, from: data) {
            if let tag = decoded.tagName?.trimmingCharacters(in: .whitespacesAndNewlines), !tag.isEmpty {
                return tag
            }
            if let updateUrl = decoded.updateUrl,
               let tag = extractTagFromPath(updateUrl, repoSlug: repoSlug) {
                return tag
            }
        }
        if let tag = extractTagFromPath(finalUrl, repoSlug: repoSlug) {
            return tag
        }
        let escapedSlug = NSRegularExpression.escapedPattern(for: repoSlug)
        let pattern = "/\(escapedSlug)/releases/(?:tag|expanded_assets)/([^\"/?#<\\s\\\\]+)"
        if let tag = firstCaptureGroup(pattern: pattern, in: body) {
            let decodedTag = tag.removingPercentEncoding ?? tag
            return decodedTag.isEmpty ? nil : decodedTag
        }
        return nil
    }

    static func parseExpandedAssetsHtml(
        html: String,
        repoSlug: String
    ) -> [(name: String, downloadUrl: String, size: UInt64)] {
        let escapedSlug = NSRegularExpression.escapedPattern(for: repoSlug)
        let liPattern = "<li\\b[^>]*>([\\s\\S]*?)</li>"
        let linkPattern = "href=\"((?:https://github\\.com)?/\(escapedSlug)/releases/download/[^\"]+)\""
        let sizePattern = ">(\\d+(?:\\.\\d+)?)\\s*(Bytes|KiB|MiB|GiB|KB|MB|GB|B)<"

        var results: [(name: String, downloadUrl: String, size: UInt64)] = []
        var seenUrls = Set<String>()

        for liMatch in allMatches(pattern: liPattern, in: html, options: [.caseInsensitive, .dotMatchesLineSeparators]) {
            let block = liMatch.group(1)
            guard let linkMatch = firstMatch(pattern: linkPattern, in: block, options: [.caseInsensitive]) else {
                continue
            }
            let rawHref = linkMatch.group(1).trimmingCharacters(in: .whitespacesAndNewlines)
            let fullUrl = rawHref.hasPrefix("/") ? "https://github.com\(rawHref)" : rawHref
            guard seenUrls.insert(fullUrl).inserted else { continue }

            guard let name = assetFileName(from: fullUrl) else { continue }

            let afterLinkStart = linkMatch.range.location + linkMatch.range.length
            let nsBlock = block as NSString
            let tail = afterLinkStart <= nsBlock.length ? nsBlock.substring(from: afterLinkStart) : ""
            let sizeBytes: UInt64
            if let sizeMatch = firstMatch(pattern: sizePattern, in: tail, options: [.caseInsensitive]) {
                sizeBytes = parseHumanByteSize(number: sizeMatch.group(1), unit: sizeMatch.group(2))
            } else {
                sizeBytes = 0
            }

            results.append((name: name, downloadUrl: fullUrl, size: sizeBytes))
        }

        if results.isEmpty {
            for linkMatch in allMatches(pattern: linkPattern, in: html, options: [.caseInsensitive]) {
                let rawHref = linkMatch.group(1).trimmingCharacters(in: .whitespacesAndNewlines)
                let fullUrl = rawHref.hasPrefix("/") ? "https://github.com\(rawHref)" : rawHref
                guard seenUrls.insert(fullUrl).inserted else { continue }
                if let name = assetFileName(from: fullUrl) {
                    results.append((name: name, downloadUrl: fullUrl, size: 0))
                }
            }
        }

        return results
    }

    static func parseReleasesAtom(xml: String, repoSlug: String) -> [AtomReleaseEntry] {
        let entryPattern = "<entry\\b[^>]*>([\\s\\S]*?)</entry>"
        let linkPattern = "<link\\b[^>]*href=\"([^\"]+)\"[^>]*/?>"
        let titlePattern = "<title\\b[^>]*>([\\s\\S]*?)</title>"
        let updatedPattern = "<updated\\b[^>]*>([\\s\\S]*?)</updated>"
        let contentPattern = "<content\\b[^>]*>([\\s\\S]*?)</content>"

        var entries: [AtomReleaseEntry] = []
        for entryMatch in allMatches(pattern: entryPattern, in: xml, options: [.caseInsensitive, .dotMatchesLineSeparators]) {
            let block = entryMatch.group(1)
            let href = firstCaptureGroup(pattern: linkPattern, in: block, options: [.caseInsensitive])?
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            guard let tag = extractTagFromPath(href, repoSlug: repoSlug) else { continue }

            let rawTitle = firstCaptureGroup(pattern: titlePattern, in: block, options: [.caseInsensitive, .dotMatchesLineSeparators]) ?? ""
            let title = unescapeHtmlEntities(rawTitle).trimmingCharacters(in: .whitespacesAndNewlines)
            let publishedAt = firstCaptureGroup(pattern: updatedPattern, in: block, options: [.caseInsensitive, .dotMatchesLineSeparators])?
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let rawContent = firstCaptureGroup(pattern: contentPattern, in: block, options: [.caseInsensitive, .dotMatchesLineSeparators]) ?? ""
            let notes = htmlToPlainText(unescapeHtmlEntities(rawContent))
            let fullUrl = href.hasPrefix("/") ? "https://github.com\(href)" : href

            entries.append(
                AtomReleaseEntry(
                    tagName: tag,
                    title: title,
                    notes: notes,
                    publishedAt: publishedAt,
                    htmlUrl: fullUrl
                )
            )
        }
        return entries
    }

    private static func extractTagFromPath(_ urlOrPath: String, repoSlug: String) -> String? {
        let escapedSlug = NSRegularExpression.escapedPattern(for: repoSlug)
        let pattern = "/\(escapedSlug)/releases/tag/([^/?#\\s\"']+)"
        guard let raw = firstCaptureGroup(pattern: pattern, in: urlOrPath, options: [.caseInsensitive]) else {
            return nil
        }
        let decoded = raw.removingPercentEncoding ?? raw
        return decoded.isEmpty ? nil : decoded
    }

    private static func assetFileName(from urlString: String) -> String? {
        let clean = urlString.split(separator: "?", maxSplits: 1).first
            .map { String($0).split(separator: "#", maxSplits: 1).first.map(String.init) ?? "" } ?? ""
        guard let last = clean.split(separator: "/").last else { return nil }
        let raw = String(last)
        let decoded = (raw.removingPercentEncoding ?? raw).trimmingCharacters(in: .whitespacesAndNewlines)
        return decoded.isEmpty ? nil : decoded
    }

    static func parseHumanByteSize(number: String, unit: String) -> UInt64 {
        guard let val = Double(number), val >= 0 else { return 0 }
        let mult: Double
        switch unit.lowercased() {
        case "b", "bytes": mult = 1
        case "kb", "kib": mult = 1024
        case "mb", "mib": mult = 1024 * 1024
        case "gb", "gib": mult = 1024 * 1024 * 1024
        default: mult = 1
        }
        let bytes = val * mult
        guard bytes.isFinite, bytes >= 0, bytes < Double(UInt64.max) else { return 0 }
        return UInt64(bytes)
    }

    private static func encodePathSegment(_ segment: String) -> String {
        var allowed = CharacterSet.urlPathAllowed
        allowed.remove(charactersIn: "/?#")
        return segment.addingPercentEncoding(withAllowedCharacters: allowed) ?? segment
    }

    private static func unescapeHtmlEntities(_ input: String) -> String {
        input
            .replacingOccurrences(of: "&lt;", with: "<")
            .replacingOccurrences(of: "&gt;", with: ">")
            .replacingOccurrences(of: "&quot;", with: "\"")
            .replacingOccurrences(of: "&#39;", with: "'")
            .replacingOccurrences(of: "&apos;", with: "'")
            .replacingOccurrences(of: "&nbsp;", with: " ")
            .replacingOccurrences(of: "&amp;", with: "&")
    }

    private static func htmlToPlainText(_ html: String) -> String {
        var s = regexReplace(pattern: "<br\\s*/?>", in: html, with: "\n", options: [.caseInsensitive])
        s = regexReplace(pattern: "</(?:p|div|li|h[1-6]|tr)>", in: s, with: "\n", options: [.caseInsensitive])
        s = regexReplace(pattern: "<li\\b[^>]*>", in: s, with: "• ", options: [.caseInsensitive])
        s = regexReplace(pattern: "<[^>]+>", in: s, with: "", options: [])
        s = unescapeHtmlEntities(s)
        let lines = s.components(separatedBy: .newlines).map {
            $0.replacingOccurrences(of: "\\s+$", with: "", options: .regularExpression)
        }
        let joined = lines.joined(separator: "\n")
        return regexReplace(pattern: "\\n{3,}", in: joined, with: "\n\n", options: [])
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private struct RegexMatch {
        let range: NSRange
        let text: NSString
        let result: NSTextCheckingResult

        func group(_ idx: Int) -> String {
            guard idx < result.numberOfRanges else { return "" }
            let r = result.range(at: idx)
            guard r.location != NSNotFound else { return "" }
            return text.substring(with: r)
        }
    }

    private static func firstMatch(
        pattern: String,
        in input: String,
        options: NSRegularExpression.Options = []
    ) -> RegexMatch? {
        guard let regex = try? NSRegularExpression(pattern: pattern, options: options) else { return nil }
        let ns = input as NSString
        guard let res = regex.firstMatch(in: input, range: NSRange(location: 0, length: ns.length)) else {
            return nil
        }
        return RegexMatch(range: res.range, text: ns, result: res)
    }

    private static func allMatches(
        pattern: String,
        in input: String,
        options: NSRegularExpression.Options = []
    ) -> [RegexMatch] {
        guard let regex = try? NSRegularExpression(pattern: pattern, options: options) else { return [] }
        let ns = input as NSString
        return regex.matches(in: input, range: NSRange(location: 0, length: ns.length))
            .map { RegexMatch(range: $0.range, text: ns, result: $0) }
    }

    private static func firstCaptureGroup(
        pattern: String,
        in input: String,
        options: NSRegularExpression.Options = []
    ) -> String? {
        firstMatch(pattern: pattern, in: input, options: options)?.group(1)
    }

    private static func regexReplace(
        pattern: String,
        in input: String,
        with template: String,
        options: NSRegularExpression.Options = []
    ) -> String {
        guard let regex = try? NSRegularExpression(pattern: pattern, options: options) else { return input }
        let ns = input as NSString
        return regex.stringByReplacingMatches(
            in: input,
            range: NSRange(location: 0, length: ns.length),
            withTemplate: template
        )
    }

    func downloadUpdate(
        from urlString: String,
        assetName: String?,
        onProgress: @escaping @Sendable (Double) -> Void
    ) async throws -> URL {
        let trimmedUrl = urlString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmedUrl),
              let scheme = url.scheme?.lowercased(),
              scheme == "https" || scheme == "http" else {
            throw MusicSourceError.invalidResponse("无效的更新安装包下载链接")
        }

        let fm = FileManager.default
        let updateDir = try Self.resolveUpdateDirectory(fileManager: fm)
        let finalName = Self.sanitizedInstallerFileName(assetName: assetName, url: url)
        let targetUrl = updateDir.appendingPathComponent(finalName)
        let partUrl = updateDir.appendingPathComponent("\(finalName).part")

        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        req.timeoutInterval = 300
        req.setValue("Aria-Music-Player/\(AriaAppInfo.currentVersion)", forHTTPHeaderField: "User-Agent")

        let asyncBytes: URLSession.AsyncBytes
        let response: URLResponse
        do {
            (asyncBytes, response) = try await URLSession.shared.bytes(for: req)
        } catch {
            throw MusicSourceError.unavailable("下载更新安装包失败: \(error.localizedDescription)")
        }

        guard let http = response as? HTTPURLResponse else {
            throw MusicSourceError.invalidResponse("非 HTTP 响应")
        }
        guard (200..<300).contains(http.statusCode) else {
            throw MusicSourceError.httpError(http.statusCode, "下载更新包返回 HTTP \(http.statusCode)")
        }

        let expectedLength = http.expectedContentLength

        try? fm.removeItem(at: partUrl)
        guard fm.createFile(atPath: partUrl.path, contents: nil) else {
            throw MusicSourceError.unavailable("无法创建临时安装包文件: \(partUrl.path)")
        }

        let fileHandle: FileHandle
        do {
            fileHandle = try FileHandle(forWritingTo: partUrl)
        } catch {
            try? fm.removeItem(at: partUrl)
            throw MusicSourceError.unavailable("无法打开临时安装包文件: \(error.localizedDescription)")
        }

        var handleClosed = false
        onProgress(0.0)

        do {
            let chunkSize = 65_536
            var buffer: [UInt8] = []
            buffer.reserveCapacity(chunkSize)
            var written: UInt64 = 0
            var lastReportedProgress = 0.0

            for try await byte in asyncBytes {
                buffer.append(byte)
                if buffer.count >= chunkSize {
                    try fileHandle.write(contentsOf: buffer)
                    written += UInt64(buffer.count)
                    buffer.removeAll(keepingCapacity: true)
                    if expectedLength > 0 {
                        let progress = min(1.0, Double(written) / Double(expectedLength))
                        if progress - lastReportedProgress >= 0.005 {
                            lastReportedProgress = progress
                            onProgress(progress)
                        }
                    }
                }
            }

            if !buffer.isEmpty {
                try fileHandle.write(contentsOf: buffer)
                written += UInt64(buffer.count)
                buffer.removeAll(keepingCapacity: false)
            }

            try fileHandle.synchronize()
            try fileHandle.close()
            handleClosed = true

            guard written >= 32 * 1024 else {
                try? fm.removeItem(at: partUrl)
                throw MusicSourceError.invalidResponse("下载的安装包体积异常 (\(written) bytes)")
            }

            if expectedLength > 0 && written != UInt64(expectedLength) {
                try? fm.removeItem(at: partUrl)
                throw MusicSourceError.invalidResponse("安装包下载不完整 (\(written) / \(expectedLength) bytes)")
            }

            if fm.fileExists(atPath: targetUrl.path) {
                try fm.removeItem(at: targetUrl)
            }
            try fm.moveItem(at: partUrl, to: targetUrl)
            onProgress(1.0)
            return targetUrl
        } catch {
            if !handleClosed {
                try? fileHandle.close()
            }
            try? fm.removeItem(at: partUrl)
            throw error
        }
    }

    static func openDownloadedUpdate(at fileUrl: URL) {
        NSWorkspace.shared.open(fileUrl)
    }

    static func openDownloadedUpdateAndQuit(
        at fileUrl: URL,
        prepareQuit: @escaping @MainActor @Sendable () -> Void
    ) {
        let config = NSWorkspace.OpenConfiguration()
        config.activates = true
        NSWorkspace.shared.open(fileUrl, configuration: config) { _, _ in
            Task { @MainActor in
                prepareQuit()
                try? await Task.sleep(for: .milliseconds(700))
                NSApplication.shared.terminate(nil)
            }
        }
    }

    static var canSelfInstallRunningBundle: Bool {
        Bundle.main.bundleURL.pathExtension.lowercased() == "app"
    }

    /// Mounts a downloaded `.dmg` silently (`-nobrowse`), copies `Aria.app` out via `ditto`,
    /// immediately detaches the virtual disk so no leftover `.dmg` volume remains, removes the
    /// downloaded installer file, and schedules an atomic replace + relaunch after the current
    /// process terminates.
    static func installDownloadedUpdateAndRelaunch(
        from installerUrl: URL,
        prepareQuit: @escaping @MainActor @Sendable () -> Void
    ) async throws {
        guard canSelfInstallRunningBundle else {
            await MainActor.run {
                openDownloadedUpdateAndQuit(at: installerUrl, prepareQuit: prepareQuit)
            }
            return
        }

        let currentBundle = Bundle.main.bundleURL.standardizedFileURL
        let targetAppUrl: URL
        if currentBundle.path.hasPrefix("/Volumes/") {
            targetAppUrl = URL(fileURLWithPath: "/Applications/Aria.app")
        } else {
            targetAppUrl = currentBundle
        }

        let (stageDir, stagedApp) = try await Task.detached(priority: .userInitiated) {
            try stageAppBundle(from: installerUrl)
        }.value

        let fm = FileManager.default
        let scriptUrl = stageDir.appendingPathComponent("install.sh")
        let script = """
        #!/bin/sh
        set -u
        OLD_PID="$1"
        STAGED_APP="$2"
        TARGET_APP="$3"
        STAGE_DIR="$4"

        i=0
        while kill -0 "$OLD_PID" 2>/dev/null && [ "$i" -lt 150 ]; do
          sleep 0.1
          i=$((i + 1))
        done
        sleep 0.25

        BACKUP="${TARGET_APP}.aria-update-bak"
        rm -rf "$BACKUP"
        if [ -e "$TARGET_APP" ]; then
          mv "$TARGET_APP" "$BACKUP" || exit 1
        fi

        if mv "$STAGED_APP" "$TARGET_APP"; then
          rm -rf "$BACKUP"
        else
          if [ -e "$BACKUP" ]; then
            mv "$BACKUP" "$TARGET_APP"
          fi
          exit 1
        fi

        xattr -dr com.apple.quarantine "$TARGET_APP" 2>/dev/null || true
        rm -rf "$STAGE_DIR"
        open -n "$TARGET_APP"
        """
        try script.write(to: scriptUrl, atomically: true, encoding: .utf8)
        try fm.setAttributes([.posixPermissions: 0o755], ofItemAtPath: scriptUrl.path)

        let parentDir = targetAppUrl.deletingLastPathComponent()
        let parentWritable = fm.isWritableFile(atPath: parentDir.path)
        let appWritable = !fm.fileExists(atPath: targetAppUrl.path) || fm.isWritableFile(atPath: targetAppUrl.path)
        let currentPid = String(ProcessInfo.processInfo.processIdentifier)

        if parentWritable && appWritable {
            let proc = Process()
            proc.executableURL = URL(fileURLWithPath: "/bin/sh")
            proc.arguments = [
                "-c",
                "nohup \"$1\" \"$2\" \"$3\" \"$4\" \"$5\" >/dev/null 2>&1 &",
                "aria-updater",
                scriptUrl.path,
                currentPid,
                stagedApp.path,
                targetAppUrl.path,
                stageDir.path,
            ]
            proc.standardInput = FileHandle.nullDevice
            proc.standardOutput = FileHandle.nullDevice
            proc.standardError = FileHandle.nullDevice
            try proc.run()
        } else {
            let shellCmd = [
                shellQuote(scriptUrl.path),
                shellQuote(currentPid),
                shellQuote(stagedApp.path),
                shellQuote(targetAppUrl.path),
                shellQuote(stageDir.path),
            ].joined(separator: " ")
            let appleScriptSource = "do shell script \"nohup \(escapeAppleScript(shellCmd)) >/dev/null 2>&1 &\" with administrator privileges"
            var errorDict: NSDictionary?
            let appleScript = NSAppleScript(source: appleScriptSource)
            let result = appleScript?.executeAndReturnError(&errorDict)
            if result == nil {
                try? fm.removeItem(at: stageDir)
                let errMsg = (errorDict?[NSAppleScript.errorMessage] as? String) ?? "未获得管理员权限"
                throw MusicSourceError.unavailable("自动替换需要权限：\(errMsg)")
            }
        }

        // Remove the downloaded DMG/ZIP now that the staged .app is verified and ready
        try? fm.removeItem(at: installerUrl)

        await MainActor.run {
            prepareQuit()
            NSApplication.shared.terminate(nil)
        }
    }

    private static func stageAppBundle(from installerUrl: URL) throws -> (stageDir: URL, stagedApp: URL) {
        let fm = FileManager.default
        let stageDir = fm.temporaryDirectory.appendingPathComponent("AriaUpdateStage-\(UUID().uuidString)", isDirectory: true)
        try fm.createDirectory(at: stageDir, withIntermediateDirectories: true)

        let ext = installerUrl.pathExtension.lowercased()
        if ext == "zip" {
            let unzipResult = try runProcess(
                "/usr/bin/ditto",
                arguments: ["-x", "-k", installerUrl.path, stageDir.path]
            )
            guard unzipResult.status == 0 else {
                try? fm.removeItem(at: stageDir)
                throw MusicSourceError.unavailable("解压更新包失败：\(unzipResult.stderr)")
            }
            guard let appUrl = findAppBundle(in: stageDir, fileManager: fm) else {
                try? fm.removeItem(at: stageDir)
                throw MusicSourceError.invalidResponse("更新包中未找到 Aria.app")
            }
            return (stageDir, appUrl)
        }

        // Default: DMG silent mount -> ditto -> immediate detach
        let mountPoint = fm.temporaryDirectory.appendingPathComponent("AriaUpdateMount-\(UUID().uuidString)", isDirectory: true)
        try fm.createDirectory(at: mountPoint, withIntermediateDirectories: true)

        var mounted = false
        defer {
            if mounted {
                _ = try? runProcess("/usr/bin/hdiutil", arguments: ["detach", mountPoint.path, "-force"])
            }
            try? fm.removeItem(at: mountPoint)
        }

        let attachResult = try runProcess(
            "/usr/bin/hdiutil",
            arguments: [
                "attach",
                installerUrl.path,
                "-nobrowse",
                "-readonly",
                "-noverify",
                "-noautoopen",
                "-mountpoint",
                mountPoint.path,
            ]
        )
        guard attachResult.status == 0 else {
            try? fm.removeItem(at: stageDir)
            throw MusicSourceError.unavailable("挂载更新镜像失败：\(attachResult.stderr)")
        }
        mounted = true

        guard let sourceApp = findAppBundle(in: mountPoint, fileManager: fm) else {
            try? fm.removeItem(at: stageDir)
            throw MusicSourceError.invalidResponse("更新镜像中未找到 Aria.app")
        }

        let stagedApp = stageDir.appendingPathComponent(sourceApp.lastPathComponent, isDirectory: true)
        let copyResult = try runProcess(
            "/usr/bin/ditto",
            arguments: [sourceApp.path, stagedApp.path]
        )
        guard copyResult.status == 0,
              fm.fileExists(atPath: stagedApp.appendingPathComponent("Contents/Info.plist").path) else {
            try? fm.removeItem(at: stageDir)
            throw MusicSourceError.unavailable("提取新版 Aria.app 失败：\(copyResult.stderr)")
        }

        // Detach immediately inside the helper before returning so no disk remains mounted
        _ = try? runProcess("/usr/bin/hdiutil", arguments: ["detach", mountPoint.path, "-force"])
        mounted = false
        return (stageDir, stagedApp)
    }

    private static func findAppBundle(in directory: URL, fileManager fm: FileManager) -> URL? {
        let preferred = directory.appendingPathComponent("Aria.app", isDirectory: true)
        if fm.fileExists(atPath: preferred.appendingPathComponent("Contents/Info.plist").path) {
            return preferred
        }
        guard let items = try? fm.contentsOfDirectory(
            at: directory,
            includingPropertiesForKeys: nil,
            options: [.skipsHiddenFiles]
        ) else {
            return nil
        }
        return items.first { url in
            url.pathExtension.lowercased() == "app" &&
            fm.fileExists(atPath: url.appendingPathComponent("Contents/Info.plist").path)
        }
    }

    private static func runProcess(_ executable: String, arguments: [String]) throws -> (status: Int32, stdout: String, stderr: String) {
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: executable)
        proc.arguments = arguments
        let outPipe = Pipe()
        let errPipe = Pipe()
        proc.standardOutput = outPipe
        proc.standardError = errPipe
        try proc.run()
        proc.waitUntilExit()
        let outStr = String(data: outPipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
        let errStr = String(data: errPipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
        return (proc.terminationStatus, outStr.trimmingCharacters(in: .whitespacesAndNewlines), errStr.trimmingCharacters(in: .whitespacesAndNewlines))
    }

    private static func shellQuote(_ value: String) -> String {
        "'\(value.replacingOccurrences(of: "'", with: "'\\''"))'"
    }

    private static func escapeAppleScript(_ value: String) -> String {
        value
            .replacingOccurrences(of: "\\", with: "\\\\")
            .replacingOccurrences(of: "\"", with: "\\\"")
    }

    @discardableResult
    static func openReleasePage(_ urlString: String) -> Bool {
        let trimmed = urlString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(),
              scheme == "https" || scheme == "http" else {
            return false
        }
        return NSWorkspace.shared.open(url)
    }

    static func selectBestMacOSAsset(
        from assets: [(name: String, downloadUrl: String, size: UInt64)]
    ) -> (name: String, downloadUrl: String, size: UInt64)? {
        var best: (priority: Int, asset: (name: String, downloadUrl: String, size: UInt64))?

        for asset in assets {
            let lower = asset.name.lowercased()
            let priority: Int
            if lower.contains("macos") && lower.hasSuffix(".dmg") {
                priority = 3
            } else if lower.hasSuffix(".dmg") {
                priority = 2
            } else if (lower.contains("macos") && lower.hasSuffix(".zip")) || lower.hasSuffix(".pkg") {
                priority = 1
            } else {
                continue
            }

            if best == nil || priority > best!.priority {
                best = (priority, asset)
            }
        }

        return best?.asset
    }

    // MARK: - Helpers

    private static func stripVersionPrefix(_ raw: String) -> String {
        var trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        while trimmed.hasPrefix("v") || trimmed.hasPrefix("V") {
            trimmed.removeFirst()
        }
        return trimmed
    }

    private static func resolveUpdateDirectory(fileManager fm: FileManager) throws -> URL {
        if let downloadsDir = fm.urls(for: .downloadsDirectory, in: .userDomainMask).first {
            let preferred = downloadsDir.appendingPathComponent("AriaUpdate", isDirectory: true)
            if (try? fm.createDirectory(at: preferred, withIntermediateDirectories: true)) != nil {
                return preferred
            }
        }
        let fallback = fm.temporaryDirectory.appendingPathComponent("AriaUpdate", isDirectory: true)
        try fm.createDirectory(at: fallback, withIntermediateDirectories: true)
        return fallback
    }

    private static func sanitizedInstallerFileName(assetName: String?, url: URL) -> String {
        let rawName: String
        if let candidate = assetName?.trimmingCharacters(in: .whitespacesAndNewlines), !candidate.isEmpty {
            rawName = candidate
        } else {
            let last = url.lastPathComponent.trimmingCharacters(in: .whitespacesAndNewlines)
            rawName = (!last.isEmpty && last != "/") ? last : "Aria-macOS.dmg"
        }

        let safe = String(rawName.map { ch in
            if ch.isASCII && (ch.isLetter || ch.isNumber || ch == "." || ch == "-" || ch == "_") {
                return ch
            }
            return "_"
        })

        let nonEmpty = (safe.isEmpty || safe == "." || safe == "..") ? "Aria-macOS.dmg" : safe
        let lower = nonEmpty.lowercased()
        if lower.hasSuffix(".dmg") || lower.hasSuffix(".zip") || lower.hasSuffix(".pkg") {
            return nonEmpty
        }
        return "\(nonEmpty).dmg"
    }
}
