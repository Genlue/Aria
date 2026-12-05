package com.aria.music.data

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject
import uniffi.aria_uniffi.FfiTrack
import java.io.File
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import kotlin.coroutines.coroutineContext

const val MIN_VALID_AUDIO_DURATION_MS = 45_000L
private const val MIN_AUDIO_BYTES = 4096L

data class FavoriteCacheEntry(
    val trackKey: String,
    val source: String,
    val id: String,
    val name: String,
    val artist: String,
    val fileName: String,
    val fileUri: String,
    val isSafUri: Boolean,
    val quality: String,
    val actualSource: String,
    val lxSourceId: String?,
    val durationMs: Long,
    val sizeBytes: Long,
    val cachedAt: Long
) {
    fun toJson(): JSONObject = JSONObject()
        .put("trackKey", trackKey)
        .put("source", source)
        .put("id", id)
        .put("name", name)
        .put("artist", artist)
        .put("fileName", fileName)
        .put("fileUri", fileUri)
        .put("isSafUri", isSafUri)
        .put("quality", quality)
        .put("actualSource", actualSource)
        .put("lxSourceId", lxSourceId ?: JSONObject.NULL)
        .put("durationMs", durationMs)
        .put("sizeBytes", sizeBytes)
        .put("cachedAt", cachedAt)

    companion object {
        fun fromJson(obj: JSONObject): FavoriteCacheEntry? {
            val trackKey = obj.optString("trackKey")
            val fileUri = obj.optString("fileUri")
            val fileName = obj.optString("fileName")
            if (trackKey.isBlank() || fileUri.isBlank() || fileName.isBlank()) return null
            val lxRaw = if (obj.isNull("lxSourceId")) null else obj.optString("lxSourceId").takeIf { it.isNotBlank() }
            return FavoriteCacheEntry(
                trackKey = trackKey,
                source = obj.optString("source"),
                id = obj.optString("id"),
                name = obj.optString("name"),
                artist = obj.optString("artist"),
                fileName = fileName,
                fileUri = fileUri,
                isSafUri = obj.optBoolean("isSafUri", false),
                quality = obj.optString("quality", "320k"),
                actualSource = obj.optString("actualSource"),
                lxSourceId = lxRaw,
                durationMs = obj.optLong("durationMs", 0L),
                sizeBytes = obj.optLong("sizeBytes", 0L),
                cachedAt = obj.optLong("cachedAt", 0L)
            )
        }
    }
}

data class UnrecognizedEntry(
    val key: String,
    val reason: String,
    val durationMs: Long,
    val markedAt: Long
)

data class FavoriteCacheSnapshot(
    val enabled: Boolean = true,
    val customTreeUri: String? = null,
    val displayPath: String = "",
    val cachedCount: Int = 0,
    val totalBytes: Long = 0L,
    val cachedKeys: Set<String> = emptySet(),
    val unrecognizedKeys: Set<String> = emptySet(),
    val isSyncing: Boolean = false,
    val syncingTrackName: String? = null,
    val syncingDone: Int = 0,
    val syncingTotal: Int = 0
)

sealed interface DownloadAudioOutcome {
    data class Success(
        val tempFile: File,
        val ext: String,
        val durationMs: Long,
        val sizeBytes: Long
    ) : DownloadAudioOutcome

    data class ShortAudio(val durationMs: Long) : DownloadAudioOutcome
    data class Failed(val reason: String) : DownloadAudioOutcome
}

class FavoriteCacheManager(private val context: Context) {
    private val prefs = context.getSharedPreferences("aria_favorite_cache_prefs", Context.MODE_PRIVATE)
    private val stateDir = File(context.filesDir, "Aria").apply { mkdirs() }
    private val indexFile = File(stateDir, "favorite_cache_index.json")
    private val unrecognizedFile = File(stateDir, "unrecognized_tracks.json")
    private val tempDir = File(context.cacheDir, "Aria/fav_tmp").apply { mkdirs() }

    private val lock = Any()
    private val entries = LinkedHashMap<String, FavoriteCacheEntry>()
    private val unrecognized = LinkedHashMap<String, UnrecognizedEntry>()
    private val trackGenerations = ConcurrentHashMap<String, Long>()

