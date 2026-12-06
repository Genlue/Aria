package com.aria.music.data

import android.content.Context
import android.os.Environment
import android.provider.MediaStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import uniffi.aria_uniffi.AriaCore
import uniffi.aria_uniffi.FfiAppSettings
import uniffi.aria_uniffi.FfiAudioProbeResult
import uniffi.aria_uniffi.FfiBackupApplySummary
import uniffi.aria_uniffi.FfiBackupImportMode
import uniffi.aria_uniffi.FfiBackupInspectResult
import uniffi.aria_uniffi.FfiBackupScopeSelection
import uniffi.aria_uniffi.FfiCacheStats
import uniffi.aria_uniffi.FfiChartInfo
import uniffi.aria_uniffi.FfiDownloadRecord
import uniffi.aria_uniffi.FfiLibraryState
import uniffi.aria_uniffi.FfiLxSourceMeta
import uniffi.aria_uniffi.FfiLyricData
import uniffi.aria_uniffi.FfiPlaylistDetail
import uniffi.aria_uniffi.FfiPlaylistSummary
import uniffi.aria_uniffi.FfiProxyHttpRequest
import uniffi.aria_uniffi.FfiSearchResult
import uniffi.aria_uniffi.FfiStreamInfo
import uniffi.aria_uniffi.FfiTrack
import uniffi.aria_uniffi.FfiTrackPlayStat
import uniffi.aria_uniffi.FfiUserPlaylist
import uniffi.aria_uniffi.FfiWebDavConfig
import uniffi.aria_uniffi.FfiWebDavDownloadResult
import uniffi.aria_uniffi.FfiWebDavTestResult
import uniffi.aria_uniffi.FfiWebDavUploadResult
import java.io.File

data class LyricLine(
    val timeMs: Long,
    val text: String,
    val translation: String? = null
)

enum class PlayMode(val id: String, val label: String) {
    LOOP_LIST("loop_list", "列表循环"),
    LOOP_ONE("loop_one", "单曲循环"),
    SHUFFLE("shuffle", "随机播放");

    fun next(): PlayMode = when (this) {
        LOOP_LIST -> LOOP_ONE
        LOOP_ONE -> SHUFFLE
        SHUFFLE -> LOOP_LIST
    }

    companion object {
        fun fromId(id: String): PlayMode = entries.firstOrNull { it.id == id } ?: LOOP_LIST
    }
}

fun FfiTrack.trackKey(): String = "$source:$id"

fun sourceLabel(source: String): String = when (source.lowercase()) {
    "wy", "netease" -> "网易云"
    "tx", "qq" -> "QQ音乐"
    "kg", "kugou" -> "酷狗"
    "kw", "kuwo" -> "酷我"
    "local" -> "本地"
    "all" -> "全平台"
    else -> source.uppercase()
}

fun formatDurationMs(ms: Long): String {
    val totalSecs = (ms.coerceAtLeast(0)) / 1000
    val mins = totalSecs / 60
    val secs = totalSecs % 60
    return "%02d:%02d".format(mins, secs)
}

fun formatBytes(bytes: Long): String = when {
    bytes >= 1024L * 1024 * 1024 -> "%.2f GB".format(bytes / (1024.0 * 1024 * 1024))
    bytes >= 1024L * 1024 -> "%.1f MB".format(bytes / (1024.0 * 1024))
    bytes >= 1024L -> "%.0f KB".format(bytes / 1024.0)
    else -> "$bytes B"
}

object LrcParser {
    private val tagRegex = Regex("""\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?]""")

    fun parse(lrc: String, tlyric: String?): List<LyricLine> {
        val transMap = mutableMapOf<Long, String>()
        if (!tlyric.isNullOrBlank()) {
            for ((ms, text) in parseRaw(tlyric)) {
                if (text.isNotBlank() && text != "//") {
                    transMap[ms] = text
                }
            }
        }
        return parseRaw(lrc)
            .filter { it.second.isNotBlank() }
            .map { (ms, text) ->
                val trans = transMap[ms] ?: transMap.entries
                    .minByOrNull { kotlin.math.abs(it.key - ms) }
                    ?.takeIf { kotlin.math.abs(it.key - ms) <= 600 }
                    ?.value
                LyricLine(timeMs = ms, text = text, translation = trans)
            }
            .sortedBy { it.timeMs }
    }

