package com.aria.music.data

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import java.net.URLEncoder
import java.nio.charset.StandardCharsets

data class AndroidUpdateInfo(
    val currentVersion: String,
    val latestVersion: String,
    val hasUpdate: Boolean,
    val releaseName: String,
    val releaseNotes: String,
    val publishedAt: String,
    val htmlUrl: String,
    val assetName: String?,
    val downloadUrl: String?,
    val assetSize: Long
)

object AppUpdater {
    private const val REPO_SLUG = "Genlue/Aria"
    private const val LATEST_API_URL = "https://api.github.com/repos/$REPO_SLUG/releases/latest"
    private const val LATEST_WEB_URL = "https://github.com/$REPO_SLUG/releases/latest"
    private const val RELEASES_HTML_URL = "https://github.com/$REPO_SLUG/releases"
    private const val RELEASES_ATOM_URL = "https://github.com/$REPO_SLUG/releases.atom"

    internal data class ParsedAsset(
        val name: String,
        val downloadUrl: String,
        val size: Long
    )

    internal data class AtomReleaseEntry(
        val tagName: String,
        val title: String,
        val notes: String,
        val publishedAt: String,
        val htmlUrl: String
    )

    private data class HttpTextResponse(
        val statusCode: Int,
        val finalUrl: String,
        val body: String
    )