    init {
        loadFromDisk()
        cleanupTempDir()
    }

    private fun cleanupTempDir() {
        runCatching {
            tempDir.listFiles()?.forEach { it.delete() }
        }
    }

    private fun defaultCacheDir(): File {
        val base = context.getExternalFilesDir(Environment.DIRECTORY_MUSIC) ?: File(stateDir, "downloads")
        return File(base, "Aria/FavoriteCache").apply { mkdirs() }
    }

    fun isAutoCacheEnabled(): Boolean = prefs.getBoolean(KEY_AUTO_CACHE, true)

    fun setAutoCacheEnabled(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_AUTO_CACHE, enabled).apply()
    }

    fun getCustomTreeUriString(): String? = prefs.getString(KEY_CUSTOM_TREE_URI, null)?.takeIf { it.isNotBlank() }

    private fun activeSafTreeUri(): Uri? {
        val raw = getCustomTreeUriString() ?: return null
        val uri = runCatching { Uri.parse(raw) }.getOrNull() ?: return null
        val hasPerm = context.contentResolver.persistedUriPermissions.any {
            it.uri == uri && it.isReadPermission && it.isWritePermission
        }
        if (!hasPerm) return null
        return runCatching {
            val docId = DocumentsContract.getTreeDocumentId(uri)
            val docUri = DocumentsContract.buildDocumentUriUsingTree(uri, docId)
            context.contentResolver.query(docUri, arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID), null, null, null)?.use { c ->
                if (c.moveToFirst()) uri else null
            }
        }.getOrNull()
    }

    fun getDisplayPath(): String {
        val safUri = activeSafTreeUri()
        if (safUri != null) {
            val docId = runCatching { DocumentsContract.getTreeDocumentId(safUri) }.getOrNull()
            if (!docId.isNullOrBlank()) {
                return if (docId.startsWith("primary:", ignoreCase = true)) {
                    "内部存储/${docId.substringAfter(':')}"
                } else {
                    docId
                }
            }
            return safUri.toString()
        }
        return defaultCacheDir().absolutePath
    }

    private fun loadFromDisk() {
        synchronized(lock) {
            entries.clear()
            if (indexFile.exists()) {
                runCatching {
                    val obj = JSONObject(indexFile.readText())
                    for (k in obj.keys()) {
                        obj.optJSONObject(k)?.let { entryObj ->
                            FavoriteCacheEntry.fromJson(entryObj)?.let { entries[k] = it }
                        }
                    }
                }
            }

            unrecognized.clear()
            if (unrecognizedFile.exists()) {
                runCatching {
                    val obj = JSONObject(unrecognizedFile.readText())
                    for (k in obj.keys()) {
                        val item = obj.optJSONObject(k) ?: continue
                        unrecognized[k] = UnrecognizedEntry(
                            key = k,
                            reason = item.optString("reason", "音频时长不足45秒"),
                            durationMs = item.optLong("durationMs", 0L),
                            markedAt = item.optLong("markedAt", 0L)
                        )
                    }
                }
            }
        }
    }

    private fun persistIndexLocked() {
        val root = JSONObject()
        for ((k, v) in entries) {
            root.put(k, v.toJson())
        }
        atomicWriteText(indexFile, root.toString(2))
    }

    private fun persistUnrecognizedLocked() {
        val root = JSONObject()
        for ((k, v) in unrecognized) {
            root.put(
                k,
                JSONObject()
                    .put("reason", v.reason)
                    .put("durationMs", v.durationMs)
                    .put("markedAt", v.markedAt)
            )
        }
        atomicWriteText(unrecognizedFile, root.toString(2))
    }

    private fun atomicWriteText(target: File, text: String) {
        runCatching {
            val tmp = File(target.parentFile, "${target.name}.${UUID.randomUUID()}.tmp")
            tmp.writeText(text)
            if (target.exists()) target.delete()
            if (!tmp.renameTo(target)) {
                tmp.copyTo(target, overwrite = true)
                tmp.delete()
            }
        }
    }

    fun bumpTrackGeneration(trackKey: String): Long {
        return trackGenerations.compute(trackKey) { _, prev -> (prev ?: 0L) + 1L } ?: 1L
    }

    fun currentTrackGeneration(trackKey: String): Long = trackGenerations[trackKey] ?: 0L

    // ---- Unrecognized (<45s) Filtering ----

    fun isTrackUnrecognized(trackKey: String): Boolean = synchronized(lock) {
        unrecognized.containsKey(trackKey)
    }

    fun isLxSourceUnrecognized(trackKey: String, lxSourceId: String): Boolean = synchronized(lock) {
        unrecognized.containsKey("$trackKey|lx:$lxSourceId")
    }

    fun markTrackUnrecognized(trackKey: String, durationMs: Long, reason: String = "音频时长不足45秒，无法识别") {
        synchronized(lock) {
            unrecognized[trackKey] = UnrecognizedEntry(
                key = trackKey,
                reason = reason,
                durationMs = durationMs,
                markedAt = System.currentTimeMillis()
            )
            persistUnrecognizedLocked()
        }
    }

    fun markLxSourceUnrecognized(trackKey: String, lxSourceId: String, durationMs: Long) {
        synchronized(lock) {
            val k = "$trackKey|lx:$lxSourceId"
            unrecognized[k] = UnrecognizedEntry(
                key = k,
                reason = "音源 $lxSourceId 返回音频不足45秒",
                durationMs = durationMs,
                markedAt = System.currentTimeMillis()
            )
            persistUnrecognizedLocked()
        }
    }

    fun clearUnrecognizedForTrack(trackKey: String) {
        synchronized(lock) {
            val prefix = "$trackKey|lx:"
            val removed = unrecognized.keys.filter { it == trackKey || it.startsWith(prefix) }
            if (removed.isNotEmpty()) {
                removed.forEach { unrecognized.remove(it) }
                persistUnrecognizedLocked()
            }
        }
    }

    fun clearUnrecognizedForLxSource(lxSourceId: String) {
        synchronized(lock) {
            val suffix = "|lx:$lxSourceId"
            val toRemove = unrecognized.keys.filter { it.endsWith(suffix) || !it.contains("|lx:") }
            if (toRemove.isNotEmpty()) {
                toRemove.forEach { unrecognized.remove(it) }
                persistUnrecognizedLocked()
            }
        }
    }

    fun clearAllUnrecognized() {
        synchronized(lock) {
            if (unrecognized.isNotEmpty()) {
                unrecognized.clear()
                persistUnrecognizedLocked()
            }
        }
    }

    fun unrecognizedTrackKeys(): Set<String> = synchronized(lock) {
        unrecognized.keys.filterNot { it.contains("|lx:") }.toHashSet()
    }

    // ---- Cache Lookup & Validation ----

    fun lookupPlayableEntry(trackKey: String): FavoriteCacheEntry? {
        val entry = synchronized(lock) { entries[trackKey] } ?: return null
        if (!entryExistsAndValid(entry)) {
            removeEntry(trackKey)
            return null
        }
        if (entry.durationMs in 1L until MIN_VALID_AUDIO_DURATION_MS) {
            removeEntry(trackKey)
            markTrackUnrecognized(trackKey, entry.durationMs)
            return null
        }
        return entry
    }

    fun hasValidCache(trackKey: String): Boolean = lookupPlayableEntry(trackKey) != null

    fun snapshot(
        isSyncing: Boolean = false,
        syncingTrackName: String? = null,
        syncingDone: Int = 0,
        syncingTotal: Int = 0
    ): FavoriteCacheSnapshot {
        val (count, bytes, keys, unrec) = synchronized(lock) {
            val kSet = entries.keys.toHashSet()
            val totalB = entries.values.sumOf { it.sizeBytes }
            val uSet = unrecognized.keys.filterNot { it.contains("|lx:") }.toHashSet()
            Tuple4(entries.size, totalB, kSet, uSet)
        }
        return FavoriteCacheSnapshot(
            enabled = isAutoCacheEnabled(),
            customTreeUri = getCustomTreeUriString(),
            displayPath = getDisplayPath(),
            cachedCount = count,
            totalBytes = bytes,
            cachedKeys = keys,
            unrecognizedKeys = unrec,
            isSyncing = isSyncing,
            syncingTrackName = syncingTrackName,
            syncingDone = syncingDone,
            syncingTotal = syncingTotal
        )
    }

    private data class Tuple4<A, B, C, D>(val a: A, val b: B, val c: C, val d: D)

    private fun entryExistsAndValid(entry: FavoriteCacheEntry): Boolean {
        return if (entry.isSafUri) {
            runCatching {
                val uri = Uri.parse(entry.fileUri)
                context.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { c ->
                    if (!c.moveToFirst()) return false
                    val idx = c.getColumnIndex(OpenableColumns.SIZE)
                    val sz = if (idx >= 0 && !c.isNull(idx)) c.getLong(idx) else entry.sizeBytes
                    sz >= MIN_AUDIO_BYTES
                } ?: false
            }.getOrDefault(false)
        } else {
            val file = uriStringToFile(entry.fileUri) ?: return false
            file.exists() && file.length() >= MIN_AUDIO_BYTES
        }
    }

    private fun uriStringToFile(uriStr: String): File? {
        return runCatching {
            val uri = Uri.parse(uriStr)
            if (uri.scheme == "file") uri.path?.let { File(it) }
            else File(uriStr)
        }.getOrNull()
    }

    // ---- Deletion / Cleanup ----

    fun removeEntry(trackKey: String): Boolean {
        bumpTrackGeneration(trackKey)
        val removed = synchronized(lock) {
            val e = entries.remove(trackKey)
            if (e != null) {
                persistIndexLocked()
            }
            e
        } ?: return false
        deletePhysicalFile(removed)
        return true
    }

    fun pruneNotInFavorites(favoriteKeys: Set<String>): Int {
        val toRemove = synchronized(lock) {
            entries.keys.filterNot { it in favoriteKeys }
        }
        var count = 0
        for (key in toRemove) {
            if (removeEntry(key)) count++
        }
        return count
    }

    fun removeByLxSourceId(lxSourceId: String): Int {
        val toRemove = synchronized(lock) {
            entries.values.filter { it.lxSourceId == lxSourceId }.map { it.trackKey }
        }
        var count = 0
        for (key in toRemove) {
            if (removeEntry(key)) count++
        }
        return count
    }

    fun clearAll(): Int {
        val allEntries = synchronized(lock) {
            val list = entries.values.toList()
            entries.clear()
            persistIndexLocked()
            list
        }
        allEntries.forEach {
            bumpTrackGeneration(it.trackKey)
            deletePhysicalFile(it)
        }
        runCatching {
            defaultCacheDir().listFiles()?.forEach { f ->
                if (f.isFile) f.delete()
            }
        }
        return allEntries.size
    }

    private fun deletePhysicalFile(entry: FavoriteCacheEntry) {
        runCatching {
            if (entry.isSafUri) {
                DocumentsContract.deleteDocument(context.contentResolver, Uri.parse(entry.fileUri))
            } else {
                uriStringToFile(entry.fileUri)?.delete()
            }
        }
    }

    // ---- Directory Selection & Migration ----

    suspend fun setCustomDirectoryTreeUri(newTreeUri: Uri?): Boolean = withContext(Dispatchers.IO) {
        if (newTreeUri != null) {
            runCatching {
                val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                context.contentResolver.takePersistableUriPermission(newTreeUri, flags)
            }
        }
        val oldSafUri = activeSafTreeUri()
        val oldUriStr = oldSafUri?.toString()
        val newUriStr = newTreeUri?.toString()
        if (oldUriStr == newUriStr) return@withContext true

        val existingList = synchronized(lock) { entries.values.toList() }

        if (newTreeUri != null) {
            prefs.edit().putString(KEY_CUSTOM_TREE_URI, newTreeUri.toString()).apply()
        } else {
            prefs.edit().remove(KEY_CUSTOM_TREE_URI).apply()
        }

        val targetSaf = activeSafTreeUri()
        val newMap = LinkedHashMap<String, FavoriteCacheEntry>()
        for (entry in existingList) {
            val migrated = migrateSingleEntry(entry, targetSaf)
            if (migrated != null) {
                newMap[migrated.trackKey] = migrated
            }
            deletePhysicalFile(entry)
        }
        synchronized(lock) {
            entries.clear()
            entries.putAll(newMap)
            persistIndexLocked()
        }
        true
    }

    private fun migrateSingleEntry(entry: FavoriteCacheEntry, targetSaf: Uri?): FavoriteCacheEntry? {
        return runCatching {
            val input: InputStream = if (entry.isSafUri) {
                context.contentResolver.openInputStream(Uri.parse(entry.fileUri))
            } else {
                uriStringToFile(entry.fileUri)?.takeIf { it.exists() }?.inputStream()
            } ?: return null

            input.use { ins ->
                if (targetSaf != null) {
                    val mime = mimeTypeForFilename(entry.fileName)
                    val docUri = createOrReplaceSafFile(targetSaf, entry.fileName, mime) ?: return null
                    context.contentResolver.openOutputStream(docUri, "w")?.use { out ->
                        ins.copyTo(out)
                    } ?: return null
                    entry.copy(fileUri = docUri.toString(), isSafUri = true)
                } else {
                    val dir = defaultCacheDir()
                    val dest = File(dir, entry.fileName)
                    val part = File(dir, "${entry.fileName}.${UUID.randomUUID()}.part")
                    part.outputStream().use { out -> ins.copyTo(out) }
                    if (dest.exists()) dest.delete()
                    if (!part.renameTo(dest)) {
                        part.copyTo(dest, overwrite = true)
                        part.delete()
                    }
                    entry.copy(fileUri = Uri.fromFile(dest).toString(), isSafUri = false)
                }
            }
        }.getOrNull()
    }

    // ---- Download, Validate (>= 45s) & Store as Music File ----

    suspend fun downloadAndValidateToTemp(
        url: String,
        headers: Map<String, String> = emptyMap(),
        qualityHint: String = "320k"
    ): DownloadAudioOutcome = withContext(Dispatchers.IO) {
        val tempFile = File(tempDir, "dl_${UUID.randomUUID()}.part")
        var conn: HttpURLConnection? = null
        try {
            var currentUrl = url
            var redirects = 0
            while (true) {
                coroutineContext.ensureActive()
                conn = (URL(currentUrl).openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = false
                    connectTimeout = 10_000
                    readTimeout = 30_000
                    requestMethod = "GET"
                    var hasUa = false
                    for ((k, v) in headers) {
                        if (k.equals("user-agent", ignoreCase = true)) hasUa = true
                        setRequestProperty(k, v)
                    }
                    if (!hasUa) {
                        setRequestProperty(
                            "User-Agent",
                            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36"
                        )
                    }
                }
                val code = conn.responseCode
                if (code in 300..399 && redirects < 8) {
                    val loc = conn.getHeaderField("Location")
                    conn.disconnect()
                    if (loc.isNullOrBlank()) {
                        return@withContext DownloadAudioOutcome.Failed("重定向地址为空")
                    }
                    currentUrl = URL(URL(currentUrl), loc).toString()
                    redirects++
                    continue
                }
                if (code !in 200..299) {
                    return@withContext DownloadAudioOutcome.Failed("HTTP $code")
                }
                break
            }

            val activeConn = conn ?: return@withContext DownloadAudioOutcome.Failed("连接失败")
            val contentType = activeConn.contentType.orEmpty().lowercase()
            if (contentType.contains("text/html") ||
                contentType.contains("application/json") ||
                contentType.contains("text/plain") ||
                contentType.contains("xml")
            ) {
                return@withContext DownloadAudioOutcome.Failed("返回了非音频内容 ($contentType)")
            }

            val expectedLen = activeConn.contentLengthLong
            var written = 0L
            activeConn.inputStream.use { ins ->
                tempFile.outputStream().use { out ->
                    val buf = ByteArray(32 * 1024)
                    while (true) {
                        coroutineContext.ensureActive()
                        val n = ins.read(buf)
                        if (n <= 0) break
                        out.write(buf, 0, n)
                        written += n
                    }
                    out.flush()
                }
            }

            if (written < MIN_AUDIO_BYTES) {
                tempFile.delete()
                return@withContext DownloadAudioOutcome.Failed("音频文件过小 ($written bytes)")
            }
            if (expectedLen > 0 && written != expectedLen) {
                tempFile.delete()
                return@withContext DownloadAudioOutcome.Failed("音频下载不完整 ($written / $expectedLen)")
            }

            val durationMs = probeLocalAudioDurationMs(tempFile)
            if (durationMs in 1L until MIN_VALID_AUDIO_DURATION_MS) {
                tempFile.delete()
                return@withContext DownloadAudioOutcome.ShortAudio(durationMs)
            }

            val ext = inferAudioExtension(currentUrl, contentType, qualityHint)
            DownloadAudioOutcome.Success(
                tempFile = tempFile,
                ext = ext,
                durationMs = durationMs,
                sizeBytes = written
            )
        } catch (ce: kotlinx.coroutines.CancellationException) {
            tempFile.delete()
            throw ce
        } catch (t: Throwable) {
            tempFile.delete()
            DownloadAudioOutcome.Failed(t.message ?: "下载异常")
        } finally {
            runCatching { conn?.disconnect() }
        }
    }

    suspend fun commitTempAudioFile(
        tempFile: File,
        track: FfiTrack,
        ext: String,
        quality: String,
        actualSource: String,
        lxSourceId: String?,
        durationMs: Long,
        expectedGen: Long,
        stillFavoritedCheck: () -> Boolean
    ): FavoriteCacheEntry? = withContext(Dispatchers.IO) {
        val tKey = track.trackKey()
        try {
            if (!tempFile.exists() || tempFile.length() < MIN_AUDIO_BYTES) {
                return@withContext null
            }
            if (durationMs in 1L until MIN_VALID_AUDIO_DURATION_MS) {
                return@withContext null
            }
            if (!stillFavoritedCheck() || currentTrackGeneration(tKey) != expectedGen) {
                return@withContext null
            }

            val fileName = chooseSongFileName(track, tKey, ext)
            val safTree = activeSafTreeUri()

            // Remove any previous cached file for this trackKey before writing the new one
            val prev = synchronized(lock) { entries[tKey] }
            if (prev != null && prev.fileName != fileName) {
                deletePhysicalFile(prev)
            }

            val sizeBytes = tempFile.length()
            val (fileUri, isSaf) = if (safTree != null) {
                val mime = mimeTypeForFilename(fileName)
                val docUri = createOrReplaceSafFile(safTree, fileName, mime) ?: return@withContext null
                context.contentResolver.openOutputStream(docUri, "w")?.use { out ->
                    tempFile.inputStream().use { ins -> ins.copyTo(out) }
                } ?: return@withContext null
                docUri.toString() to true
            } else {
                val dir = defaultCacheDir()
                val dest = File(dir, fileName)
                val part = File(dir, "$fileName.${UUID.randomUUID()}.part")
                tempFile.inputStream().use { ins ->
                    part.outputStream().use { out -> ins.copyTo(out) }
                }
                if (dest.exists()) dest.delete()
                if (!part.renameTo(dest)) {
                    part.copyTo(dest, overwrite = true)
                    part.delete()
                }
                Uri.fromFile(dest).toString() to false
            }

            // Re-check favorite & generation right before committing index
            if (!stillFavoritedCheck() || currentTrackGeneration(tKey) != expectedGen) {
                runCatching {
                    if (isSaf) DocumentsContract.deleteDocument(context.contentResolver, Uri.parse(fileUri))
                    else uriStringToFile(fileUri)?.delete()
                }
                return@withContext null
            }

            val entry = FavoriteCacheEntry(
                trackKey = tKey,
                source = track.source,
                id = track.id,
                name = track.name,
                artist = track.artist,
                fileName = fileName,
                fileUri = fileUri,
                isSafUri = isSaf,
                quality = quality,
                actualSource = actualSource,
                lxSourceId = lxSourceId,
                durationMs = durationMs,
                sizeBytes = sizeBytes,
                cachedAt = System.currentTimeMillis()
            )
            synchronized(lock) {
                entries[tKey] = entry
                persistIndexLocked()
            }
            entry
        } finally {
            runCatching { tempFile.delete() }
        }
    }

    private fun createOrReplaceSafFile(treeUri: Uri, fileName: String, mimeType: String): Uri? {
        val cr = context.contentResolver
        val treeDocId = DocumentsContract.getTreeDocumentId(treeUri)
        val parentDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, treeDocId)
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, treeDocId)

        // Delete existing document with identical name if present
        runCatching {
            cr.query(
                childrenUri,
                arrayOf(
                    DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                    DocumentsContract.Document.COLUMN_DISPLAY_NAME
                ),
                null,
                null,
                null
            )?.use { cursor ->
                val idIdx = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
                val nameIdx = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
                while (cursor.moveToNext()) {
                    val existingName = cursor.getString(nameIdx)
                    if (existingName.equals(fileName, ignoreCase = true)) {
                        val existingDocId = cursor.getString(idIdx)
                        val existingUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, existingDocId)
                        DocumentsContract.deleteDocument(cr, existingUri)
                    }
                }
            }
        }

        return DocumentsContract.createDocument(cr, parentDocUri, mimeType, fileName)
    }

    private fun chooseSongFileName(track: FfiTrack, trackKey: String, ext: String): String {
        val rawBase = if (track.artist.trim().isEmpty()) {
            track.name.trim()
        } else {
            "${track.artist.trim()} - ${track.name.trim()}"
        }
        val base = sanitizeFilename(rawBase).ifBlank { "track_${track.id}" }
        val candidate = "$base.$ext"
        val occupiedByOther = synchronized(lock) {
            entries.any { (k, e) -> k != trackKey && e.fileName.equals(candidate, ignoreCase = true) }
        }
        if (!occupiedByOther) {
            return candidate
        }
        val safeId = sanitizeFilename("${track.source}_${track.id}")
        return "$base [$safeId].$ext"
    }

    private fun sanitizeFilename(raw: String): String {
        val cleaned = raw
            .replace(Regex("[\\\\/:*?\"<>|\\r\\n\\t]+"), "_")
            .replace(Regex("\\s+"), " ")
            .trim()
            .trim('.')
        return if (cleaned.length > 120) cleaned.take(120).trim() else cleaned
    }

    companion object {
        private const val KEY_AUTO_CACHE = "auto_cache_favorites"
        private const val KEY_CUSTOM_TREE_URI = "custom_tree_uri"

        fun probeLocalAudioDurationMs(file: File): Long {
            val retriever = MediaMetadataRetriever()
            return try {
                retriever.setDataSource(file.absolutePath)
                retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
            } catch (_: Throwable) {
                0L
            } finally {
                runCatching { retriever.release() }
            }
        }

        suspend fun probeRemoteAudioDurationMs(
            url: String,
            headers: Map<String, String> = emptyMap()
        ): Long = withContext(Dispatchers.IO) {
            withTimeoutOrNull(3_800L) {
                val retriever = MediaMetadataRetriever()
                try {
                    retriever.setDataSource(url, headers)
                    retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
                } catch (_: Throwable) {
                    0L
                } finally {
                    runCatching { retriever.release() }
                }
            } ?: 0L
        }

        fun inferAudioExtension(url: String, contentType: String, quality: String): String {
            val ct = contentType.lowercase()
            if (ct.contains("flac")) return "flac"
            if (ct.contains("mp4") || ct.contains("m4a") || ct.contains("aac")) return "m4a"
            if (ct.contains("ogg") || ct.contains("opus")) return "ogg"
            if (ct.contains("wav")) return "wav"
            if (ct.contains("mpeg") || ct.contains("mp3")) return "mp3"

            val pathPart = url.substringBefore('?').lowercase()
            when {
                pathPart.endsWith(".flac") -> return "flac"
                pathPart.endsWith(".m4a") -> return "m4a"
                pathPart.endsWith(".ogg") -> return "ogg"
                pathPart.endsWith(".wav") -> return "wav"
                pathPart.endsWith(".mp3") -> return "mp3"
            }

            val q = quality.lowercase()
            return if (q.contains("flac") || q.contains("hires")) "flac" else "mp3"
        }

        fun mimeTypeForFilename(fileName: String): String {
            return when (fileName.substringAfterLast('.', "").lowercase()) {
                "flac" -> "audio/flac"
                "m4a", "mp4" -> "audio/mp4"
                "ogg", "opus" -> "audio/ogg"
                "wav" -> "audio/wav"
                else -> "audio/mpeg"
            }
        }
    }
}