    private fun parseRaw(raw: String): List<Pair<Long, String>> {
        val out = mutableListOf<Pair<Long, String>>()
        for (rawLine in raw.lineSequence()) {
            val line = rawLine.trim()
            if (line.isEmpty()) continue
            val matches = tagRegex.findAll(line).toList()
            if (matches.isEmpty()) continue
            val lastEnd = matches.last().range.last + 1
            val content = line.substring(lastEnd).trim()
            for (m in matches) {
                val mins = m.groupValues[1].toLongOrNull() ?: continue
                val secs = m.groupValues[2].toLongOrNull() ?: continue
                val fracStr = m.groupValues[3]
                val fracMs = when (fracStr.length) {
                    0 -> 0L
                    1 -> (fracStr.toLongOrNull() ?: 0L) * 100L
                    2 -> (fracStr.toLongOrNull() ?: 0L) * 10L
                    else -> fracStr.take(3).toLongOrNull() ?: 0L
                }
                out.add((mins * 60_000L + secs * 1000L + fracMs) to content)
            }
        }
        return out
    }
}

class AriaRepository(private val context: Context) {
    private val core: AriaCore by lazy {
        val dataDir = File(context.filesDir, "Aria").apply { mkdirs() }
        val cacheDir = File(context.cacheDir, "Aria").apply { mkdirs() }
        val downloadDir = File(
            context.getExternalFilesDir(Environment.DIRECTORY_MUSIC) ?: File(dataDir, "downloads"),
            "Aria"
        ).apply { mkdirs() }
        AriaCore(
            dataDir = dataDir.absolutePath,
            cacheDir = cacheDir.absolutePath,
            downloadDir = downloadDir.absolutePath
        )
    }

    suspend fun httpProxyJson(reqJson: String): String = withContext(Dispatchers.IO) {
        val obj = JSONObject(reqJson)
        val headersMap = mutableMapOf<String, String>()
        obj.optJSONObject("headers")?.let { h ->
            for (k in h.keys()) {
                headersMap[k] = h.optString(k)
            }
        }
        val req = FfiProxyHttpRequest(
            url = obj.getString("url"),
            method = obj.optString("method").takeIf { it.isNotBlank() },
            headers = headersMap.ifEmpty { null },
            body = if (obj.isNull("body")) null else obj.optString("body"),
            timeoutMs = obj.optLong("timeoutMs", 15_000L).takeIf { it > 0 }?.toULong()
        )
        val resp = core.httpProxyRequest(req)
        val outHeaders = JSONObject()
        for ((k, v) in resp.headers) outHeaders.put(k, v)
        val cookies = JSONArray()
        resp.setCookies.forEach { cookies.put(it) }
        JSONObject()
            .put("statusCode", resp.statusCode.toInt())
            .put("headers", outHeaders)
            .put("setCookies", cookies)
            .put("body", resp.body)
            .put("isBase64", resp.isBase64)
            .toString()
    }

    suspend fun search(source: String, keyword: String, page: Int = 1, limit: Int = 50): FfiSearchResult =
        withContext(Dispatchers.IO) { core.musicSearch(source, keyword, page.toUInt(), limit.toUInt()) }

    suspend fun getCharts(source: String): List<FfiChartInfo> =
        withContext(Dispatchers.IO) { core.musicGetCharts(source) }

    suspend fun getChartTracks(source: String, chartId: String, page: Int = 1, limit: Int = 50): FfiSearchResult =
        withContext(Dispatchers.IO) { core.musicGetChartTracks(source, chartId, page.toUInt(), limit.toUInt()) }

    suspend fun getHotPlaylists(source: String, page: Int = 1, limit: Int = 12): List<FfiPlaylistSummary> =
        withContext(Dispatchers.IO) { core.musicGetHotPlaylists(source, page.toUInt(), limit.toUInt()) }

    suspend fun getPlaylistTracks(source: String, playlistId: String): FfiPlaylistDetail =
        withContext(Dispatchers.IO) { core.musicGetPlaylistTracks(source, playlistId) }

    suspend fun findFallbackCandidates(track: FfiTrack): List<FfiTrack> =
        withContext(Dispatchers.IO) { core.musicFindFallbackCandidates(track) }

    suspend fun getUrl(track: FfiTrack, quality: String?, skipCache: Boolean = false): FfiStreamInfo =
        withContext(Dispatchers.IO) { core.musicGetUrl(track, quality, skipCache) }

    suspend fun getLyric(track: FfiTrack): FfiLyricData =
        withContext(Dispatchers.IO) { core.musicGetLyric(track) }

    suspend fun audioProxyRegister(
        url: String,
        headers: Map<String, String>? = null,
        track: FfiTrack? = null,
        quality: String? = null,
        actualSource: String? = null
    ): String = withContext(Dispatchers.IO) {
        core.audioProxyRegister(url, headers, track, quality, actualSource)
    }

    suspend fun audioProbeUrl(url: String, headers: Map<String, String>? = null): FfiAudioProbeResult =
        withContext(Dispatchers.IO) { core.audioProbeUrl(url, headers) }

