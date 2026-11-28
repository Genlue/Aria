package com.aria.music.ui

import android.app.Application
import android.content.ComponentName
import android.net.Uri
import android.os.Bundle
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionToken
import com.aria.music.AriaApplication
import com.aria.music.data.AndroidUpdateInfo
import com.aria.music.data.AppUpdater
import com.aria.music.data.LrcParser
import com.aria.music.data.LyricLine
import com.aria.music.data.PlayMode
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.lx.LxInitResult
import com.aria.music.playback.AriaPlaybackService
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.guava.await
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import uniffi.aria_uniffi.FfiAppSettings
import uniffi.aria_uniffi.FfiCacheStats
import uniffi.aria_uniffi.FfiChartInfo
import uniffi.aria_uniffi.FfiDownloadRecord
import uniffi.aria_uniffi.FfiLxSourceMeta
import uniffi.aria_uniffi.FfiPlaylistDetail
import uniffi.aria_uniffi.FfiPlaylistSummary
import uniffi.aria_uniffi.FfiTrack
import uniffi.aria_uniffi.FfiTrackPlayStat
import uniffi.aria_uniffi.FfiUserPlaylist
import uniffi.aria_uniffi.FfiWebDavConfig

enum class MainTab(val label: String) {
    DISCOVER("发现"),
    SEARCH("搜索"),
    LIBRARY("音乐库"),
    SOURCES("音源"),
    SETTINGS("设置")
}

data class PlaybackProgress(
    val currentMs: Long = 0L,
    val durationMs: Long = 0L
)

data class AriaUiState(
    val activeTab: MainTab = MainTab.DISCOVER,
    val discoverSource: String = "wy",
    val hotPlaylists: List<FfiPlaylistSummary> = emptyList(),
    val charts: List<FfiChartInfo> = emptyList(),
    val selectedChartId: String = "",
    val chartTracks: List<FfiTrack> = emptyList(),
    val openedPlaylist: FfiPlaylistDetail? = null,
    val isLoadingDiscover: Boolean = false,

    val searchQuery: String = "",
    val searchSource: String = "all",
    val searchResults: List<FfiTrack> = emptyList(),
    val isSearching: Boolean = false,

    val favorites: List<FfiTrack> = emptyList(),
    val favoriteKeys: Set<String> = emptySet(),
    val playlists: List<FfiUserPlaylist> = emptyList(),
    val history: List<FfiTrack> = emptyList(),
    val playStats: List<FfiTrackPlayStat> = emptyList(),
    val downloads: List<FfiDownloadRecord> = emptyList(),
    val localTracks: List<FfiTrack> = emptyList(),
    val settings: FfiAppSettings? = null,
    val cacheStats: FfiCacheStats? = null,

    val lxSources: List<FfiLxSourceMeta> = emptyList(),
    val lxInitResults: Map<String, LxInitResult> = emptyMap(),
    val lxTestResults: Map<String, Pair<Boolean, String>> = emptyMap(),
    val testingLxSourceId: String? = null,

    val currentTrack: FfiTrack? = null,
    val queue: List<FfiTrack> = emptyList(),
    val queueIndex: Int? = null,
    val playMode: PlayMode = PlayMode.LOOP_LIST,
    val isPlaying: Boolean = false,
    val isLoadingStream: Boolean = false,
    val activeQuality: String? = null,
    val activeSourceLabel: String? = null,
    val lyrics: List<LyricLine> = emptyList(),
    val activeLyricIndex: Int? = null,

    val nowPlayingExpanded: Boolean = false,
    val showQueueSheet: Boolean = false,
    val showEqSheet: Boolean = false,
    val playlistPickerTrack: FfiTrack? = null,
    val fallbackPickerTrack: FfiTrack? = null,
    val fallbackCandidates: List<FfiTrack> = emptyList(),
    val loadingFallback: Boolean = false,

    val appVersion: String = "",
    val updateInfo: AndroidUpdateInfo? = null,
    val isCheckingUpdate: Boolean = false,
    val isDownloadingUpdate: Boolean = false,
    val updateDownloadProgress: Float? = null,
    val downloadedApkPath: String? = null,

    val toastMessage: String? = null
)

class AriaViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as AriaApplication
    private val repo = app.repository
    private val lxEngine = app.lxEngine

    private val _ui = MutableStateFlow(AriaUiState())
    val ui: StateFlow<AriaUiState> = _ui.asStateFlow()

    private val _progress = MutableStateFlow(PlaybackProgress())
    val progress: StateFlow<PlaybackProgress> = _progress.asStateFlow()

    private var mediaController: MediaController? = null
    private var playGeneration: Long = 0L
    private var lxSyncJob: Job? = null
    private var playStreamJob: Job? = null
    private var playLyricJob: Job? = null
    private val shuffleHistory = mutableListOf<String>()
    private var listenAccumMs: Long = 0L
    private var lastTickMs: Long = 0L
    private var listenCounted: Boolean = false

    init {
        connectMediaController()
        loadInitialData()
        startProgressLoop()
    }

    private fun connectMediaController() {
        viewModelScope.launch {
            runCatching {
                val token = SessionToken(app, ComponentName(app, AriaPlaybackService::class.java))
                val controller = MediaController.Builder(app, token).buildAsync().await()
                mediaController = controller
                controller.addListener(object : Player.Listener {
                    override fun onIsPlayingChanged(isPlaying: Boolean) {
                        _ui.update { it.copy(isPlaying = isPlaying) }
                    }

                    override fun onPlaybackStateChanged(playbackState: Int) {
                        if (playbackState == Player.STATE_ENDED) {
                            handleTrackEnded()
                        }
                    }

                    override fun onPlayerError(error: PlaybackException) {
                        _ui.update { it.copy(isLoadingStream = false) }
                        showToast("播放出错：${error.message ?: "流不可用"}")
                    }
                })
                _ui.value.settings?.eqBands?.let { applyEqualizerBands(it) }
            }
        }
    }

    private fun startProgressLoop() {
        viewModelScope.launch {
            while (isActive) {
                val playing = _ui.value.isPlaying
                delay(if (playing) 320L else 900L)
                val mc = mediaController ?: continue
                if (_ui.value.currentTrack == null) continue
                val pos = mc.currentPosition.coerceAtLeast(0L)
                val dur = mc.duration.takeIf { it > 0L } ?: _progress.value.durationMs
                updateLyricAndStats(pos, dur)
            }
        }
    }

    private fun updateLyricAndStats(posMs: Long, durMs: Long) {
        val state = _ui.value
        val prevProg = _progress.value
        if (prevProg.currentMs != posMs || prevProg.durationMs != durMs) {
            _progress.value = PlaybackProgress(posMs, durMs)
        }
        var nextLyricIdx: Int? = null
        val lyrics = state.lyrics
        if (lyrics.isNotEmpty()) {
            var lo = 0
            var hi = lyrics.lastIndex
            val target = posMs + 120L
            while (lo <= hi) {
                val mid = (lo + hi) ushr 1
                if (lyrics[mid].timeMs <= target) {
                    nextLyricIdx = mid
                    lo = mid + 1
                } else {
                    hi = mid - 1
                }
            }
        }
        if (posMs > lastTickMs && posMs - lastTickMs < 2000L && state.isPlaying) {
            listenAccumMs += (posMs - lastTickMs)
        }
        lastTickMs = posMs
        if (!listenCounted && listenAccumMs >= 15_000L && state.currentTrack != null) {
            listenCounted = true
            val track = state.currentTrack
            val played = listenAccumMs
            viewModelScope.launch {
                runCatching { repo.recordPlayStat(track, played) }
                _ui.update { it.copy(playStats = repo.listPlayStats()) }
            }
        }
        if (nextLyricIdx != state.activeLyricIndex) {
            _ui.update { it.copy(activeLyricIndex = nextLyricIdx) }
        }
    }

    private fun loadInitialData() {
        viewModelScope.launch {
            val lib = repo.loadLibrary()
            val sources = repo.listLxSources()
            val stats = repo.listPlayStats()
            val downloads = repo.listDownloads()
            val cache = repo.getCacheStats()
            val mode = PlayMode.fromId(lib.settings.playMode)
            val ver = AppUpdater.currentVersion(app)
            _ui.update {
                it.copy(
                    favorites = lib.favorites,
                    favoriteKeys = lib.favorites.mapTo(HashSet(lib.favorites.size)) { t -> t.trackKey() },
                    playlists = lib.playlists,
                    history = lib.history,
                    settings = lib.settings,
                    playMode = mode,
                    playStats = stats,
                    downloads = downloads,
                    lxSources = sources,
                    cacheStats = cache,
                    appVersion = ver
                )
            }
            launchLxSync(lib.settings)
            loadDiscoverData(_ui.value.discoverSource)
            scanLocalAudio()
            checkForUpdates(silent = true)
        }
    }

    fun selectTab(tab: MainTab) {
        _ui.update { it.copy(activeTab = tab) }
    }

    fun showToast(msg: String) {
        _ui.update { it.copy(toastMessage = msg) }
    }

    fun clearToast() {
        _ui.update { it.copy(toastMessage = null) }
    }

    // ---- Discover ----

    fun loadDiscoverData(source: String) {
        _ui.update { it.copy(discoverSource = source, openedPlaylist = null, isLoadingDiscover = true) }
        viewModelScope.launch {
            val playlists = runCatching { repo.getHotPlaylists(source, 1, 12) }.getOrDefault(emptyList())
            val charts = runCatching { repo.getCharts(source) }.getOrDefault(emptyList())
            val firstId = charts.firstOrNull()?.id.orEmpty()
            val tracks = if (firstId.isNotEmpty()) {
                runCatching { repo.getChartTracks(source, firstId, 1, 50).tracks }.getOrDefault(emptyList())
            } else emptyList()
            _ui.update {
                it.copy(
                    hotPlaylists = playlists,
                    charts = charts,
                    selectedChartId = firstId,
                    chartTracks = tracks,
                    isLoadingDiscover = false
                )
            }
        }
    }

    fun selectChart(chartId: String) {
        val src = _ui.value.discoverSource
        _ui.update { it.copy(selectedChartId = chartId, isLoadingDiscover = true) }
        viewModelScope.launch {
            val tracks = runCatching { repo.getChartTracks(src, chartId, 1, 50).tracks }.getOrDefault(emptyList())
            _ui.update { it.copy(chartTracks = tracks, isLoadingDiscover = false) }
        }
    }

    fun openDiscoverPlaylist(summary: FfiPlaylistSummary) {
        _ui.update { it.copy(isLoadingDiscover = true) }
        viewModelScope.launch {
            val detail = runCatching { repo.getPlaylistTracks(summary.source, summary.id) }.getOrNull()
            _ui.update { it.copy(openedPlaylist = detail, isLoadingDiscover = false) }
        }
    }

    fun closeDiscoverPlaylist() {
        _ui.update { it.copy(openedPlaylist = null) }
    }

    // ---- Search ----

    fun updateSearchQuery(q: String) {
        _ui.update { it.copy(searchQuery = q) }
    }

    fun updateSearchSource(source: String) {
        _ui.update { it.copy(searchSource = source) }
        if (_ui.value.searchQuery.isNotBlank()) search()
    }

    fun search() {
        val q = _ui.value.searchQuery.trim()
        if (q.isEmpty()) return
        val src = _ui.value.searchSource
        val limit = _ui.value.settings?.pageSize?.toInt() ?: 50
        _ui.update { it.copy(isSearching = true, activeTab = MainTab.SEARCH) }
        viewModelScope.launch {
            runCatching { repo.search(src, q, 1, limit) }
                .onSuccess { res -> _ui.update { it.copy(searchResults = res.tracks, isSearching = false) } }
                .onFailure { err ->
                    _ui.update { it.copy(isSearching = false) }
                    showToast("搜索失败：${err.message}")
                }
        }
    }

    // ---- Playback ----

    fun playTracks(tracks: List<FfiTrack>, startIndex: Int = 0) {
        if (tracks.isEmpty()) return
        val safeIdx = startIndex.coerceIn(0, tracks.lastIndex)
        _ui.update { it.copy(queue = tracks, queueIndex = safeIdx) }
        playTrackInternal(tracks[safeIdx])
    }

    fun playSingle(track: FfiTrack) {
        val currentQueue = _ui.value.queue.toMutableList()
        val existingIdx = currentQueue.indexOfFirst { it.trackKey() == track.trackKey() }
        val nextIdx = if (existingIdx >= 0) existingIdx else {
            currentQueue.add(0, track)
            0
        }
        _ui.update { it.copy(queue = currentQueue, queueIndex = nextIdx) }
        playTrackInternal(track)
    }

    fun enqueueNext(track: FfiTrack) {
        val q = _ui.value.queue.toMutableList()
        q.removeAll { it.trackKey() == track.trackKey() }
        val cur = _ui.value.queueIndex
        if (cur != null && cur + 1 <= q.size) q.add(cur + 1, track) else q.add(track)
        _ui.update { it.copy(queue = q) }
        showToast("已加入下一首播放：${track.name}")
    }

    fun togglePlay() {
        val mc = mediaController ?: return
        if (_ui.value.currentTrack == null) {
            val q = _ui.value.queue
            if (q.isNotEmpty()) playTracks(q, 0)
            return
        }
        if (mc.isPlaying) mc.pause() else mc.play()
    }

    fun seekTo(ms: Long) {
        val clamped = ms.coerceAtLeast(0L)
        mediaController?.seekTo(clamped)
        _progress.update { it.copy(currentMs = clamped) }
    }

    fun cyclePlayMode() {
        val next = _ui.value.playMode.next()
        _ui.update { it.copy(playMode = next) }
        _ui.value.settings?.let { cur ->
            val updated = cur.copy(playMode = next.id)
            saveSettings(updated)
        }
        showToast("播放模式：${next.label}")
    }

    fun playNext() {
        val q = _ui.value.queue
        if (q.isEmpty()) return
        if (_ui.value.playMode == PlayMode.SHUFFLE && q.size > 1) {
            _ui.value.currentTrack?.let { shuffleHistory.add(it.trackKey()) }
            val cur = _ui.value.queueIndex ?: 0
            var next = (q.indices).random()
            if (next == cur) next = (cur + 1) % q.size
            _ui.update { it.copy(queueIndex = next) }
            playTrackInternal(q[next])
            return
        }
        val next = ((_ui.value.queueIndex ?: -1) + 1) % q.size
        _ui.update { it.copy(queueIndex = next) }
        playTrackInternal(q[next])
    }

    fun playPrev() {
        val q = _ui.value.queue
        if (q.isEmpty()) return
        if (_ui.value.playMode == PlayMode.SHUFFLE && shuffleHistory.isNotEmpty()) {
            val lastKey = shuffleHistory.removeAt(shuffleHistory.lastIndex)
            val idx = q.indexOfFirst { it.trackKey() == lastKey }
            if (idx >= 0) {
                _ui.update { it.copy(queueIndex = idx) }
                playTrackInternal(q[idx])
                return
            }
        }
        val cur = _ui.value.queueIndex ?: 0
        val prev = if (cur <= 0) q.lastIndex else cur - 1
        _ui.update { it.copy(queueIndex = prev) }
        playTrackInternal(q[prev])
    }

    private fun handleTrackEnded() {
        val state = _ui.value
        if (state.isLoadingStream) return
        val curTrack = state.currentTrack ?: return
        val activeMediaId = mediaController?.currentMediaItem?.mediaId
        if (activeMediaId != null && activeMediaId != curTrack.trackKey()) return

        if (state.playMode == PlayMode.LOOP_ONE) {
            playTrackInternal(curTrack)
        } else {
            playNext()
        }
    }

    private suspend fun tryResolveLxForTrack(
        orderedIds: List<String>,
        platform: String,
        track: FfiTrack,
        quality: String
    ): Triple<String, String, String>? {
        for (sid in orderedIds) {
            currentCoroutineContext().ensureActive()
            val initRes = _ui.value.lxInitResults[sid] ?: continue
            if (!initRes.ok || !initRes.platforms.contains(platform)) continue
            val lxRes = try {
                lxEngine.requestMusicUrl(platform, track, quality, sid)
            } catch (ce: CancellationException) {
                throw ce
            } catch (_: Throwable) {
                null
            } ?: continue
            val probeOk = runCatching { repo.audioProbeUrl(lxRes.url).ok }.getOrDefault(false)
            if (probeOk) {
                return Triple(lxRes.url, lxRes.quality, sid)
            }
        }
        return null
    }

    private fun playTrackInternal(track: FfiTrack) {
        val gen = ++playGeneration
        playStreamJob?.cancel()
        playLyricJob?.cancel()
        listenAccumMs = 0L
        lastTickMs = 0L
        listenCounted = false

        // Stop previous media synchronously so an expiring track cannot emit STATE_ENDED
        // and jump to the next song while the newly selected track is resolving.
        mediaController?.let { mc ->
            mc.stop()
            mc.clearMediaItems()
        }

        _progress.value = PlaybackProgress(0L, track.durationMs.toLong())
        _ui.update {
            it.copy(
                currentTrack = track,
                isPlaying = false,
                isLoadingStream = true,
                lyrics = emptyList(),
                activeLyricIndex = null
            )
        }

        // Record history incrementally without full library JNI roundtrip
        viewModelScope.launch {
            runCatching { repo.recordHistory(track) }
            val key = track.trackKey()
            _ui.update { cur ->
                val deduped = cur.history.filterNot { it.trackKey() == key }
                cur.copy(history = (listOf(track) + deduped).take(200))
            }
        }

        // Fetch lyrics (cache -> LX -> built-in)
        playLyricJob = viewModelScope.launch {
            lxSyncJob?.join()
            if (playGeneration != gen) return@launch
            val lyricData = repo.cacheLookupLyric(track) ?: run {
                val activeLx = activeReadyLxIds()
                var lxFound: uniffi.aria_uniffi.FfiLyricData? = null
                for (sid in activeLx) {
                    val res = try {
                        lxEngine.requestLyric(track.source, track, sid)
                    } catch (ce: CancellationException) {
                        throw ce
                    } catch (_: Throwable) {
                        null
                    }
                    if (res != null) {
                        lxFound = res
                        runCatching { repo.cacheSaveLyric(track, res) }
                        break
                    }
                }
                lxFound ?: runCatching { repo.getLyric(track) }.getOrNull()
            }
            if (playGeneration != gen || lyricData == null) return@launch
            val parsed = LrcParser.parse(lyricData.lyric, lyricData.tlyric)
            _ui.update { it.copy(lyrics = parsed) }
        }

        // Resolve stream URL (cache -> LX priority list + probe -> cross-source LX fallback + probe -> built-in)
        playStreamJob = viewModelScope.launch {
            try {
                lxSyncJob?.join()
                if (playGeneration != gen) return@launch
                val settings = _ui.value.settings
                val quality = settings?.quality ?: "320k"
                var playUri: String? = null
                var actualQuality = quality
                var actualSource = track.source

                if (track.source != "local") {
                    repo.cacheLookupAudio(track, quality)?.let { cached ->
                        playUri = cached.proxyUrl.ifBlank { cached.url }
                        actualQuality = cached.quality
                        actualSource = cached.source
                    }
                }

                if (playUri == null && track.source != "local") {
                    val activeLx = activeReadyLxIds()
                    val directHit = tryResolveLxForTrack(activeLx, track.source, track, quality)
                    if (directHit != null) {
                        val (rawUrl, q, _) = directHit
                        playUri = repo.audioProxyRegister(rawUrl, null, track, q, track.source)
                        actualQuality = q
                        actualSource = track.source
                    } else if (activeLx.isNotEmpty()) {
                        val cands = runCatching { repo.findFallbackCandidates(track) }.getOrDefault(emptyList())
                        for (cand in cands) {
                            if (playGeneration != gen) return@launch
                            val fbHit = tryResolveLxForTrack(activeLx, cand.source, cand, quality)
                            if (fbHit != null) {
                                val (rawUrl, q, _) = fbHit
                                playUri = repo.audioProxyRegister(rawUrl, null, track, q, cand.source)
                                actualQuality = q
                                actualSource = cand.source
                                break
                            }
                        }
                    }
                }

                if (playUri == null) {
                    val info = repo.getUrl(track, quality, false)
                    playUri = if (track.source == "local") info.url else info.proxyUrl.ifBlank { info.url }
                    actualQuality = info.quality
                    actualSource = info.source
                }

                if (playGeneration != gen) return@launch
                val uri = if (track.source == "local") Uri.fromFile(java.io.File(playUri!!)) else Uri.parse(playUri!!)
                val metadata = MediaMetadata.Builder()
                    .setTitle(track.name)
                    .setArtist(track.artist)
                    .setAlbumTitle(track.album)
                    .setArtworkUri(track.coverUrl?.let { Uri.parse(it) })
                    .build()
                val mediaItem = MediaItem.Builder()
                    .setUri(uri)
                    .setMediaId(track.trackKey())
                    .setMediaMetadata(metadata)
                    .build()

                val mc = mediaController
                mc?.setMediaItem(mediaItem)
                mc?.prepare()
                mc?.play()

                _ui.update {
                    it.copy(
                        isLoadingStream = false,
                        activeQuality = actualQuality.uppercase(),
                        activeSourceLabel = sourceLabel(actualSource)
                    )
                }
            } catch (ce: CancellationException) {
                throw ce
            } catch (e: Throwable) {
                if (playGeneration != gen) return@launch
                _ui.update { it.copy(isLoadingStream = false) }
                showToast("无法播放《${track.name}》：${e.message}")
            }
        }
    }

    // ---- Library & Playlists ----

    fun isFavorite(track: FfiTrack): Boolean =
        _ui.value.favoriteKeys.contains(track.trackKey())

    fun toggleFavorite(track: FfiTrack) {
        val key = track.trackKey()
        viewModelScope.launch {
            val added = repo.toggleFavorite(track)
            _ui.update { cur ->
                val nextFavs = if (added) {
                    listOf(track) + cur.favorites.filterNot { it.trackKey() == key }
                } else {
                    cur.favorites.filterNot { it.trackKey() == key }
                }
                cur.copy(
                    favorites = nextFavs,
                    favoriteKeys = nextFavs.mapTo(HashSet(nextFavs.size)) { it.trackKey() }
                )
            }
            showToast(if (added) "已添加到我喜欢的音乐" else "已取消喜欢")
        }
    }

    fun createPlaylist(name: String, tracks: List<FfiTrack> = emptyList()) {
        viewModelScope.launch {
            runCatching { repo.createPlaylist(name, tracks) }
                .onSuccess {
                    val lib = repo.loadLibrary()
                    _ui.update { state -> state.copy(playlists = lib.playlists) }
                    showToast("已创建歌单「$name」")
                }
                .onFailure { showToast(it.message ?: "创建失败") }
        }
    }

    fun deletePlaylist(id: String) {
        viewModelScope.launch {
            repo.deletePlaylist(id)
            val lib = repo.loadLibrary()
            _ui.update { it.copy(playlists = lib.playlists) }
        }
    }

    fun addTrackToPlaylist(track: FfiTrack, playlistId: String) {
        viewModelScope.launch {
            repo.addTracksToPlaylist(playlistId, listOf(track))
            val lib = repo.loadLibrary()
            _ui.update { it.copy(playlists = lib.playlists, playlistPickerTrack = null) }
            showToast("已添加到歌单")
        }
    }

    fun removeTrackFromPlaylist(trackKey: String, playlistId: String) {
        viewModelScope.launch {
            repo.removeTracksFromPlaylist(playlistId, listOf(trackKey))
            val lib = repo.loadLibrary()
            _ui.update { it.copy(playlists = lib.playlists) }
        }
    }

    fun downloadTrack(track: FfiTrack) {
        viewModelScope.launch {
            showToast("开始下载：${track.name}")
            runCatching { repo.downloadTrack(track, _ui.value.settings?.quality, null) }
                .onSuccess {
                    _ui.update { it.copy(downloads = repo.listDownloads()) }
                    showToast("已下载：${track.name}")
                }
                .onFailure { showToast("下载失败：${it.message}") }
        }
    }

    fun scanLocalAudio() {
        viewModelScope.launch {
            val tracks = repo.scanMediaStoreLocalAudio()
            _ui.update { it.copy(localTracks = tracks) }
        }
    }

    // ---- Fallback Picker ----

    fun openFallbackPicker(track: FfiTrack) {
        _ui.update { it.copy(fallbackPickerTrack = track, fallbackCandidates = emptyList(), loadingFallback = true) }
        viewModelScope.launch {
            val cands = runCatching { repo.findFallbackCandidates(track) }.getOrDefault(emptyList())
            _ui.update { it.copy(fallbackCandidates = cands, loadingFallback = false) }
        }
    }

    fun applyFallbackTrack(old: FfiTrack, replacement: FfiTrack) {
        viewModelScope.launch {
            val lib = repo.replaceTrack(old.id, old.source, replacement)
            _ui.update {
                it.copy(
                    favorites = lib.favorites,
                    favoriteKeys = lib.favorites.mapTo(HashSet(lib.favorites.size)) { t -> t.trackKey() },
                    playlists = lib.playlists,
                    fallbackPickerTrack = null
                )
            }
            playSingle(replacement)
        }
    }

    // ---- LX Sources (Primary + Priority Reorder + Multi-Source Probe) ----

    fun activeLxIdsInOrder(): List<String> {
        val s = _ui.value.settings ?: return emptyList()
        return s.activeLxSourceIds ?: s.activeLxSourceId?.let { listOf(it) } ?: emptyList()
    }

    private fun activeReadyLxIds(): List<String> =
        activeLxIdsInOrder().filter { _ui.value.lxInitResults[it]?.ok == true }

    private fun launchLxSync(settings: FfiAppSettings) {
        lxSyncJob?.cancel()
        lxSyncJob = viewModelScope.launch {
            syncActiveLxSources(settings)
        }
    }

    private suspend fun syncActiveLxSources(settings: FfiAppSettings) {
        lxEngine.awaitReady()
        lxEngine.unloadAll()
        val activeIds = settings.activeLxSourceIds ?: settings.activeLxSourceId?.let { listOf(it) } ?: emptyList()
        _ui.update { it.copy(lxInitResults = emptyMap()) }
        if (activeIds.isEmpty()) {
            return
        }
        val pairs = coroutineScope {
            activeIds.map { id ->
                async {
                    try {
                        val script = repo.getLxScript(id)
                        id to lxEngine.loadSource(id, script)
                    } catch (ce: CancellationException) {
                        throw ce
                    } catch (e: Throwable) {
                        id to LxInitResult(id, ok = false, error = e.message ?: "加载失败", platforms = emptyList(), updateAlertLog = null)
                    }
                }
            }.awaitAll()
        }
        _ui.update { it.copy(lxInitResults = pairs.toMap()) }
    }

    fun importLxUrl(url: String) {
        viewModelScope.launch {
            runCatching { repo.importLxUrl(url) }
                .onSuccess { meta -> enableImportedLx(meta) }
                .onFailure { showToast("导入失败：${it.message}") }
        }
    }

    fun importLxText(scriptText: String, originUrl: String? = null) {
        viewModelScope.launch {
            runCatching { repo.importLxText(scriptText, originUrl) }
                .onSuccess { meta -> enableImportedLx(meta) }
                .onFailure { showToast("导入失败：${it.message}") }
        }
    }

    private suspend fun enableImportedLx(meta: FfiLxSourceMeta) {
        val current = activeLxIdsInOrder().toMutableList()
        if (!current.contains(meta.id)) current.add(meta.id)
        repo.setActiveLxSources(current)
        val lib = repo.loadLibrary()
        val list = repo.listLxSources()
        _ui.update { it.copy(lxSources = list, settings = lib.settings) }
        syncActiveLxSources(lib.settings)
        showToast("已导入音源：${meta.name}")
    }

    fun toggleLxSource(id: String) {
        val currentSet = activeLxIdsInOrder().toMutableSet()
        if (!currentSet.remove(id)) currentSet.add(id)
        val aligned = _ui.value.lxSources.map { it.id }.filter { currentSet.contains(it) }
        viewModelScope.launch {
            repo.setActiveLxSources(aligned)
            val lib = repo.loadLibrary()
            val list = repo.listLxSources()
            _ui.update { it.copy(lxSources = list, settings = lib.settings) }
            launchLxSync(lib.settings)
        }
    }

    fun setPrimaryLxSource(id: String) {
        viewModelScope.launch {
            val newList = repo.setPrimaryLxSource(id)
            val lib = repo.loadLibrary()
            _ui.update { it.copy(lxSources = newList, settings = lib.settings) }
            launchLxSync(lib.settings)
            val name = newList.firstOrNull { it.id == id }?.name ?: "自定义音源"
            showToast("已设为主音源：$name")
        }
    }

    fun moveLxSource(id: String, delta: Int) {
        val list = _ui.value.lxSources.toMutableList()
        val idx = list.indexOfFirst { it.id == id }
        if (idx < 0) return
        val target = idx + delta
        if (target !in list.indices) return
        val item = list.removeAt(idx)
        list.add(target, item)
        val orderedIds = list.map { it.id }
        viewModelScope.launch {
            val newList = repo.reorderLxSources(orderedIds)
            val lib = repo.loadLibrary()
            _ui.update { it.copy(lxSources = newList, settings = lib.settings) }
        }
    }

    fun deactivateAllLxSources() {
        viewModelScope.launch {
            repo.setActiveLxSources(emptyList())
            val lib = repo.loadLibrary()
            val list = repo.listLxSources()
            _ui.update { it.copy(lxSources = list, settings = lib.settings, lxInitResults = emptyMap()) }
            lxEngine.unloadAll()
            showToast("已停用全部自定义音源")
        }
    }

    fun removeLxSource(id: String) {
        viewModelScope.launch {
            repo.removeLxSource(id)
            lxEngine.unloadSource(id)
            val lib = repo.loadLibrary()
            val list = repo.listLxSources()
            _ui.update { it.copy(lxSources = list, settings = lib.settings) }
        }
    }

    fun testLxSource(id: String) {
        val initRes = _ui.value.lxInitResults[id]
        if (initRes == null || !initRes.ok) {
            showToast("该音源尚未就绪，请先启用并等待初始化完成")
            return
        }
        val supported = initRes.platforms
        val targets = listOf("wy", "tx", "kw", "kg").filter { supported.contains(it) }
            .ifEmpty { listOf(supported.firstOrNull() ?: "wy") }

        _ui.update { it.copy(testingLxSourceId = id) }
        viewModelScope.launch {
            var okCount = 0
            val parts = mutableListOf<String>()
            for (src in targets) {
                val probe = buildProbeTrack(src)
                val label = sourceLabel(src)
                val lxRes = lxEngine.requestMusicUrl(src, probe, "320k", id)
                if (lxRes == null) {
                    parts.add("$label: 解析失败")
                    continue
                }
                val probeRes = runCatching { repo.audioProbeUrl(lxRes.url) }.getOrNull()
                if (probeRes?.ok == true) {
                    okCount += 1
                    parts.add("$label: 可用(${lxRes.quality})")
                } else {
                    parts.add("$label: 不可播(${probeRes?.error ?: "HTTP ${probeRes?.statusCode ?: 0}"})")
                }
            }
            val summary = parts.joinToString(" · ")
            _ui.update {
                it.copy(
                    testingLxSourceId = null,
                    lxTestResults = it.lxTestResults + (id to ((okCount > 0) to summary))
                )
            }
            showToast("探测完成：$okCount/${targets.size} 个平台可用")
        }
    }

    private fun buildProbeTrack(src: String): FfiTrack = when (src) {
        "tx" -> FfiTrack(
            id = "0039MnYb0qxYhV", source = "tx", name = "晴天", artist = "周杰伦", album = "叶惠美",
            durationMs = 269_000UL, coverUrl = null, qualities = listOf("128k", "320k", "flac"),
            extraJson = JSONObject().put("songId", "97773").put("songmid", "0039MnYb0qxYhV")
                .put("mediaMid", "003Qui1q2u1Zho").put("strMediaMid", "003Qui1q2u1Zho").toString()
        )
        "kg" -> FfiTrack(
            id = "b3a52a7a958bf0aed0ebfba2e9a818b7", source = "kg", name = "晴天", artist = "周杰伦", album = "叶惠美",
            durationMs = 269_000UL, coverUrl = null, qualities = listOf("128k", "320k", "flac"),
            extraJson = JSONObject().put("hash", "b3a52a7a958bf0aed0ebfba2e9a818b7")
                .put("320hash", "1b56126a8a03924f1dd066259c095cbc")
                .put("sqhash", "0a69169202de95aaf24a9944ccf0730d").toString()
        )
        "kw" -> FfiTrack(
            id = "228908", source = "kw", name = "晴天", artist = "周杰伦", album = "叶惠美",
            durationMs = 269_000UL, coverUrl = null, qualities = listOf("128k", "320k", "flac"),
            extraJson = JSONObject().put("songId", "228908").put("songmid", "228908").toString()
        )
        else -> FfiTrack(
            id = "108914", source = src, name = "江南", artist = "林俊杰", album = "第二天堂",
            durationMs = 267_946UL, coverUrl = null, qualities = listOf("128k", "320k", "flac"),
            extraJson = JSONObject().put("songId", "108914").put("songmid", "108914").toString()
        )
    }

    // ---- Settings, EQ, Cache, Backup & WebDAV ----

    fun saveSettings(updated: FfiAppSettings) {
        _ui.update { it.copy(settings = updated) }
        viewModelScope.launch {
            val saved = repo.saveSettings(updated)
            _ui.update { it.copy(settings = saved) }
        }
    }

    fun previewSettings(transform: (FfiAppSettings) -> FfiAppSettings) {
        val cur = _ui.value.settings ?: return
        _ui.update { it.copy(settings = transform(cur)) }
    }

    fun persistCurrentSettings() {
        val cur = _ui.value.settings ?: return
        saveSettings(cur)
    }

    fun resetLyricStyle() {
        val cur = _ui.value.settings ?: return
        saveSettings(
            cur.copy(
                lyricFontSize = 24.0,
                lyricLineGap = 20.0,
                lyricAlign = "center",
                lyricAnchorOffset = 0.0,
                lyricActiveScale = 1.08,
                lyricDimStrength = 0.65,
                lyricBlurStrength = 0.0
            )
        )
    }

    fun previewEqBands(bands: List<Double>) {
        applyEqualizerBands(bands)
    }

    fun setEqPreset(preset: String, bands: List<Double>) {
        applyEqualizerBands(bands)
        _ui.value.settings?.let { cur ->
            saveSettings(cur.copy(eqPreset = preset, eqBands = bands))
        }
    }

    private fun applyEqualizerBands(bands: List<Double>) {
        val mc = mediaController ?: return
        val args = Bundle().apply {
            putDoubleArray(AriaPlaybackService.EXTRA_EQ_BANDS, bands.toDoubleArray())
        }
        mc.sendCustomCommand(SessionCommand(AriaPlaybackService.CMD_SET_EQ, Bundle.EMPTY), args)
    }

    fun refreshCacheStats() {
        viewModelScope.launch {
            _ui.update { it.copy(cacheStats = repo.getCacheStats()) }
        }
    }

    fun clearCache(scope: String) {
        viewModelScope.launch {
            val stats = repo.clearCache(scope)
            _ui.update { it.copy(cacheStats = stats) }
            showToast("缓存已清理")
        }
    }

    fun exportBackupJson(onReady: (String) -> Unit) {
        viewModelScope.launch {
            runCatching { repo.exportBackupJson(false) }
                .onSuccess(onReady)
                .onFailure { showToast("导出失败：${it.message}") }
        }
    }

    fun importBackupJson(json: String, merge: Boolean = true) {
        viewModelScope.launch {
            runCatching { repo.importBackupJson(json, merge) }
                .onSuccess { summary ->
                    applyRestoredSummary(summary)
                    showToast("恢复成功：当前收藏 ${summary.totalFavorites} 首，歌单 ${summary.totalPlaylists} 个")
                }
                .onFailure { showToast("恢复失败：${it.message}") }
        }
    }

    fun testWebDav(config: FfiWebDavConfig, onResult: (String) -> Unit) {
        viewModelScope.launch {
            runCatching { repo.webdavTest(config) }
                .onSuccess { onResult(it.message) }
                .onFailure { onResult("测试失败：${it.message}") }
        }
    }

    fun uploadWebDav(config: FfiWebDavConfig, onResult: (String) -> Unit) {
        viewModelScope.launch {
            runCatching { repo.webdavUpload(config) }
                .onSuccess { res ->
                    _ui.update { it.copy(settings = res.settings) }
                    onResult("上传成功 (${res.bytesUploaded} bytes)")
                }
                .onFailure { onResult("上传失败：${it.message}") }
        }
    }

    fun downloadWebDav(config: FfiWebDavConfig, merge: Boolean = true, onResult: (String) -> Unit) {
        viewModelScope.launch {
            runCatching { repo.webdavDownload(config, merge) }
                .onSuccess { res ->
                    applyRestoredSummary(res.summary)
                    onResult("云端恢复完成：收藏 ${res.summary.totalFavorites} 首，歌单 ${res.summary.totalPlaylists} 个，音源 ${res.summary.totalSources} 个")
                }
                .onFailure { onResult("拉取失败：${it.message}") }
        }
    }

    private fun applyRestoredSummary(summary: uniffi.aria_uniffi.FfiBackupApplySummary) {
        val lib = summary.library
        val favKeys = lib.favorites.mapTo(HashSet(lib.favorites.size)) { it.trackKey() }
        val mode = PlayMode.fromId(lib.settings.playMode)
        _ui.update {
            it.copy(
                favorites = lib.favorites,
                favoriteKeys = favKeys,
                playlists = lib.playlists,
                history = lib.history,
                settings = lib.settings,
                playMode = mode,
                lxSources = summary.lxSources,
                lxTestResults = emptyMap()
            )
        }
        applyEqualizerBands(lib.settings.eqBands)
        launchLxSync(lib.settings)
        refreshCacheStats()
    }

    // ---- App Update ----

    fun checkForUpdates(silent: Boolean = false) {
        if (_ui.value.isCheckingUpdate) return
        _ui.update { it.copy(isCheckingUpdate = true) }
        viewModelScope.launch {
            runCatching { AppUpdater.checkForUpdates(app, repo) }
                .onSuccess { info ->
                    _ui.update {
                        it.copy(
                            appVersion = info.currentVersion,
                            updateInfo = info,
                            isCheckingUpdate = false
                        )
                    }
                    if (info.hasUpdate) {
                        showToast("发现新版本 v${info.latestVersion}，可在「设置」中下载更新")
                    } else if (!silent) {
                        showToast("当前已是最新版本 (v${info.currentVersion})")
                    }
                }
                .onFailure { err ->
                    _ui.update { it.copy(isCheckingUpdate = false) }
                    if (!silent) {
                        showToast("检查更新失败：${err.message}")
                    }
                }
        }
    }

    fun downloadAndInstallUpdate() {
        val state = _ui.value
        if (state.isDownloadingUpdate) return
        val existingPath = state.downloadedApkPath
        if (!existingPath.isNullOrBlank()) {
            val file = java.io.File(existingPath)
            if (file.exists()) {
                runCatching { AppUpdater.launchApkInstaller(app, file) }
                    .onSuccess { launched ->
                        if (!launched) {
                            showToast("请先开启「允许安装未知应用」，返回后再点安装")
                        }
                    }
                    .onFailure { showToast("启动安装失败：${it.message}") }
                return
            }
        }

        val info = state.updateInfo ?: return
        val dlUrl = info.downloadUrl?.takeIf { it.isNotBlank() }
        if (dlUrl == null) {
            openReleasePage(info.htmlUrl)
            return
        }

        _ui.update { it.copy(isDownloadingUpdate = true, updateDownloadProgress = 0f) }
        viewModelScope.launch {
            runCatching {
                AppUpdater.downloadApk(app, dlUrl, info.assetName) { prog ->
                    _ui.update { it.copy(updateDownloadProgress = prog) }
                }
            }.onSuccess { apkFile ->
                _ui.update {
                    it.copy(
                        isDownloadingUpdate = false,
                        updateDownloadProgress = 1f,
                        downloadedApkPath = apkFile.absolutePath
                    )
                }
                runCatching { AppUpdater.launchApkInstaller(app, apkFile) }
                    .onSuccess { launched ->
                        if (!launched) {
                            showToast("安装包已下载，请先允许安装未知应用后再点击安装")
                        }
                    }
                    .onFailure { showToast("启动安装失败：${it.message}") }
            }.onFailure { err ->
                _ui.update { it.copy(isDownloadingUpdate = false, updateDownloadProgress = null) }
                showToast("下载更新失败：${err.message}")
            }
        }
    }

    fun openReleasePage(url: String? = null) {
        val target = url?.takeIf { it.isNotBlank() }
            ?: _ui.value.updateInfo?.htmlUrl
            ?: "https://github.com/Genlue/Aria/releases"
        runCatching { AppUpdater.openExternalUrl(app, target) }
            .onFailure { showToast("无法打开链接：${it.message}") }
    }

    // ---- Sheet Toggles ----

    fun setNowPlayingExpanded(open: Boolean) { _ui.update { it.copy(nowPlayingExpanded = open) } }
    fun setShowQueueSheet(open: Boolean) { _ui.update { it.copy(showQueueSheet = open) } }
    fun setShowEqSheet(open: Boolean) { _ui.update { it.copy(showEqSheet = open) } }
    fun openPlaylistPicker(track: FfiTrack?) { _ui.update { it.copy(playlistPickerTrack = track) } }
    fun closeFallbackPicker() { _ui.update { it.copy(fallbackPickerTrack = null) } }

    override fun onCleared() {
        mediaController?.release()
        mediaController = null
        super.onCleared()
    }
}
