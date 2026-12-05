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
        let apiUrlString = "https://api.github.com/repos/\(AriaAppInfo.repoSlug)/releases/latest"
        let releasesHtml = "\(AriaAppInfo.repoUrl)/releases"

        guard let apiUrl = URL(string: apiUrlString) else {
            throw MusicSourceError.invalidResponse("无效的更新检查地址")
        }

        var req = URLRequest(url: apiUrl)
        req.httpMethod = "GET"
        req.timeoutInterval = 12
        req.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        req.setValue("Aria-Music-Player/\(cur)", forHTTPHeaderField: "User-Agent")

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

        if http.statusCode == 404 {
            return UpdateInfo(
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

        guard (200..<300).contains(http.statusCode) else {
            throw MusicSourceError.httpError(http.statusCode, "GitHub Releases API 返回 HTTP \(http.statusCode)")
        }

        let payload: GitHubReleasePayload
        do {
            payload = try JSONDecoder().decode(GitHubReleasePayload.self, from: data)
        } catch {
            throw MusicSourceError.invalidResponse("解析 GitHub Release 数据失败: \(error.localizedDescription)")
        }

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