    suspend fun cacheLookupAudio(track: FfiTrack, quality: String?): FfiStreamInfo? =
        withContext(Dispatchers.IO) { core.cacheLookupAudio(track, quality) }

    suspend fun cacheLookupLyric(track: FfiTrack): FfiLyricData? =
        withContext(Dispatchers.IO) { core.cacheLookupLyric(track) }

    suspend fun cacheSaveLyric(track: FfiTrack, lyric: FfiLyricData) =
        withContext(Dispatchers.IO) { core.cacheSaveLyric(track, lyric) }

    suspend fun cacheInvalidateTrack(track: FfiTrack) =
        withContext(Dispatchers.IO) { core.cacheInvalidateTrack(track) }

    suspend fun loadLibrary(): FfiLibraryState =
        withContext(Dispatchers.IO) { core.libraryLoad() }

    suspend fun toggleFavorite(track: FfiTrack): Boolean =
        withContext(Dispatchers.IO) { core.libraryToggleFavorite(track) }

    suspend fun createPlaylist(name: String, tracks: List<FfiTrack> = emptyList()): FfiUserPlaylist =
        withContext(Dispatchers.IO) { core.libraryCreatePlaylist(name, null, null, false, tracks) }

    suspend fun updatePlaylist(
        playlistId: String,
        name: String,
        description: String? = null,
        coverUrl: String? = null,
        pinned: Boolean? = null
    ): FfiUserPlaylist =
        withContext(Dispatchers.IO) { core.libraryUpdatePlaylist(playlistId, name, description, coverUrl, pinned) }

    suspend fun reorderPlaylists(orderedIds: List<String>): List<FfiUserPlaylist> =
        withContext(Dispatchers.IO) { core.libraryReorderPlaylists(orderedIds) }

    suspend fun deletePlaylist(playlistId: String): Boolean =
        withContext(Dispatchers.IO) { core.libraryDeletePlaylist(playlistId) }

    suspend fun addTracksToPlaylist(playlistId: String, tracks: List<FfiTrack>): FfiUserPlaylist =
        withContext(Dispatchers.IO) { core.libraryAddTracksToPlaylist(playlistId, tracks) }

    suspend fun removeTracksFromPlaylist(playlistId: String, keys: List<String>): FfiUserPlaylist =
        withContext(Dispatchers.IO) { core.libraryRemoveTracksFromPlaylist(playlistId, keys) }

    suspend fun dedupPlaylist(playlistId: String): FfiUserPlaylist =
        withContext(Dispatchers.IO) { core.libraryDedupPlaylist(playlistId) }

    suspend fun replaceTrack(oldId: String, oldSource: String, newTrack: FfiTrack): FfiLibraryState =
        withContext(Dispatchers.IO) { core.libraryReplaceTrack(oldId, oldSource, newTrack) }

    suspend fun recordHistory(track: FfiTrack) =
        withContext(Dispatchers.IO) { core.libraryRecordHistory(track) }

    suspend fun clearHistory() =
        withContext(Dispatchers.IO) { core.libraryClearHistory() }

    suspend fun saveSettings(settings: FfiAppSettings): FfiAppSettings =
        withContext(Dispatchers.IO) { core.settingsSave(settings) }

    suspend fun recordPlayStat(track: FfiTrack, playedMs: Long): FfiTrackPlayStat =
        withContext(Dispatchers.IO) { core.statsRecordPlay(track, playedMs.coerceAtLeast(0).toULong()) }

    suspend fun listPlayStats(): List<FfiTrackPlayStat> =
        withContext(Dispatchers.IO) { core.statsList() }

    suspend fun clearPlayStats() =
        withContext(Dispatchers.IO) { core.statsClear() }

    suspend fun downloadTrack(track: FfiTrack, quality: String?, streamUrl: String?): FfiDownloadRecord =
        withContext(Dispatchers.IO) { core.trackDownload(track, quality, streamUrl, null) }

    suspend fun listDownloads(): List<FfiDownloadRecord> =
        withContext(Dispatchers.IO) { core.downloadsList() }

    suspend fun listLxSources(): List<FfiLxSourceMeta> =
        withContext(Dispatchers.IO) { core.lxSourcesList() }

    suspend fun importLxText(scriptText: String, originUrl: String? = null): FfiLxSourceMeta =
        withContext(Dispatchers.IO) { core.lxSourceImportText(scriptText, originUrl) }

    suspend fun importLxUrl(url: String): FfiLxSourceMeta =
        withContext(Dispatchers.IO) { core.lxSourceImportUrl(url) }

    suspend fun removeLxSource(id: String): Boolean =
        withContext(Dispatchers.IO) { core.lxSourceRemove(id) }

    suspend fun setActiveLxSources(ids: List<String>): List<String> =
        withContext(Dispatchers.IO) { core.lxSourcesSetActiveList(ids) }

