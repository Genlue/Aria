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
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL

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
    private const val RELEASES_HTML_URL = "https://github.com/$REPO_SLUG/releases"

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
        val reqJson = JSONObject()
            .put("url", LATEST_API_URL)
            .put("method", "GET")
            .put(
                "headers",
                JSONObject()
                    .put("Accept", "application/vnd.github+json")
                    .put("User-Agent", "Aria-Android/$cur")
            )
            .put("timeoutMs", 15_000)
            .toString()

        val respObj = JSONObject(repo.httpProxyJson(reqJson))
        val statusCode = respObj.optInt("statusCode", 0)
        if (statusCode == 404) {
            return@withContext AndroidUpdateInfo(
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
        }
        if (statusCode !in 200..299) {
            throw IllegalStateException("GitHub Releases API 返回 HTTP $statusCode")
        }

        val data = JSONObject(respObj.optString("body"))
        val rawTag = data.optString("tag_name", cur).trim()
        val latest = rawTag.trimStart('v', 'V').ifEmpty { cur }
        val hasUpdate = isNewerVersion(cur, latest)
        val releaseName = data.optString("name", rawTag).trim().ifEmpty { rawTag }
        val releaseNotes = data.optString("body", "").trim()
        val publishedAt = data.optString("published_at", "").trim()
        val htmlUrl = data.optString("html_url", RELEASES_HTML_URL)
            .trim()
            .ifEmpty { RELEASES_HTML_URL }

        val (assetName, downloadUrl, assetSize) = pickBestAndroidAsset(data.optJSONArray("assets"))

        AndroidUpdateInfo(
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

    private fun pickBestAndroidAsset(assets: JSONArray?): Triple<String?, String?, Long> {
        if (assets == null) return Triple(null, null, 0L)
        var bestPriority = -1
        var bestName: String? = null
        var bestUrl: String? = null
        var bestSize = 0L

        for (i in 0 until assets.length()) {
            val item = assets.optJSONObject(i) ?: continue
            val name = item.optString("name", "").trim()
            val url = item.optString("browser_download_url", "").trim()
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
                bestSize = item.optLong("size", 0L)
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