    fun currentVersion(context: Context): String = runCatching {
        val pkgInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.packageManager.getPackageInfo(
                context.packageName,
                PackageManager.PackageInfoFlags.of(0)
            )
        } else {
            @Suppress("DEPRECATION")
            context.packageManager.getPackageInfo(context.packageName, 0)
        }
        pkgInfo.versionName?.takeIf { it.isNotBlank() } ?: "1.3.0"
    }.getOrDefault("1.3.0")

    fun parseSemverTuple(raw: String): Triple<Long, Long, Long>? {
        val cleaned = raw.trim()
            .trimStart('v', 'V')
            .substringBefore('-')
            .substringBefore('+')
            .trim()
        if (cleaned.isEmpty()) return null
        val parts = cleaned.split('.')
        val major = parts.getOrNull(0)?.toLongOrNull() ?: return null
        val minor = parts.getOrNull(1)?.toLongOrNull() ?: 0L
        val patch = parts.getOrNull(2)?.toLongOrNull() ?: 0L
        return Triple(major, minor, patch)
    }

    fun isNewerVersion(current: String, latest: String): Boolean {
        val c = parseSemverTuple(current)
        val l = parseSemverTuple(latest)
        if (c == null || l == null) {
            return latest.trim() > current.trim()
        }
        if (c.first != l.first) return c.first < l.first
        if (c.second != l.second) return c.second < l.second
        return c.third < l.third
    }

    suspend fun checkForUpdates(
        context: Context,
        repo: AriaRepository
    ): AndroidUpdateInfo = withContext(Dispatchers.IO) {
        val cur = currentVersion(context)
        val ua = "Aria-Android/$cur"

        // Tier 1: GitHub Releases REST API (fast single request with exact asset sizes & notes)
        val apiResult = runCatching {
            httpGetText(
                repo = repo,
                url = LATEST_API_URL,
                headers = mapOf(
                    "Accept" to "application/vnd.github+json",
                    "User-Agent" to ua
                ),
                timeoutMs = 12_000
            )
        }

        val apiResp = apiResult.getOrNull()
        if (apiResp != null && apiResp.statusCode in 200..299) {
            val parsed = runCatching {
                parseApiReleaseJson(cur, apiResp.body)
            }.getOrNull()
            if (parsed != null) return@withContext parsed
        }

        // Tier 2: GitHub Web endpoints (avoids api.github.com unauthenticated 403 rate limit)
        val webResult = runCatching {
            checkViaGitHubWeb(cur, ua, repo)
        }
        webResult.getOrNull()?.let { return@withContext it }

        val apiErr = apiResult.exceptionOrNull()?.message
            ?: apiResp?.let { "GitHub Releases API 返回 HTTP ${it.statusCode}" }
        val webErr = webResult.exceptionOrNull()?.message
        val combined = listOfNotNull(apiErr, webErr).distinct().joinToString("；")
        throw IllegalStateException(combined.ifBlank { "检查更新失败，无法获取 Release 信息" })
    }

    private fun noReleaseUpdateInfo(cur: String): AndroidUpdateInfo = AndroidUpdateInfo(
        currentVersion = cur,
        latestVersion = cur,
        hasUpdate = false,
        releaseName = "",
        releaseNotes = "仓库暂未发布 Release 版本",
        publishedAt = "",
        htmlUrl = RELEASES_HTML_URL,
        assetName = null,
        downloadUrl = null,
        assetSize = 0L
    )

    private fun parseApiReleaseJson(cur: String, jsonBody: String): AndroidUpdateInfo {
        val data = JSONObject(jsonBody)
        val rawTag = data.optString("tag_name", cur).trim()
        val latest = rawTag.trimStart('v', 'V').ifEmpty { cur }
        val hasUpdate = isNewerVersion(cur, latest)
        val releaseName = data.optString("name", rawTag).trim().ifEmpty { rawTag }
        val releaseNotes = data.optString("body", "").trim()
        val publishedAt = data.optString("published_at", "").trim()
        val htmlUrl = data.optString("html_url", RELEASES_HTML_URL)
            .trim()
            .ifEmpty { RELEASES_HTML_URL }

        val assetList = mutableListOf<ParsedAsset>()
        val assets = data.optJSONArray("assets")
        if (assets != null) {
            for (i in 0 until assets.length()) {
                val item = assets.optJSONObject(i) ?: continue
                val name = item.optString("name", "").trim()
                val url = item.optString("browser_download_url", "").trim()
                if (name.isEmpty() || url.isEmpty()) continue
                assetList.add(ParsedAsset(name, url, item.optLong("size", 0L)))
            }
        }
        val (assetName, downloadUrl, assetSize) = pickBestAndroidAsset(assetList)

        return AndroidUpdateInfo(
            currentVersion = cur,
            latestVersion = latest,
            hasUpdate = hasUpdate,
            releaseName = releaseName,
            releaseNotes = releaseNotes,
            publishedAt = publishedAt,
            htmlUrl = htmlUrl,
            assetName = assetName,
            downloadUrl = downloadUrl,
            assetSize = assetSize
        )
    }

    private suspend fun checkViaGitHubWeb(
        cur: String,
        ua: String,
        repo: AriaRepository
    ): AndroidUpdateInfo {
        var resolvedTag: String? = null
        var atomEntries: List<AtomReleaseEntry>? = null

        val webLatestResp = runCatching {
            httpGetText(
                repo = repo,
                url = LATEST_WEB_URL,
                headers = mapOf(
                    "Accept" to "application/json, text/html;q=0.9, */*;q=0.8",
                    "User-Agent" to ua
                ),
                timeoutMs = 12_000
            )
        }.getOrNull()

        if (webLatestResp != null && webLatestResp.statusCode in 200..299) {
            if (isNoReleasesWebResponse(webLatestResp.body, webLatestResp.finalUrl)) {
                return noReleaseUpdateInfo(cur)
            }
            resolvedTag = extractTagFromWebLatest(webLatestResp.body, webLatestResp.finalUrl, REPO_SLUG)
        }

        if (resolvedTag.isNullOrBlank()) {
            val atomResp = httpGetText(
                repo = repo,
                url = RELEASES_ATOM_URL,
                headers = mapOf(
                    "Accept" to "application/atom+xml, application/xml, text/xml;q=0.9, */*;q=0.8",
                    "User-Agent" to ua
                ),
                timeoutMs = 10_000
            )
            if (atomResp.statusCode !in 200..299) {
                throw IllegalStateException("GitHub Releases 页面返回 HTTP ${atomResp.statusCode}")
            }
            val parsedAtom = parseReleasesAtom(atomResp.body, REPO_SLUG)
            atomEntries = parsedAtom
            val firstEntry = parsedAtom.firstOrNull() ?: return noReleaseUpdateInfo(cur)
            resolvedTag = firstEntry.tagName
        }

        val rawTag = resolvedTag?.trim()?.takeIf { it.isNotEmpty() }
            ?: return noReleaseUpdateInfo(cur)
        val encodedTag = encodePathSegment(rawTag)
        val htmlUrl = "https://github.com/$REPO_SLUG/releases/tag/$encodedTag"
        val latest = rawTag.trimStart('v', 'V').ifEmpty { cur }
        val hasUpdate = isNewerVersion(cur, latest)

        val assetsUrl = "https://github.com/$REPO_SLUG/releases/expanded_assets/$encodedTag"
        val parsedAssets = runCatching {
            val assetsResp = httpGetText(
                repo = repo,
                url = assetsUrl,
                headers = mapOf(
                    "Accept" to "text/html, */*",
                    "X-Requested-With" to "XMLHttpRequest",
                    "User-Agent" to ua
                ),
                timeoutMs = 12_000
            )
            if (assetsResp.statusCode in 200..299) {
                parseExpandedAssetsHtml(assetsResp.body, REPO_SLUG)
            } else {
                emptyList()
            }
        }.getOrDefault(emptyList())

        val (assetName, downloadUrl, assetSize) = pickBestAndroidAsset(parsedAssets)

        if (atomEntries == null) {
            atomEntries = runCatching {
                val atomResp = httpGetText(
                    repo = repo,
                    url = RELEASES_ATOM_URL,
                    headers = mapOf(
                        "Accept" to "application/atom+xml, application/xml, text/xml;q=0.9, */*;q=0.8",
                        "User-Agent" to ua
                    ),
                    timeoutMs = 8_000
                )
                if (atomResp.statusCode in 200..299) {
                    parseReleasesAtom(atomResp.body, REPO_SLUG)
                } else {
                    emptyList()
                }
            }.getOrDefault(emptyList())
        }

        val matchingEntry = atomEntries.firstOrNull { it.tagName.equals(rawTag, ignoreCase = true) }
        val releaseName = matchingEntry?.title?.ifBlank { rawTag } ?: rawTag
        val releaseNotes = matchingEntry?.notes ?: ""
        val publishedAt = matchingEntry?.publishedAt ?: ""

        return AndroidUpdateInfo(
            currentVersion = cur,
            latestVersion = latest,
            hasUpdate = hasUpdate,
            releaseName = releaseName,
            releaseNotes = releaseNotes,
            publishedAt = publishedAt,
            htmlUrl = matchingEntry?.htmlUrl?.ifBlank { htmlUrl } ?: htmlUrl,
            assetName = assetName,
            downloadUrl = downloadUrl,
            assetSize = assetSize
        )
    }

    private suspend fun httpGetText(
        repo: AriaRepository,
        url: String,
        headers: Map<String, String>,
        timeoutMs: Int = 15_000
    ): HttpTextResponse {
        val headersJson = JSONObject()
        for ((k, v) in headers) {
            headersJson.put(k, v)
        }
        val reqJson = JSONObject()
            .put("url", url)
            .put("method", "GET")
            .put("headers", headersJson)
            .put("timeoutMs", timeoutMs)
            .toString()

        val proxyResp = runCatching {
            val respObj = JSONObject(repo.httpProxyJson(reqJson))
            HttpTextResponse(
                statusCode = respObj.optInt("statusCode", 0),
                finalUrl = url,
                body = respObj.optString("body", "")
            )
        }.getOrNull()

        if (proxyResp != null && proxyResp.statusCode in 200..299) {
            return proxyResp
        }

        // Fall back to HttpURLConnection (supports Android system Wi-Fi HTTP proxy & returns final redirect URL)
        val directResp = runCatching {
            httpGetTextViaUrlConnection(url, headers, timeoutMs)
        }.getOrNull()

        if (directResp != null && (directResp.statusCode in 200..299 || proxyResp == null)) {
            return directResp
        }
        return proxyResp ?: throw IllegalStateException("网络请求失败")
    }

    private fun httpGetTextViaUrlConnection(
        url: String,
        headers: Map<String, String>,
        timeoutMs: Int
    ): HttpTextResponse {
        var currentUrl = url
        var redirects = 0
        var conn: HttpURLConnection? = null
        try {
            while (true) {
                val urlObj = URL(currentUrl)
                val connection = (urlObj.openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = false
                    requestMethod = "GET"
                    connectTimeout = timeoutMs
                    readTimeout = timeoutMs
                    for ((k, v) in headers) {
                        setRequestProperty(k, v)
                    }
                }
                val code = connection.responseCode
                if (code in 300..399 && redirects < 8) {
                    val location = connection.getHeaderField("Location")
                    connection.disconnect()
                    if (location.isNullOrBlank()) {
                        return HttpTextResponse(code, currentUrl, "")
                    }
                    currentUrl = URL(urlObj, location).toString()
                    redirects++
                    continue
                }
                conn = connection
                break
            }
            val active = conn!!
            val status = active.responseCode
            val stream = if (status in 200..299) active.inputStream else active.errorStream
            val body = stream?.bufferedReader(StandardCharsets.UTF_8)?.use { it.readText() } ?: ""
            return HttpTextResponse(status, currentUrl, body)
        } finally {
            conn?.disconnect()
        }
    }

    internal fun isNoReleasesWebResponse(body: String, finalUrl: String): Boolean {
        val trimmedUrl = finalUrl.trimEnd('/')
        if (trimmedUrl.endsWith("/releases", ignoreCase = true)) {
            return true
        }
        return body.contains("releasesIndexRoute")
            || body.contains("There aren’t any releases here")
            || body.contains("There aren't any releases here")
    }

    internal fun extractTagFromWebLatest(
        body: String,
        finalUrl: String,
        repoSlug: String
    ): String? {
        runCatching {
            val obj = JSONObject(body)
            val tag = obj.optString("tag_name", "").trim()
            if (tag.isNotEmpty()) return tag
            val updateUrl = obj.optString("update_url", "").trim()
            extractTagFromPath(updateUrl, repoSlug)?.let { return it }
        }
        extractTagFromPath(finalUrl, repoSlug)?.let { return it }
        val escapedSlug = Regex.escape(repoSlug)
        val htmlTagRegex = Regex("""/$escapedSlug/releases/(?:tag|expanded_assets)/([^"/?#<\s\\]+)""")
        val match = htmlTagRegex.find(body)
        if (match != null) {
            return decodeUrlComponent(match.groupValues[1]).ifBlank { null }
        }
        return null
    }

    private fun extractTagFromPath(urlOrPath: String, repoSlug: String): String? {
        val escapedSlug = Regex.escape(repoSlug)
        val regex = Regex("""/$escapedSlug/releases/tag/([^/?#\s"']+)""", RegexOption.IGNORE_CASE)
        val match = regex.find(urlOrPath) ?: return null
        return decodeUrlComponent(match.groupValues[1]).ifBlank { null }
    }

    internal fun parseExpandedAssetsHtml(html: String, repoSlug: String): List<ParsedAsset> {
        val escapedSlug = Regex.escape(repoSlug)
        val linkRegex = Regex(
            """href="((?:https://github\.com)?/$escapedSlug/releases/download/[^"]+)"""",
            RegexOption.IGNORE_CASE
        )
        val sizeRegex = Regex(
            """>(\d+(?:\.\d+)?)\s*(Bytes|KiB|MiB|GiB|KB|MB|GB|B)<""",
            RegexOption.IGNORE_CASE
        )
        val liRegex = Regex("""<li\b[^>]*>([\s\S]*?)</li>""", RegexOption.IGNORE_CASE)

        val assets = mutableListOf<ParsedAsset>()
        val seenUrls = mutableSetOf<String>()

        for (liMatch in liRegex.findAll(html)) {
            val block = liMatch.groupValues[1]
            val linkMatch = linkRegex.find(block) ?: continue
            val rawHref = linkMatch.groupValues[1].trim()
            val fullUrl = if (rawHref.startsWith("/")) "https://github.com$rawHref" else rawHref
            if (!seenUrls.add(fullUrl)) continue

            val name = fullUrl.substringBefore('?').substringBefore('#').substringAfterLast('/')
                .let { decodeUrlComponent(it) }
                .trim()
            if (name.isEmpty()) continue

            val afterLink = block.substring(linkMatch.range.last + 1)
            val sizeMatch = sizeRegex.find(afterLink)
            val sizeBytes = sizeMatch?.let {
                parseHumanByteSize(it.groupValues[1], it.groupValues[2])
            } ?: 0L

            assets.add(ParsedAsset(name = name, downloadUrl = fullUrl, size = sizeBytes))
        }

        if (assets.isEmpty()) {
            for (linkMatch in linkRegex.findAll(html)) {
                val rawHref = linkMatch.groupValues[1].trim()
                val fullUrl = if (rawHref.startsWith("/")) "https://github.com$rawHref" else rawHref
                if (!seenUrls.add(fullUrl)) continue
                val name = fullUrl.substringBefore('?').substringBefore('#').substringAfterLast('/')
                    .let { decodeUrlComponent(it) }
                    .trim()
                if (name.isNotEmpty()) {
                    assets.add(ParsedAsset(name = name, downloadUrl = fullUrl, size = 0L))
                }
            }
        }

        return assets
    }

    internal fun parseReleasesAtom(xml: String, repoSlug: String): List<AtomReleaseEntry> {
        val entryRegex = Regex("""<entry\b[^>]*>([\s\S]*?)</entry>""", RegexOption.IGNORE_CASE)
        val linkRegex = Regex("""<link\b[^>]*href="([^"]+)"[^>]*/?>""", RegexOption.IGNORE_CASE)
        val titleRegex = Regex("""<title\b[^>]*>([\s\S]*?)</title>""", RegexOption.IGNORE_CASE)
        val updatedRegex = Regex("""<updated\b[^>]*>([\s\S]*?)</updated>""", RegexOption.IGNORE_CASE)
        val contentRegex = Regex("""<content\b[^>]*>([\s\S]*?)</content>""", RegexOption.IGNORE_CASE)

        val entries = mutableListOf<AtomReleaseEntry>()
        for (match in entryRegex.findAll(xml)) {
            val block = match.groupValues[1]
            val href = linkRegex.find(block)?.groupValues?.getOrNull(1)?.trim() ?: ""
            val tag = extractTagFromPath(href, repoSlug) ?: continue
            val title = titleRegex.find(block)?.groupValues?.getOrNull(1)
                ?.let { unescapeHtmlEntities(it).trim() }
                .orEmpty()
            val updated = updatedRegex.find(block)?.groupValues?.getOrNull(1)?.trim().orEmpty()
            val rawContent = contentRegex.find(block)?.groupValues?.getOrNull(1).orEmpty()
            val notes = htmlToPlainText(unescapeHtmlEntities(rawContent))
            val fullUrl = if (href.startsWith("/")) "https://github.com$href" else href

            entries.add(
                AtomReleaseEntry(
                    tagName = tag,
                    title = title,
                    notes = notes,
                    publishedAt = updated,
                    htmlUrl = fullUrl
                )
            )
        }
        return entries
    }

    private fun parseHumanByteSize(numStr: String, unitStr: String): Long {
        val value = numStr.toDoubleOrNull() ?: return 0L
        val mult = when (unitStr.lowercase()) {
            "b", "bytes" -> 1.0
            "kb", "kib" -> 1024.0
            "mb", "mib" -> 1024.0 * 1024.0
            "gb", "gib" -> 1024.0 * 1024.0 * 1024.0
            else -> 1.0
        }
        return (value * mult).toLong().coerceAtLeast(0L)
    }

    private fun encodePathSegment(segment: String): String =
        URLEncoder.encode(segment, "UTF-8").replace("+", "%20")

    private fun decodeUrlComponent(value: String): String =
        runCatching { URLDecoder.decode(value, "UTF-8") }.getOrDefault(value)

    private fun unescapeHtmlEntities(input: String): String = input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")

    private fun htmlToPlainText(html: String): String {
        val withBreaks = html
            .replace(Regex("""<br\s*/?>""", RegexOption.IGNORE_CASE), "\n")
            .replace(Regex("""</(?:p|div|li|h[1-6]|tr)>""", RegexOption.IGNORE_CASE), "\n")
            .replace(Regex("""<li\b[^>]*>""", RegexOption.IGNORE_CASE), "• ")
        val stripped = withBreaks.replace(Regex("""<[^>]+>"""), "")
        return unescapeHtmlEntities(stripped)
            .lines()
            .joinToString("\n") { it.trimEnd() }
            .replace(Regex("""\n{3,}"""), "\n\n")
            .trim()
    }

    private fun pickBestAndroidAsset(assets: List<ParsedAsset>): Triple<String?, String?, Long> {
        var bestPriority = -1
        var bestName: String? = null
        var bestUrl: String? = null
        var bestSize = 0L

        for (item in assets) {
            val name = item.name.trim()
            val url = item.downloadUrl.trim()
            if (name.isEmpty() || url.isEmpty()) continue
            val lower = name.lowercase()
            if (!lower.endsWith(".apk")) continue

            val priority = when {
                lower.contains("debug") -> 0
                lower.contains("android") && lower.contains("aria") -> 3
                lower.contains("release") -> 2
                else -> 1
            }
            if (priority > bestPriority) {
                bestPriority = priority
                bestName = name
                bestUrl = url
                bestSize = item.size
            }
        }
        return Triple(bestName, bestUrl, bestSize)
    }

    suspend fun downloadApk(
        context: Context,
        downloadUrl: String,
        assetName: String?,
        onProgress: (Float) -> Unit
    ): File = withContext(Dispatchers.IO) {
        val trimmed = downloadUrl.trim()
        require(trimmed.startsWith("https://") || trimmed.startsWith("http://")) {
            "无效的 APK 下载链接"
        }

        val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
        // Clean up older APK downloads to keep cache lean
        updatesDir.listFiles()?.forEach { old ->
            if (old.isFile && (old.name.endsWith(".apk") || old.name.endsWith(".part"))) {
                old.delete()
            }
        }

        val rawName = assetName?.takeIf { it.isNotBlank() }
            ?: trimmed.substringAfterLast('/').ifBlank { "Aria-android.apk" }
        val safeName = rawName.map { ch ->
            if (ch.isLetterOrDigit() || ch == '.' || ch == '-' || ch == '_') ch else '_'
        }.joinToString("").let { if (it.lowercase().endsWith(".apk")) it else "$it.apk" }

        val targetFile = File(updatesDir, safeName)
        val partFile = File(updatesDir, "$safeName.part")

        var conn: HttpURLConnection? = null
        try {
            var currentUrl = trimmed
            var redirects = 0
            while (true) {
                val urlObj = URL(currentUrl)
                val connection = (urlObj.openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = false
                    connectTimeout = 15_000
                    readTimeout = 30_000
                    setRequestProperty("User-Agent", "Aria-Android/${currentVersion(context)}")
                    setRequestProperty("Accept", "application/octet-stream, */*")
                }
                val code = connection.responseCode
                if (code in 300..399 && redirects < 8) {
                    val location = connection.getHeaderField("Location")
                    connection.disconnect()
                    if (location.isNullOrBlank()) {
                        throw IllegalStateException("下载重定向地址为空 (HTTP $code)")
                    }
                    currentUrl = URL(urlObj, location).toString()
                    redirects++
                    continue
                }
                conn = connection
                break
            }

            val activeConn = conn!!
            val status = activeConn.responseCode
            if (status !in 200..299) {
                throw IllegalStateException("下载更新包失败：HTTP $status")
            }

            val totalBytes = activeConn.contentLengthLong
            var downloaded = 0L
            var lastReportedPct = -1

            activeConn.inputStream.use { input ->
                FileOutputStream(partFile).use { output ->
                    val buf = ByteArray(16 * 1024)
                    while (true) {
                        val read = input.read(buf)
                        if (read <= 0) break
                        output.write(buf, 0, read)
                        downloaded += read
                        if (totalBytes > 0L) {
                            val pct = ((downloaded * 100L) / totalBytes).toInt().coerceIn(0, 100)
                            if (pct != lastReportedPct) {
                                lastReportedPct = pct
                                onProgress(pct / 100f)
                            }
                        }
                    }
                    output.flush()
                }
            }

            if (downloaded < 256 * 1024L) {
                partFile.delete()
                throw IllegalStateException("下载的 APK 体积异常 ($downloaded bytes)")
            }
            if (totalBytes > 0L && downloaded != totalBytes) {
                partFile.delete()
                throw IllegalStateException("APK 下载不完整 ($downloaded / $totalBytes bytes)")
            }

            if (targetFile.exists()) targetFile.delete()
            if (!partFile.renameTo(targetFile)) {
                partFile.copyTo(targetFile, overwrite = true)
                partFile.delete()
            }

            // Validate APK archive integrity before invoking installer
            val pkgInfo = context.packageManager.getPackageArchiveInfo(targetFile.absolutePath, 0)
            if (pkgInfo == null) {
                targetFile.delete()
                throw IllegalStateException("下载的 APK 文件校验失败或已损坏")
            }

            onProgress(1f)
            targetFile
        } catch (t: Throwable) {
            partFile.delete()
            throw t
        } finally {
            conn?.disconnect()
        }
    }

    /**
     * Launches the Android package installer for `apkFile`.
     * Returns `true` if the installer was launched, or `false` if the user was sent to grant
     * unknown-app-install permission first.
     */
    fun launchApkInstaller(context: Context, apkFile: File): Boolean {
        if (!apkFile.exists()) {
            throw IllegalStateException("安装包文件不存在，请重新下载")
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
            val permIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}")
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(permIntent)
            return false
        }

        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apkFile
        )
        val installIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(installIntent)
        return true
    }

    fun openExternalUrl(context: Context, url: String) {
        val trimmed = url.trim()
        if (!trimmed.startsWith("https://") && !trimmed.startsWith("http://")) return
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(trimmed))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }
}