    suspend fun reorderLxSources(orderedIds: List<String>): List<FfiLxSourceMeta> =
        withContext(Dispatchers.IO) { core.lxSourcesReorder(orderedIds) }

    suspend fun setPrimaryLxSource(id: String): List<FfiLxSourceMeta> =
        withContext(Dispatchers.IO) { core.lxSourceSetPrimary(id) }

    suspend fun getLxScript(id: String): String =
        withContext(Dispatchers.IO) { core.lxSourceGetScript(id) }

    suspend fun getCacheStats(): FfiCacheStats =
        withContext(Dispatchers.IO) { core.cacheGetStats() }

    suspend fun clearCache(scope: String, preserveLibrary: Boolean? = null): FfiCacheStats =
        withContext(Dispatchers.IO) { core.cacheClear(scope, preserveLibrary) }

    suspend fun exportBackupJson(
        scopes: FfiBackupScopeSelection = FfiBackupScopeSelection(true, true, true, true, true),
        includeCredentials: Boolean = false
    ): String =
        withContext(Dispatchers.IO) {
            core.backupExportJson(scopes, includeCredentials)
        }

    suspend fun inspectBackupJson(json: String): FfiBackupInspectResult =
        withContext(Dispatchers.IO) { core.backupInspectJson(json) }

    suspend fun importBackupJson(
        json: String,
        scopes: FfiBackupScopeSelection = FfiBackupScopeSelection(true, true, true, true, true),
        merge: Boolean = true
    ): FfiBackupApplySummary =
        withContext(Dispatchers.IO) {
            core.backupImportJson(
                json,
                scopes,
                if (merge) FfiBackupImportMode.MERGE else FfiBackupImportMode.REPLACE,
                true
            )
        }

    suspend fun webdavTest(config: FfiWebDavConfig): FfiWebDavTestResult =
        withContext(Dispatchers.IO) { core.webdavTest(config) }

    suspend fun webdavInspect(config: FfiWebDavConfig): FfiBackupInspectResult =
        withContext(Dispatchers.IO) { core.webdavInspect(config) }

    suspend fun webdavUpload(
        config: FfiWebDavConfig,
        scopes: FfiBackupScopeSelection = FfiBackupScopeSelection(true, true, true, true, true)
    ): FfiWebDavUploadResult =
        withContext(Dispatchers.IO) {
            core.webdavUpload(config, scopes, false)
        }

    suspend fun webdavDownload(
        config: FfiWebDavConfig,
        scopes: FfiBackupScopeSelection = FfiBackupScopeSelection(true, true, true, true, true),
        merge: Boolean = true
    ): FfiWebDavDownloadResult =
        withContext(Dispatchers.IO) {
            core.webdavDownload(
                config,
                scopes,
                if (merge) FfiBackupImportMode.MERGE else FfiBackupImportMode.REPLACE,
                true
            )
        }

    suspend fun scanMediaStoreLocalAudio(): List<FfiTrack> = withContext(Dispatchers.IO) {
        val list = mutableListOf<FfiTrack>()
        val projection = arrayOf(
            MediaStore.Audio.Media._ID,
            MediaStore.Audio.Media.TITLE,
            MediaStore.Audio.Media.ARTIST,
            MediaStore.Audio.Media.ALBUM,
            MediaStore.Audio.Media.DURATION,
            MediaStore.Audio.Media.DATA
        )
        val selection = "${MediaStore.Audio.Media.IS_MUSIC} != 0"
        runCatching {
            context.contentResolver.query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                projection,
                selection,
                null,
                "${MediaStore.Audio.Media.DATE_ADDED} DESC"
            )?.use { cursor ->
                val titleIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.TITLE)
                val artistIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ARTIST)
                val albumIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ALBUM)
                val durIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DURATION)
                val dataIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DATA)
                while (cursor.moveToNext()) {
                    val path = cursor.getString(dataIdx) ?: continue
                    val title = cursor.getString(titleIdx) ?: File(path).nameWithoutExtension
                    val artist = cursor.getString(artistIdx)?.takeIf { it != "<unknown>" } ?: "未知歌手"
                    val album = cursor.getString(albumIdx) ?: "本地音乐"
                    val dur = cursor.getLong(durIdx).coerceAtLeast(0L)
                    val ext = File(path).extension.uppercase().ifBlank { "LOCAL" }
                    list.add(
                        FfiTrack(
                            id = path,
                            source = "local",
                            name = title,
                            artist = artist,
                            album = album,
                            durationMs = dur.toULong(),
                            coverUrl = null,
                            qualities = listOf(ext),
                            extraJson = JSONObject().put("filePath", path).toString()
                        )
                    )
                }
            }
        }
        list
    }
}
