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
import com.aria.music.data.DownloadAudioOutcome
import com.aria.music.data.FavoriteCacheManager
import com.aria.music.data.FavoriteCacheSnapshot
import com.aria.music.data.LrcParser
import com.aria.music.data.LyricLine
import com.aria.music.data.MIN_VALID_AUDIO_DURATION_MS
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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicInteger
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
    SETTINGS("设置")
}

data class AriaNavSnapshot(
    val tab: MainTab,
    val librarySubTab: Int = 0,
    val openedDiscoverPlaylist: FfiPlaylistDetail? = null,
    val openedUserPlaylistId: String? = null,
    val showSourcesScreen: Boolean = false,
) {
    fun sameLocation(other: AriaNavSnapshot): Boolean =
        tab == other.tab &&
            librarySubTab == other.librarySubTab &&
            openedDiscoverPlaylist?.summary?.id == other.openedDiscoverPlaylist?.summary?.id &&
            openedDiscoverPlaylist?.summary?.source == other.openedDiscoverPlaylist?.summary?.source &&
            openedUserPlaylistId == other.openedUserPlaylistId &&
            showSourcesScreen == other.showSourcesScreen
}

data class PlaybackProgress(
    val currentMs: Long = 0L,
    val durationMs: Long = 0L
)

data class SourceCandidateInfo(
    val track: FfiTrack,
    val hasCover: Boolean,
    val hasLyrics: Boolean,
    val isUnrecognized: Boolean
)

private data class ResolvedStreamCandidate(
    val resolvedTrack: FfiTrack,
    val playUri: String,
    val rawUrl: String,
    val headers: Map<String, String>,
    val quality: String,
    val actualSource: String,
    val lxSourceId: String?,
    val probedDurationMs: Long
)

data class AriaUiState(
    val activeTab: MainTab = MainTab.DISCOVER,
    val showSourcesScreen: Boolean = false,
    val navHistory: List<AriaNavSnapshot> = listOf(AriaNavSnapshot(MainTab.DISCOVER)),
    val navHistoryIndex: Int = 0,
    val discoverSource: String = "wy",
    val hotPlaylists: List<FfiPlaylistSummary> = emptyList(),
    val charts: List<FfiChartInfo> = emptyList(),
    val selectedChartId: String = "",
    val chartTracks: List<FfiTrack> = emptyList(),
    val openedPlaylist: FfiPlaylistDetail? = null,
    val isLoadingDiscover: Boolean = false,
    val discoverError: String? = null,

    val searchQuery: String = "",
    val searchSource: String = "all",
    val searchResults: List<FfiTrack> = emptyList(),
    val isSearching: Boolean = false,

    val favorites: List<FfiTrack> = emptyList(),
    val favoriteKeys: Set<String> = emptySet(),
    val playlists: List<FfiUserPlaylist> = emptyList(),
    val librarySubTab: Int = 0,
    val openedUserPlaylistId: String? = null,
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
    val activeLxSourceId: String? = null,
    val activeLxSourceName: String? = null,
    val currentPlayFromFavoriteCache: Boolean = false,
    val lyrics: List<LyricLine> = emptyList(),
    val activeLyricIndex: Int? = null,

    val favoriteCache: FavoriteCacheSnapshot = FavoriteCacheSnapshot(),

    val nowPlayingExpanded: Boolean = false,
    val showQueueSheet: Boolean = false,
    val showEqSheet: Boolean = false,
    val showTrackSourceSheet: Boolean = false,
    val sourceSheetCandidates: List<SourceCandidateInfo> = emptyList(),
    val loadingSourceCandidates: Boolean = false,
    val sourceSheetSearchQuery: String = "",
    val filteredUnrecognizedCandidatesCount: Int = 0,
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
) {
    val canGoBack: Boolean get() = navHistoryIndex > 0
    val canGoForward: Boolean get() = navHistoryIndex < navHistory.lastIndex
}

class AriaViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as AriaApplication
    private val repo = app.repository
    private val favCache = app.favoriteCache
    private val lxEngine = app.lxEngine

    private val _ui = MutableStateFlow(AriaUiState())
    val ui: StateFlow<AriaUiState> = _ui.asStateFlow()

    private val _progress = MutableStateFlow(PlaybackProgress())
    val progress: StateFlow<PlaybackProgress> = _progress.asStateFlow()

    private var mediaController: MediaController? = null
    private var playGeneration: Long = 0L
    private var discoverGeneration: Long = 0L
    private var discoverJob: Job? = null
    private var chartTracksJob: Job? = null
    private var lxSyncJob: Job? = null
    private var playStreamJob: Job? = null
    private var playLyricJob: Job? = null
    private var favCacheSyncJob: Job? = null
    private var sourceSheetJob: Job? = null
    private var activePlayFromFavCache: Boolean = false
    private var activePlayLxSourceId: String? = null
    private var activePlayAutoFallbackTried: Boolean = false
    private val shuffleHistory = mutableListOf<String>()
    private var listenAccumMs: Long = 0L
    private var lastTickMs: Long = 0L
    private var listenCounted: Boolean = false

    init {
        refreshFavoriteCacheSnapshot()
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
                        if (playbackState == Player.STATE_READY) {
                            val dur = controller.duration
                            val curTrack = _ui.value.currentTrack
                            if (curTrack != null && curTrack.source != "local" && dur in 1L until MIN_VALID_AUDIO_DURATION_MS) {
                                handleDetectedShortPlayback(curTrack, dur)
                            }
                        } else if (playbackState == Player.STATE_ENDED) {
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
                    searchSource = lib.settings.defaultSource,
                    playMode = mode,
                    playStats = stats,
                    downloads = downloads,
                    lxSources = sources,
                    cacheStats = cache,
                    appVersion = ver
                )
            }
            if (lib.favorites.isNotEmpty()) {
                favCache.adoptExistingFiles(lib.favorites, syncManifestAfter = false)
                refreshFavoriteCacheSnapshot()
            }
            launchLxSync(lib.settings, triggerFavCache = true)
            loadDiscoverData(_ui.value.discoverSource)
            scanLocalAudio()
            checkForUpdates(silent = true)
        }
    }

    private fun currentSnapshot(state: AriaUiState): AriaNavSnapshot = AriaNavSnapshot(
        tab = state.activeTab,
        librarySubTab = state.librarySubTab,
        openedDiscoverPlaylist = state.openedPlaylist,
        openedUserPlaylistId = state.openedUserPlaylistId,
        showSourcesScreen = state.showSourcesScreen,
    )

    private fun pushNavSnapshot(state: AriaUiState, next: AriaNavSnapshot): AriaUiState {
        val current = currentSnapshot(state)
        if (current.sameLocation(next)) {
            return state.copy(
                activeTab = next.tab,
                librarySubTab = next.librarySubTab,
                openedPlaylist = next.openedDiscoverPlaylist,
                openedUserPlaylistId = next.openedUserPlaylistId,
                showSourcesScreen = next.showSourcesScreen,
            )
        }
        val baseHistory = state.navHistory.take((state.navHistoryIndex + 1).coerceIn(1, state.navHistory.size))
        val appended = (baseHistory + next).takeLast(50)
        return state.copy(
            activeTab = next.tab,
            librarySubTab = next.librarySubTab,
            openedPlaylist = next.openedDiscoverPlaylist,
            openedUserPlaylistId = next.openedUserPlaylistId,
            showSourcesScreen = next.showSourcesScreen,
            navHistory = appended,
            navHistoryIndex = appended.lastIndex,
        )
    }

    fun goBack() {
        val cur = _ui.value
        if (cur.navHistoryIndex <= 0) return
        val nextIndex = cur.navHistoryIndex - 1
        val target = cur.navHistory[nextIndex]
        _ui.update {
            it.copy(
                activeTab = target.tab,
                librarySubTab = target.librarySubTab,
                openedPlaylist = target.openedDiscoverPlaylist,
                openedUserPlaylistId = target.openedUserPlaylistId,
                showSourcesScreen = target.showSourcesScreen,
                navHistoryIndex = nextIndex,
            )
        }
    }

    fun goForward() {
        val cur = _ui.value
        if (cur.navHistoryIndex >= cur.navHistory.lastIndex) return
        val nextIndex = cur.navHistoryIndex + 1
        val target = cur.navHistory[nextIndex]
        _ui.update {
            it.copy(
                activeTab = target.tab,
                librarySubTab = target.librarySubTab,
                openedPlaylist = target.openedDiscoverPlaylist,
                openedUserPlaylistId = target.openedUserPlaylistId,
                showSourcesScreen = target.showSourcesScreen,
                navHistoryIndex = nextIndex,
            )
        }
    }

    fun setShowSourcesScreen(show: Boolean) {
        _ui.update { state ->
            pushNavSnapshot(
                state,
                AriaNavSnapshot(
                    tab = MainTab.SETTINGS,
                    librarySubTab = state.librarySubTab,
                    openedDiscoverPlaylist = state.openedPlaylist,
                    openedUserPlaylistId = state.openedUserPlaylistId,
                    showSourcesScreen = show,
                )
            )
        }
    }

    fun selectTab(tab: MainTab) {
        _ui.update { state ->
            val target = AriaNavSnapshot(
                tab = tab,
                librarySubTab = state.librarySubTab,
                openedDiscoverPlaylist = if (tab == MainTab.DISCOVER) state.openedPlaylist else null,
                openedUserPlaylistId = if (tab == MainTab.LIBRARY) null else state.openedUserPlaylistId,
                showSourcesScreen = if (tab == MainTab.SETTINGS) state.showSourcesScreen else false,
            )
            pushNavSnapshot(state, target)
        }
        if (tab == MainTab.DISCOVER) {
            val cur = _ui.value
            if (!cur.isLoadingDiscover && cur.hotPlaylists.isEmpty() && cur.charts.isEmpty()) {
                loadDiscoverData(cur.discoverSource)
            }
        }
    }

    fun showToast(msg: String) {
        _ui.update { it.copy(toastMessage = msg) }
    }

    fun clearToast() {
        _ui.update { it.copy(toastMessage = null) }
    }

    // ---- Discover ----

    fun loadDiscoverData(source: String) {
        discoverJob?.cancel()
        chartTracksJob?.cancel()
        val gen = ++discoverGeneration
        val switchingSource = _ui.value.discoverSource != source
        _ui.update {
            it.copy(
                discoverSource = source,
                openedPlaylist = null,
                isLoadingDiscover = true,
                discoverError = null,
                hotPlaylists = if (switchingSource) emptyList() else it.hotPlaylists,
                charts = if (switchingSource) emptyList() else it.charts,
                selectedChartId = if (switchingSource) "" else it.selectedChartId,
                chartTracks = if (switchingSource) emptyList() else it.chartTracks
            )
        }
        discoverJob = viewModelScope.launch {
            suspend fun fetchPlaylistsOnce(): Result<List<FfiPlaylistSummary>> =
                runCatching { repo.getHotPlaylists(source, 1, 12) }

            suspend fun fetchChartsOnce(): Result<List<FfiChartInfo>> =
                runCatching { repo.getCharts(source) }

            val playlistsDeferred = async {
                var res = fetchPlaylistsOnce()
                if (res.isFailure || res.getOrNull().isNullOrEmpty()) {
                    delay(500)
                    val retry = fetchPlaylistsOnce()
                    if (retry.isSuccess && !retry.getOrNull().isNullOrEmpty()) {
                        res = retry
                    }
                }
                res
            }
            val chartsDeferred = async {
                var res = fetchChartsOnce()
                if (res.isFailure || res.getOrNull().isNullOrEmpty()) {
                    delay(500)
                    val retry = fetchChartsOnce()
                    if (retry.isSuccess && !retry.getOrNull().isNullOrEmpty()) {
                        res = retry
                    }
                }
                res
            }

            val playlistsRes = playlistsDeferred.await()
            if (gen != discoverGeneration) return@launch
            val playlists = playlistsRes.getOrNull().orEmpty()
            if (playlists.isNotEmpty()) {
                _ui.update { it.copy(hotPlaylists = playlists) }
            }

            val chartsRes = chartsDeferred.await()
            if (gen != discoverGeneration) return@launch
            val charts = chartsRes.getOrNull().orEmpty()
            val firstId = charts.firstOrNull()?.id.orEmpty()
            _ui.update {
                it.copy(
                    hotPlaylists = playlists,
                    charts = charts,
                    selectedChartId = firstId
                )
            }

            val tracksRes = if (firstId.isNotEmpty()) {
                runCatching { repo.getChartTracks(source, firstId, 1, 50).tracks }
            } else {
                Result.success(emptyList())
            }
            if (gen != discoverGeneration) return@launch
            val tracks = tracksRes.getOrNull().orEmpty()
            val errMsg = when {
                playlists.isEmpty() && charts.isEmpty() ->
                    playlistsRes.exceptionOrNull()?.message
                        ?: chartsRes.exceptionOrNull()?.message
                        ?: "未获取到平台推荐内容，请检查网络后重试"
                tracksRes.isFailure && tracks.isEmpty() ->
                    tracksRes.exceptionOrNull()?.message
                else -> null
            }
            _ui.update {
                it.copy(
                    hotPlaylists = playlists,
                    charts = charts,
                    selectedChartId = firstId,
                    chartTracks = tracks,
                    isLoadingDiscover = false,
                    discoverError = errMsg
                )
            }
        }
    }

    fun selectChart(chartId: String) {
        val src = _ui.value.discoverSource
        val gen = discoverGeneration
        chartTracksJob?.cancel()
        _ui.update { it.copy(selectedChartId = chartId, isLoadingDiscover = true, discoverError = null) }
        chartTracksJob = viewModelScope.launch {
            val tracksRes = runCatching { repo.getChartTracks(src, chartId, 1, 50).tracks }
            if (gen != discoverGeneration) return@launch
            _ui.update {
                it.copy(
                    chartTracks = tracksRes.getOrNull().orEmpty(),
                    isLoadingDiscover = false,
                    discoverError = tracksRes.exceptionOrNull()?.message
                )
            }
        }
    }

    fun openDiscoverPlaylist(summary: FfiPlaylistSummary) {
        _ui.update { it.copy(isLoadingDiscover = true) }
        viewModelScope.launch {
            val detail = runCatching { repo.getPlaylistTracks(summary.source, summary.id) }.getOrNull()
            _ui.update { state ->
                if (detail != null) {
                    pushNavSnapshot(
                        state.copy(isLoadingDiscover = false),
                        currentSnapshot(state).copy(tab = MainTab.DISCOVER, openedDiscoverPlaylist = detail),
                    )
                } else {
                    state.copy(isLoadingDiscover = false)
                }
            }
        }
    }

    fun closeDiscoverPlaylist() {
        _ui.update { state ->
            pushNavSnapshot(
                state,
                currentSnapshot(state).copy(tab = MainTab.DISCOVER, openedDiscoverPlaylist = null),
            )
        }
    }

    // ---- Search ----

    fun updateSearchQuery(q: String) {
        _ui.update { it.copy(searchQuery = q) }
    }

    fun updateSearchSource(source: String) {
        _ui.update { it.copy(searchSource = source) }
        _ui.value.settings?.let { settings ->
            if (settings.defaultSource != source) saveSettings(settings.copy(defaultSource = source))
        }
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

    private suspend fun hasLyricsQuick(track: FfiTrack): Boolean {
        if (track.source == "local") return false
        val cached = runCatching { repo.cacheLookupLyric(track) }.getOrNull()
        if (cached != null && cached.lyric.isNotBlank()) return true
        return withTimeoutOrNull(2_200L) {
            val activeLx = activeReadyLxIds()
            for (sid in activeLx) {
                val res = try {
                    lxEngine.requestLyric(track.source, track, sid)
                } catch (ce: CancellationException) {
                    throw ce
                } catch (_: Throwable) {
                    null
                }
                if (res != null && res.lyric.isNotBlank()) {
                    runCatching { repo.cacheSaveLyric(track, res) }
                    return@withTimeoutOrNull true
                }
            }
            val builtIn = runCatching { repo.getLyric(track) }.getOrNull()
            builtIn != null && builtIn.lyric.isNotBlank()
        } ?: false
    }

    private suspend fun buildPrioritizedCandidateInfos(
        rawCandidates: List<FfiTrack>,
        ignoreUnrecognizedFilter: Boolean = false
    ): Pair<List<SourceCandidateInfo>, Int> {
        var filteredCount = 0
        val valid = mutableListOf<FfiTrack>()
        for (cand in rawCandidates) {
            if (cand.source == "local") continue
            val shortMeta = cand.durationMs in 1UL until MIN_VALID_AUDIO_DURATION_MS.toULong()
            if (shortMeta) {
                favCache.markTrackUnrecognized(cand.trackKey(), cand.durationMs.toLong(), "曲目时长不足45秒")
            }
            val unrec = shortMeta || favCache.isTrackUnrecognized(cand.trackKey())
            if (unrec && !ignoreUnrecognizedFilter) {
                filteredCount++
            } else {
                valid.add(cand)
            }
        }
        val toProbeLyrics = valid.take(6)
        val lyricMap = coroutineScope {
            toProbeLyrics.map { cand ->
                async { cand.trackKey() to hasLyricsQuick(cand) }
            }.awaitAll().toMap()
        }
        val indexed = valid.mapIndexed { idx, cand ->
            val info = SourceCandidateInfo(
                track = cand,
                hasCover = !cand.coverUrl.isNullOrBlank(),
                hasLyrics = lyricMap[cand.trackKey()] == true,
                isUnrecognized = (cand.durationMs in 1UL until MIN_VALID_AUDIO_DURATION_MS.toULong()) ||
                    favCache.isTrackUnrecognized(cand.trackKey())
            )
            idx to info
        }
        val sorted = indexed.sortedWith(
            compareByDescending<Pair<Int, SourceCandidateInfo>> { (_, info) ->
                when {
                    info.isUnrecognized -> -1
                    info.hasCover && info.hasLyrics -> 3
                    info.hasLyrics -> 2
                    info.hasCover -> 1
                    else -> 0
                }
            }.thenBy { it.first }
        ).map { it.second }
        return sorted to filteredCount
    }

    private suspend fun tryResolveLxForTrack(
        orderedIds: List<String>,
        platform: String,
        track: FfiTrack,
        quality: String,
        allowUnrecognizedLx: Boolean = false
    ): ResolvedStreamCandidate? {
        val tKey = track.trackKey()
        for (sid in orderedIds) {
            currentCoroutineContext().ensureActive()
            if (!allowUnrecognizedLx && favCache.isLxSourceUnrecognized(tKey, sid)) continue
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
            if (!probeOk) continue
            val proxyUrl = repo.audioProxyRegister(lxRes.url, null, null, lxRes.quality, platform)
            val probedDur = FavoriteCacheManager.probeRemoteAudioDurationMs(proxyUrl)
            if (probedDur in 1L until MIN_VALID_AUDIO_DURATION_MS) {
                favCache.markLxSourceUnrecognized(tKey, sid, probedDur)
                refreshFavoriteCacheSnapshot()
                continue
            }
            return ResolvedStreamCandidate(
                resolvedTrack = track,
                playUri = proxyUrl,
                rawUrl = lxRes.url,
                headers = emptyMap(),
                quality = lxRes.quality,
                actualSource = platform,
                lxSourceId = sid,
                probedDurationMs = probedDur
            )
        }
        return null
    }

    private suspend fun tryResolveBuiltInForTrack(
        track: FfiTrack,
        quality: String
    ): ResolvedStreamCandidate? {
        val info = runCatching { repo.getUrl(track, quality, true) }.getOrNull() ?: return null
        val playUri = if (track.source == "local") info.url else info.proxyUrl.ifBlank { info.url }
        if (playUri.isBlank()) return null
        if (track.source != "local") {
            val probedDur = FavoriteCacheManager.probeRemoteAudioDurationMs(playUri, info.headers)
            if (probedDur in 1L until MIN_VALID_AUDIO_DURATION_MS) {
                repo.cacheInvalidateTrack(track)
                favCache.markTrackUnrecognized(track.trackKey(), probedDur)
                refreshFavoriteCacheSnapshot()
                return null
            }
            return ResolvedStreamCandidate(
                resolvedTrack = track,
                playUri = playUri,
                rawUrl = info.url,
                headers = info.headers,
                quality = info.quality,
                actualSource = info.source,
                lxSourceId = null,
                probedDurationMs = probedDur
            )
        }
        return ResolvedStreamCandidate(
            resolvedTrack = track,
            playUri = playUri,
            rawUrl = info.url,
            headers = info.headers,
            quality = info.quality,
            actualSource = info.source,
            lxSourceId = null,
            probedDurationMs = track.durationMs.toLong()
        )
    }

    private suspend fun resolveBestOnlineStream(
        track: FfiTrack,
        quality: String,
        preferredLxSourceId: String? = null
    ): ResolvedStreamCandidate? {
        val tKey = track.trackKey()
        val activeLx = activeReadyLxIds()
        val orderedLx = if (preferredLxSourceId != null) {
            listOf(preferredLxSourceId) + activeLx.filterNot { it == preferredLxSourceId }
        } else {
            activeLx
        }

        val nativeShortMeta = track.durationMs in 1UL until MIN_VALID_AUDIO_DURATION_MS.toULong()
        if (nativeShortMeta) {
            favCache.markTrackUnrecognized(tKey, track.durationMs.toLong(), "曲目时长不足45秒")
            refreshFavoriteCacheSnapshot()
        }
        val nativeBlocked = nativeShortMeta ||
            (preferredLxSourceId == null && favCache.isTrackUnrecognized(tKey))

        if (!nativeBlocked) {
            val directHit = tryResolveLxForTrack(
                orderedIds = orderedLx,
                platform = track.source,
                track = track,
                quality = quality,
                allowUnrecognizedLx = preferredLxSourceId != null
            )
            if (directHit != null) return directHit

            if (preferredLxSourceId == null) {
                val builtInHit = tryResolveBuiltInForTrack(track, quality)
                if (builtInHit != null) return builtInHit
            }
            // Native sources failed or all returned < 45s -> mark track unrecognized before trying fallback
            if (!favCache.isTrackUnrecognized(tKey) && activeLx.any { favCache.isLxSourceUnrecognized(tKey, it) }) {
                favCache.markTrackUnrecognized(tKey, 0L)
                refreshFavoriteCacheSnapshot()
            }
        }

        // Auto-try other sources, prioritizing candidates with cover and lyrics
        val rawCands = runCatching { repo.findFallbackCandidates(track) }.getOrDefault(emptyList())
        val (prioritized, _) = buildPrioritizedCandidateInfos(rawCands)
        for (item in prioritized) {
            currentCoroutineContext().ensureActive()
            val cand = item.track
            val lxHit = tryResolveLxForTrack(orderedLx, cand.source, cand, quality)
            if (lxHit != null) return lxHit

            val builtInCand = tryResolveBuiltInForTrack(cand, quality)
            if (builtInCand != null) return builtInCand
        }
        return null
    }

    private fun handleDetectedShortPlayback(track: FfiTrack, detectedDurationMs: Long) {
        mediaController?.let { mc ->
            mc.stop()
            mc.clearMediaItems()
        }
        val key = track.trackKey()
        val lxId = activePlayLxSourceId
        viewModelScope.launch {
            favCache.removeEntry(key)
            repo.cacheInvalidateTrack(track)
            if (lxId != null) {
                favCache.markLxSourceUnrecognized(key, lxId, detectedDurationMs)
            } else {
                favCache.markTrackUnrecognized(key, detectedDurationMs)
            }
            refreshFavoriteCacheSnapshot()

            if (!activePlayAutoFallbackTried) {
                showToast("检测到音频不足45秒（${detectedDurationMs / 1000}s），已标记无法识别，正在自动尝试其他音源…")
                playTrackInternal(track, skipCaches = true, autoFallbackRetry = true)
            } else {
                _ui.update { it.copy(isLoadingStream = false) }
                showToast("该曲目当前可用音源均不足45秒，无法识别")
            }
        }
    }

    private fun playTrackInternal(
        track: FfiTrack,
        preferredLxSourceId: String? = null,
        qualityOverride: String? = null,
        skipCaches: Boolean = false,
        autoFallbackRetry: Boolean = false
    ) {
        val gen = ++playGeneration
        playStreamJob?.cancel()
        playLyricJob?.cancel()
        listenAccumMs = 0L
        lastTickMs = 0L
        listenCounted = false
        activePlayFromFavCache = false
        activePlayLxSourceId = null
        activePlayAutoFallbackTried = autoFallbackRetry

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
                activeLxSourceId = null,
                activeLxSourceName = null,
                currentPlayFromFavoriteCache = false,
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
            fetchAndSetLyricsForTrack(track, gen)
        }

        // Resolve stream URL (favorite cache -> regular cache -> LX + 45s probe -> prioritized cover/lyrics fallback)
        playStreamJob = viewModelScope.launch {
            try {
                lxSyncJob?.join()
                if (playGeneration != gen) return@launch
                val settings = _ui.value.settings
                val quality = qualityOverride ?: settings?.quality ?: "320k"
                var playUri: String? = null
                var actualQuality = quality
                var actualSource = track.source
                var actualLxId: String? = null
                var fromFavCache = false
                var effectiveTrack = track
                var resolvedForFavCache: ResolvedStreamCandidate? = null

                if (track.source == "local") {
                    val info = repo.getUrl(track, quality, false)
                    playUri = info.url
                    actualQuality = info.quality
                    actualSource = "local"
                } else {
                    if (!skipCaches && preferredLxSourceId == null && qualityOverride == null) {
                        favCache.lookupPlayableEntry(track.trackKey())?.let { favEntry ->
                            playUri = favEntry.fileUri
                            actualQuality = favEntry.quality
                            actualSource = favEntry.actualSource.ifBlank { track.source }
                            actualLxId = favEntry.lxSourceId
                            fromFavCache = true
                        }
                    }

                    if (playUri == null && !skipCaches && preferredLxSourceId == null && qualityOverride == null &&
                        !favCache.isTrackUnrecognized(track.trackKey())
                    ) {
                        repo.cacheLookupAudio(track, quality)?.let { cached ->
                            val localPath = cached.url
                            val localDur = if (localPath.isNotBlank() && !localPath.startsWith("http")) {
                                FavoriteCacheManager.probeLocalAudioDurationMs(java.io.File(localPath))
                            } else 0L
                            if (localDur in 1L until MIN_VALID_AUDIO_DURATION_MS) {
                                repo.cacheInvalidateTrack(track)
                                favCache.markTrackUnrecognized(track.trackKey(), localDur)
                                refreshFavoriteCacheSnapshot()
                            } else {
                                playUri = cached.proxyUrl.ifBlank { cached.url }
                                actualQuality = cached.quality
                                actualSource = cached.source
                            }
                        }
                    }

                    if (playUri == null) {
                        val resolved = resolveBestOnlineStream(track, quality, preferredLxSourceId)
                            ?: throw IllegalStateException("未找到可用的有效音源（已过滤45秒以下片段）")
                        if (playGeneration != gen) return@launch

                        effectiveTrack = resolved.resolvedTrack
                        playUri = resolved.playUri
                        actualQuality = resolved.quality
                        actualSource = resolved.actualSource
                        actualLxId = resolved.lxSourceId
                        resolvedForFavCache = resolved

                        if (effectiveTrack.trackKey() != track.trackKey()) {
                            onAutoSwitchedTrack(track, effectiveTrack, gen)
                        } else if (settings?.cacheEnabled == true &&
                            effectiveTrack.trackKey() !in _ui.value.favoriteKeys &&
                            resolved.rawUrl.startsWith("http")
                        ) {
                            // Cache non-favorite validated stream into Rust regular cache
                            runCatching {
                                repo.audioProxyRegister(
                                    resolved.rawUrl,
                                    resolved.headers.ifEmpty { null },
                                    effectiveTrack,
                                    actualQuality,
                                    actualSource
                                )
                            }
                        }
                    }
                }

                if (playGeneration != gen) return@launch
                activePlayFromFavCache = fromFavCache
                activePlayLxSourceId = actualLxId

                val uri = if (effectiveTrack.source == "local") {
                    Uri.fromFile(java.io.File(playUri!!))
                } else {
                    Uri.parse(playUri!!)
                }
                val metadata = MediaMetadata.Builder()
                    .setTitle(effectiveTrack.name)
                    .setArtist(effectiveTrack.artist)
                    .setAlbumTitle(effectiveTrack.album)
                    .setArtworkUri(effectiveTrack.coverUrl?.let { Uri.parse(it) })
                    .build()
                val mediaItem = MediaItem.Builder()
                    .setUri(uri)
                    .setMediaId(effectiveTrack.trackKey())
                    .setMediaMetadata(metadata)
                    .build()

                val mc = mediaController
                mc?.setMediaItem(mediaItem)
                mc?.prepare()
                mc?.play()

                val lxName = when {
                    effectiveTrack.source == "local" -> "本地文件"
                    actualLxId != null -> _ui.value.lxSources.firstOrNull { it.id == actualLxId }?.name ?: "自定义音源"
                    else -> "内置引擎"
                }

                _ui.update {
                    it.copy(
                        currentTrack = effectiveTrack,
                        isLoadingStream = false,
                        activeQuality = actualQuality.uppercase(),
                        activeSourceLabel = sourceLabel(actualSource),
                        activeLxSourceId = actualLxId,
                        activeLxSourceName = lxName,
                        currentPlayFromFavoriteCache = fromFavCache
                    )
                }

                // If playing a favorite track online, immediately pre-cache it as a validated music file
                if (!fromFavCache &&
                    resolvedForFavCache != null &&
                    effectiveTrack.source != "local" &&
                    effectiveTrack.trackKey() in _ui.value.favoriteKeys &&
                    favCache.isAutoCacheEnabled()
                ) {
                    viewModelScope.launch {
                        cacheFavoriteFromResolved(effectiveTrack, quality, resolvedForFavCache)
                    }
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

    private suspend fun fetchAndSetLyricsForTrack(track: FfiTrack, gen: Long) {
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
                if (res != null && res.lyric.isNotBlank()) {
                    lxFound = res
                    runCatching { repo.cacheSaveLyric(track, res) }
                    break
                }
            }
            lxFound ?: runCatching { repo.getLyric(track) }.getOrNull()
        }
        if (playGeneration != gen || lyricData == null) return
        val parsed = LrcParser.parse(lyricData.lyric, lyricData.tlyric)
        _ui.update { it.copy(lyrics = parsed) }
    }

    private suspend fun onAutoSwitchedTrack(oldTrack: FfiTrack, newTrack: FfiTrack, gen: Long) {
        val oldKey = oldTrack.trackKey()
        val wasUnrecognized = favCache.isTrackUnrecognized(oldKey)
        if (wasUnrecognized) {
            favCache.removeEntry(oldKey)
            runCatching { repo.cacheInvalidateTrack(oldTrack) }
            val inLib = _ui.value.favoriteKeys.contains(oldKey) ||
                _ui.value.playlists.any { pl -> pl.tracks.any { it.trackKey() == oldKey } }
            if (inLib) {
                val lib = runCatching { repo.replaceTrack(oldTrack.id, oldTrack.source, newTrack) }.getOrNull()
                if (lib != null) {
                    _ui.update {
                        it.copy(
                            favorites = lib.favorites,
                            favoriteKeys = lib.favorites.mapTo(HashSet(lib.favorites.size)) { t -> t.trackKey() },
                            playlists = lib.playlists
                        )
                    }
                }
            }
            showToast("原音源无法识别(<45s)，已自动切换至 ${sourceLabel(newTrack.source)}")
        } else {
            showToast("已自动匹配可用音源：${sourceLabel(newTrack.source)}")
        }
        // Update queue slot in-place so back/next stays consistent
        _ui.update { cur ->
            val updatedQueue = cur.queue.mapIndexed { idx, t ->
                if (idx == cur.queueIndex || t.trackKey() == oldKey) newTrack else t
            }
            cur.copy(queue = updatedQueue, currentTrack = newTrack)
        }
        _progress.value = PlaybackProgress(0L, newTrack.durationMs.toLong())
        playLyricJob?.cancel()
        playLyricJob = viewModelScope.launch {
            fetchAndSetLyricsForTrack(newTrack, gen)
        }
        refreshFavoriteCacheSnapshot()
    }

    // ---- Favorite Pre-Cache & Cleanup ----

    private fun refreshFavoriteCacheSnapshot(
        isSyncing: Boolean = _ui.value.favoriteCache.isSyncing,
        syncingTrackName: String? = _ui.value.favoriteCache.syncingTrackName,
        syncingDone: Int = _ui.value.favoriteCache.syncingDone,
        syncingTotal: Int = _ui.value.favoriteCache.syncingTotal
    ) {
        val snap = favCache.snapshot(
            isSyncing = isSyncing,
            syncingTrackName = syncingTrackName,
            syncingDone = syncingDone,
            syncingTotal = syncingTotal
        )
        _ui.update { it.copy(favoriteCache = snap) }
    }

    fun setAutoCacheFavorites(enabled: Boolean) {
        favCache.setAutoCacheEnabled(enabled)
        refreshFavoriteCacheSnapshot()
        if (enabled) {
            launchFavoriteCacheSync()
            showToast("已开启收藏歌曲自动提前缓存")
        } else {
            favCacheSyncJob?.cancel()
            refreshFavoriteCacheSnapshot(isSyncing = false, syncingTrackName = null, syncingDone = 0, syncingTotal = 0)
            showToast("已暂停收藏歌曲自动提前缓存")
        }
    }

    fun setFavoriteCacheTreeUri(uri: Uri?) {
        viewModelScope.launch {
            showToast("正在更新并扫描缓存路径…")
            favCache.setCustomDirectoryTreeUri(uri)
            val adopted = favCache.adoptExistingFiles(_ui.value.favorites)
            refreshFavoriteCacheSnapshot()
            val pathLabel = favCache.getDisplayPath()
            if (adopted > 0) {
                showToast("已更新缓存路径并识别 $adopted 首已有缓存：$pathLabel")
            } else {
                showToast("收藏缓存路径已更新：$pathLabel")
            }
            if (favCache.isAutoCacheEnabled()) {
                launchFavoriteCacheSync()
            }
        }
    }

    fun scanExistingFavoriteCache() {
        viewModelScope.launch {
            val adopted = favCache.adoptExistingFiles(_ui.value.favorites)
            refreshFavoriteCacheSnapshot()
            val total = _ui.value.favoriteCache.cachedCount
            showToast(if (adopted > 0) "已识别 $adopted 首已有缓存文件（共 $total 首）" else "扫描完成，当前已缓存 $total 首")
        }
    }

    fun syncFavoritesCacheNow() {
        if (!favCache.isAutoCacheEnabled()) {
            favCache.setAutoCacheEnabled(true)
        }
        launchFavoriteCacheSync(forceShowNotice = true)
    }

    fun clearFavoriteCache() {
        favCacheSyncJob?.cancel()
        viewModelScope.launch {
            val count = favCache.clearAll()
            refreshFavoriteCacheSnapshot(isSyncing = false, syncingTrackName = null, syncingDone = 0, syncingTotal = 0)
            showToast("已清空 $count 首收藏缓存音乐文件")
        }
    }

    fun clearUnrecognizedMarks() {
        favCache.clearAllUnrecognized()
        refreshFavoriteCacheSnapshot()
        showToast("已清除无法识别标记")
        if (favCache.isAutoCacheEnabled()) {
            launchFavoriteCacheSync()
        }
    }

    private fun launchFavoriteCacheSync(forceShowNotice: Boolean = false) {
        favCacheSyncJob?.cancel()
        favCacheSyncJob = viewModelScope.launch {
            lxSyncJob?.join()
            val favList = _ui.value.favorites
            val favKeys = _ui.value.favoriteKeys
            val adopted = favCache.adoptExistingFiles(favList, syncManifestAfter = false)
            favCache.pruneNotInFavorites(favKeys)
            refreshFavoriteCacheSnapshot()

            if (!favCache.isAutoCacheEnabled()) return@launch
            val pending = favList.filter {
                it.source != "local" &&
                    !favCache.hasValidCache(it.trackKey()) &&
                    !favCache.isTrackUnrecognized(it.trackKey())
            }
            if (pending.isEmpty()) {
                if (adopted > 0) {
                    withContext(Dispatchers.IO) { favCache.syncPortableManifestNow() }
                }
                if (forceShowNotice) {
                    showToast(
                        if (adopted > 0) "已识别 $adopted 首本地缓存，收藏已全部就绪"
                        else "收藏歌曲已全部完成缓存"
                    )
                }
                return@launch
            }
            if (forceShowNotice) {
                val msg = if (adopted > 0) {
                    "已识别 $adopted 首本地缓存，继续同步剩余 ${pending.size} 首…"
                } else {
                    "开始提前缓存 ${pending.size} 首收藏歌曲…"
                }
                showToast(msg)
            }

            val total = pending.size
            val doneCount = AtomicInteger(0)
            val sem = Semaphore(3)
            coroutineScope {
                pending.map { track ->
                    async {
                        sem.withPermit {
                            currentCoroutineContext().ensureActive()
                            if (!favCache.isAutoCacheEnabled()) return@withPermit
                            val tKey = track.trackKey()
                            if (tKey !in _ui.value.favoriteKeys || favCache.hasValidCache(tKey)) {
                                doneCount.incrementAndGet()
                                return@withPermit
                            }
                            refreshFavoriteCacheSnapshot(
                                isSyncing = true,
                                syncingTrackName = track.name,
                                syncingDone = doneCount.get(),
                                syncingTotal = total
                            )
                            runCatching { cacheSingleFavoriteTrack(track) }
                            val finished = doneCount.incrementAndGet()
                            refreshFavoriteCacheSnapshot(
                                isSyncing = true,
                                syncingTrackName = track.name,
                                syncingDone = finished,
                                syncingTotal = total
                            )
                        }
                    }
                }.awaitAll()
            }
            withContext(Dispatchers.IO) { favCache.syncPortableManifestNow() }
            refreshFavoriteCacheSnapshot(
                isSyncing = false,
                syncingTrackName = null,
                syncingDone = 0,
                syncingTotal = 0
            )
            if (forceShowNotice) {
                showToast("收藏缓存同步完成")
            }
        }
    }

    private suspend fun cacheFavoriteFromResolved(
        track: FfiTrack,
        quality: String,
        resolved: ResolvedStreamCandidate
    ) {
        val tKey = track.trackKey()
        if (tKey !in _ui.value.favoriteKeys || favCache.hasValidCache(tKey)) return
        val gen = favCache.currentTrackGeneration(tKey)
        val downloadUrl = resolved.playUri.ifBlank { resolved.rawUrl }
        if (!downloadUrl.startsWith("http://") && !downloadUrl.startsWith("https://")) return

        when (val outcome = favCache.downloadAndValidateToTemp(downloadUrl, resolved.headers, resolved.quality)) {
            is DownloadAudioOutcome.Success -> {
                favCache.commitTempAudioFile(
                    tempFile = outcome.tempFile,
                    track = track,
                    ext = outcome.ext,
                    quality = resolved.quality,
                    actualSource = resolved.actualSource,
                    lxSourceId = resolved.lxSourceId,
                    durationMs = outcome.durationMs,
                    expectedGen = gen,
                    stillFavoritedCheck = { tKey in _ui.value.favoriteKeys }
                )
                refreshFavoriteCacheSnapshot()
            }
            is DownloadAudioOutcome.ShortAudio -> {
                if (resolved.lxSourceId != null) {
                    favCache.markLxSourceUnrecognized(tKey, resolved.lxSourceId, outcome.durationMs)
                } else {
                    favCache.markTrackUnrecognized(tKey, outcome.durationMs)
                }
                refreshFavoriteCacheSnapshot()
            }
            is DownloadAudioOutcome.Failed -> Unit
        }
    }

    private suspend fun cacheSingleFavoriteTrack(track: FfiTrack) {
        val origKey = track.trackKey()
        if (origKey !in _ui.value.favoriteKeys || favCache.hasValidCache(origKey)) return
        val quality = _ui.value.settings?.quality ?: "320k"
        val activeLx = activeReadyLxIds()

        // 1. Try native platform first unless already marked <45s unrecognized
        val shortMeta = track.durationMs in 1UL until MIN_VALID_AUDIO_DURATION_MS.toULong()
        if (shortMeta) {
            favCache.markTrackUnrecognized(origKey, track.durationMs.toLong(), "曲目时长不足45秒")
        }
        if (!shortMeta && !favCache.isTrackUnrecognized(origKey)) {
            if (tryDownloadAndCommitFavorite(track, track, quality, activeLx)) {
                return
            }
        }

        // 2. Native failed or <45s -> auto-try other sources with cover & lyrics priority
        val rawCands = runCatching { repo.findFallbackCandidates(track) }.getOrDefault(emptyList())
        val (prioritized, _) = buildPrioritizedCandidateInfos(rawCands)
        for (item in prioritized) {
            currentCoroutineContext().ensureActive()
            if (origKey !in _ui.value.favoriteKeys) return
            val cand = item.track
            if (tryDownloadAndCommitFavorite(track, cand, quality, activeLx)) {
                // If original was marked unrecognized (<45s), upgrade the favorite to the valid candidate
                if (favCache.isTrackUnrecognized(origKey) && cand.trackKey() != origKey) {
                    val lib = runCatching { repo.replaceTrack(track.id, track.source, cand) }.getOrNull()
                    if (lib != null) {
                        favCache.removeEntry(origKey)
                        runCatching { repo.cacheInvalidateTrack(track) }
                        _ui.update {
                            it.copy(
                                favorites = lib.favorites,
                                favoriteKeys = lib.favorites.mapTo(HashSet(lib.favorites.size)) { t -> t.trackKey() },
                                playlists = lib.playlists
                            )
                        }
                    } else {
                        favCache.removeEntry(cand.trackKey())
                    }
                }
                return
            }
        }
    }

    private suspend fun tryDownloadAndCommitFavorite(
        storageTrack: FfiTrack,
        resolveTrack: FfiTrack,
        quality: String,
        activeLx: List<String>
    ): Boolean {
        val storageKey = storageTrack.trackKey()
        val resolveKey = resolveTrack.trackKey()

        for (sid in activeLx) {
            currentCoroutineContext().ensureActive()
            if (storageKey !in _ui.value.favoriteKeys) return false
            if (favCache.isLxSourceUnrecognized(resolveKey, sid)) continue
            val initRes = _ui.value.lxInitResults[sid] ?: continue
            if (!initRes.ok || !initRes.platforms.contains(resolveTrack.source)) continue

            val lxRes = try {
                lxEngine.requestMusicUrl(resolveTrack.source, resolveTrack, quality, sid)
            } catch (ce: CancellationException) {
                throw ce
            } catch (_: Throwable) {
                null
            } ?: continue
            val proxyUrl = repo.audioProxyRegister(lxRes.url, null, null, lxRes.quality, resolveTrack.source)

            when (val outcome = favCache.downloadAndValidateToTemp(proxyUrl, emptyMap(), lxRes.quality)) {
                is DownloadAudioOutcome.Success -> {
                    val targetTrack = if (favCache.isTrackUnrecognized(storageKey)) resolveTrack else storageTrack
                    val targetKey = targetTrack.trackKey()
                    val targetGen = favCache.currentTrackGeneration(targetKey)
                    val committed = favCache.commitTempAudioFile(
                        tempFile = outcome.tempFile,
                        track = targetTrack,
                        ext = outcome.ext,
                        quality = lxRes.quality,
                        actualSource = resolveTrack.source,
                        lxSourceId = sid,
                        durationMs = outcome.durationMs,
                        expectedGen = targetGen,
                        stillFavoritedCheck = {
                            storageKey in _ui.value.favoriteKeys || targetKey in _ui.value.favoriteKeys
                        }
                    )
                    if (committed != null) return true
                }
                is DownloadAudioOutcome.ShortAudio -> {
                    favCache.markLxSourceUnrecognized(resolveKey, sid, outcome.durationMs)
                }
                is DownloadAudioOutcome.Failed -> Unit
            }
        }

        // Try built-in resolver if LX didn't succeed
        val info = runCatching { repo.getUrl(resolveTrack, quality, true) }.getOrNull() ?: return false
        val dlUrl = info.proxyUrl.ifBlank { info.url }
        if (!dlUrl.startsWith("http://") && !dlUrl.startsWith("https://")) return false

        return when (val outcome = favCache.downloadAndValidateToTemp(dlUrl, info.headers, info.quality)) {
            is DownloadAudioOutcome.Success -> {
                val targetTrack = if (favCache.isTrackUnrecognized(storageKey)) resolveTrack else storageTrack
                val targetKey = targetTrack.trackKey()
                val targetGen = favCache.currentTrackGeneration(targetKey)
                val committed = favCache.commitTempAudioFile(
                    tempFile = outcome.tempFile,
                    track = targetTrack,
                    ext = outcome.ext,
                    quality = info.quality,
                    actualSource = info.source,
                    lxSourceId = null,
                    durationMs = outcome.durationMs,
                    expectedGen = targetGen,
                    stillFavoritedCheck = {
                        storageKey in _ui.value.favoriteKeys || targetKey in _ui.value.favoriteKeys
                    }
                )
                committed != null
            }
            is DownloadAudioOutcome.ShortAudio -> {
                favCache.markTrackUnrecognized(resolveKey, outcome.durationMs)
                false
            }
            is DownloadAudioOutcome.Failed -> false
        }
    }

    // ---- Library & Playlists ----

    fun isFavorite(track: FfiTrack): Boolean =
        _ui.value.favoriteKeys.contains(track.trackKey())

    fun toggleFavorite(track: FfiTrack) {
        val key = track.trackKey()
        viewModelScope.launch {
            val added = repo.toggleFavorite(track)
            var removedCache = false
            if (!added) {
                removedCache = favCache.removeEntry(key)
                runCatching { repo.cacheInvalidateTrack(track) }
            }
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
            refreshFavoriteCacheSnapshot()
            if (added) {
                showToast("已添加到我喜欢的音乐")
                if (favCache.isAutoCacheEnabled()) {
                    launchFavoriteCacheSync()
                }
            } else {
                showToast(if (removedCache) "已取消喜欢并自动清理缓存文件" else "已取消喜欢")
            }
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

    fun setLibrarySubTab(tab: Int) {
        val clamped = tab.coerceIn(0, 3)
        _ui.update { state ->
            pushNavSnapshot(
                state,
                currentSnapshot(state).copy(
                    tab = MainTab.LIBRARY,
                    librarySubTab = clamped,
                    openedUserPlaylistId = null,
                ),
            )
        }
    }

    fun openUserPlaylist(playlistId: String?) {
        _ui.update { state ->
            if (playlistId == null) {
                pushNavSnapshot(
                    state,
                    currentSnapshot(state).copy(openedUserPlaylistId = null),
                )
            } else {
                pushNavSnapshot(
                    state,
                    currentSnapshot(state).copy(
                        tab = MainTab.LIBRARY,
                        librarySubTab = 1,
                        openedUserPlaylistId = playlistId,
                    ),
                )
            }
        }
    }

    fun togglePlaylistPinned(playlist: FfiUserPlaylist) {
        val nextPinned = !playlist.pinned
        viewModelScope.launch {
            runCatching {
                repo.updatePlaylist(
                    playlistId = playlist.id,
                    name = playlist.name,
                    description = null,
                    coverUrl = null,
                    pinned = nextPinned
                )
            }.onSuccess { updated ->
                val sortedIds = (_ui.value.playlists.map { if (it.id == updated.id) updated else it })
                    .sortedBy { !it.pinned }
                    .map { it.id }
                val reordered = runCatching { repo.reorderPlaylists(sortedIds) }
                    .getOrElse { repo.loadLibrary().playlists }
                _ui.update { it.copy(playlists = reordered) }
                showToast(if (nextPinned) "已添加到快捷歌单「${updated.name}」" else "已从快捷歌单移除「${updated.name}」")
            }.onFailure {
                showToast("操作失败：${it.message ?: "未知错误"}")
            }
        }
    }

    fun deletePlaylist(id: String) {
        viewModelScope.launch {
            repo.deletePlaylist(id)
            val lib = repo.loadLibrary()
            _ui.update { state ->
                state.copy(
                    playlists = lib.playlists,
                    openedUserPlaylistId = if (state.openedUserPlaylistId == id) null else state.openedUserPlaylistId
                )
            }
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

    // ---- NowPlaying Source Adjustment & Fallback Picker ----

    fun openTrackSourceSheet() {
        val track = _ui.value.currentTrack ?: return
        val defaultQuery = if (track.artist.isBlank()) track.name else "${track.name} ${track.artist}"
        _ui.update {
            it.copy(
                showTrackSourceSheet = true,
                sourceSheetCandidates = emptyList(),
                loadingSourceCandidates = true,
                sourceSheetSearchQuery = defaultQuery,
                filteredUnrecognizedCandidatesCount = 0
            )
        }
        sourceSheetJob?.cancel()
        sourceSheetJob = viewModelScope.launch {
            val raw = runCatching { repo.findFallbackCandidates(track) }.getOrDefault(emptyList())
            val (prioritized, filtered) = buildPrioritizedCandidateInfos(raw)
            _ui.update {
                it.copy(
                    sourceSheetCandidates = prioritized,
                    loadingSourceCandidates = false,
                    filteredUnrecognizedCandidatesCount = filtered
                )
            }
        }
    }

    fun closeTrackSourceSheet() {
        sourceSheetJob?.cancel()
        _ui.update { it.copy(showTrackSourceSheet = false) }
    }

    fun updateSourceSheetSearchQuery(q: String) {
        _ui.update { it.copy(sourceSheetSearchQuery = q) }
    }

    fun searchTrackSourceCandidates() {
        val q = _ui.value.sourceSheetSearchQuery.trim()
        if (q.isEmpty()) return
        _ui.update {
            it.copy(
                loadingSourceCandidates = true,
                sourceSheetCandidates = emptyList(),
                filteredUnrecognizedCandidatesCount = 0
            )
        }
        sourceSheetJob?.cancel()
        sourceSheetJob = viewModelScope.launch {
            val res = runCatching { repo.search("all", q, 1, 20) }.getOrNull()
            val (prioritized, filtered) = buildPrioritizedCandidateInfos(res?.tracks.orEmpty())
            _ui.update {
                it.copy(
                    sourceSheetCandidates = prioritized,
                    loadingSourceCandidates = false,
                    filteredUnrecognizedCandidatesCount = filtered
                )
            }
        }
    }

    fun switchCurrentTrackLxSource(lxSourceId: String?) {
        val track = _ui.value.currentTrack ?: return
        val key = track.trackKey()
        viewModelScope.launch {
            favCache.removeEntry(key)
            favCache.clearUnrecognizedForTrack(key)
            runCatching { repo.cacheInvalidateTrack(track) }
            refreshFavoriteCacheSnapshot()
            _ui.update { it.copy(showTrackSourceSheet = false) }
            val label = if (lxSourceId == null) {
                "自动选择音源"
            } else {
                _ui.value.lxSources.firstOrNull { it.id == lxSourceId }?.name ?: "自定义音源"
            }
            showToast("正在切换音源：$label")
            playTrackInternal(track, preferredLxSourceId = lxSourceId, skipCaches = true)
        }
    }

    fun switchCurrentTrackQuality(quality: String) {
        val cur = _ui.value.settings ?: return
        saveSettings(cur.copy(quality = quality))
        val track = _ui.value.currentTrack ?: return
        val key = track.trackKey()
        viewModelScope.launch {
            favCache.removeEntry(key)
            runCatching { repo.cacheInvalidateTrack(track) }
            refreshFavoriteCacheSnapshot()
            _ui.update { it.copy(showTrackSourceSheet = false) }
            showToast("正在切换音质：${quality.uppercase()}")
            playTrackInternal(track, qualityOverride = quality, skipCaches = true)
        }
    }

    fun applySourceSwitchTrack(old: FfiTrack, replacement: FfiTrack) {
        val oldKey = old.trackKey()
        val newKey = replacement.trackKey()
        viewModelScope.launch {
            // Auto-delete cached music files when switching sources
            favCache.removeEntry(oldKey)
            favCache.removeEntry(newKey)
            favCache.clearUnrecognizedForTrack(newKey)
            runCatching { repo.cacheInvalidateTrack(old) }
            runCatching { repo.cacheInvalidateTrack(replacement) }

            val inLibrary = _ui.value.favoriteKeys.contains(oldKey) ||
                _ui.value.playlists.any { pl -> pl.tracks.any { it.trackKey() == oldKey } }
            if (inLibrary) {
                val lib = repo.replaceTrack(old.id, old.source, replacement)
                _ui.update {
                    it.copy(
                        favorites = lib.favorites,
                        favoriteKeys = lib.favorites.mapTo(HashSet(lib.favorites.size)) { t -> t.trackKey() },
                        playlists = lib.playlists
                    )
                }
            }

            _ui.update { cur ->
                val updatedQueue = cur.queue.toMutableList()
                val curIdx = cur.queueIndex
                var replaced = false
                for (i in updatedQueue.indices) {
                    if (i == curIdx || updatedQueue[i].trackKey() == oldKey) {
                        updatedQueue[i] = replacement
                        replaced = true
                    }
                }
                val nextIdx = if (replaced) curIdx ?: updatedQueue.indexOfFirst { it.trackKey() == newKey }.takeIf { it >= 0 } else {
                    updatedQueue.add(0, replacement)
                    0
                }
                cur.copy(
                    queue = updatedQueue,
                    queueIndex = nextIdx,
                    showTrackSourceSheet = false,
                    fallbackPickerTrack = null
                )
            }

            refreshFavoriteCacheSnapshot()
            playTrackInternal(replacement, skipCaches = true)
            showToast("已切换至 ${sourceLabel(replacement.source)}：${replacement.name}")
        }
    }

    fun openFallbackPicker(track: FfiTrack) {
        _ui.update { it.copy(fallbackPickerTrack = track, fallbackCandidates = emptyList(), loadingFallback = true) }
        viewModelScope.launch {
            val raw = runCatching { repo.findFallbackCandidates(track) }.getOrDefault(emptyList())
            val (prioritized, _) = buildPrioritizedCandidateInfos(raw)
            _ui.update { it.copy(fallbackCandidates = prioritized.map { c -> c.track }, loadingFallback = false) }
        }
    }

    fun applyFallbackTrack(old: FfiTrack, replacement: FfiTrack) {
        applySourceSwitchTrack(old, replacement)
    }

    // ---- LX Sources (Primary + Priority Reorder + Multi-Source Probe) ----

    fun activeLxIdsInOrder(): List<String> {
        val s = _ui.value.settings ?: return emptyList()
        return s.activeLxSourceIds ?: s.activeLxSourceId?.let { listOf(it) } ?: emptyList()
    }

    private fun activeReadyLxIds(): List<String> =
        activeLxIdsInOrder().filter { _ui.value.lxInitResults[it]?.ok == true }

    private fun launchLxSync(settings: FfiAppSettings, triggerFavCache: Boolean = false) {
        lxSyncJob?.cancel()
        lxSyncJob = viewModelScope.launch {
            syncActiveLxSources(settings)
            if (triggerFavCache && favCache.isAutoCacheEnabled()) {
                launchFavoriteCacheSync()
            }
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
        favCache.clearUnrecognizedForLxSource(meta.id)
        refreshFavoriteCacheSnapshot()
        _ui.update { it.copy(lxSources = list, settings = lib.settings) }
        syncActiveLxSources(lib.settings)
        if (favCache.isAutoCacheEnabled()) {
            launchFavoriteCacheSync()
        }
        showToast("已导入音源：${meta.name}")
    }

    fun toggleLxSource(id: String) {
        val currentSet = activeLxIdsInOrder().toMutableSet()
        val disabling = currentSet.contains(id)
        if (!currentSet.remove(id)) currentSet.add(id)
        val aligned = _ui.value.lxSources.map { it.id }.filter { currentSet.contains(it) }
        viewModelScope.launch {
            if (disabling) {
                favCache.removeByLxSourceId(id)
            } else {
                favCache.clearUnrecognizedForLxSource(id)
            }
            refreshFavoriteCacheSnapshot()
            repo.setActiveLxSources(aligned)
            val lib = repo.loadLibrary()
            val list = repo.listLxSources()
            _ui.update { it.copy(lxSources = list, settings = lib.settings) }
            launchLxSync(lib.settings, triggerFavCache = true)
        }
    }

    fun setPrimaryLxSource(id: String) {
        viewModelScope.launch {
            // Switching primary LX source invalidates cached files from previous LX sources
            val activeOld = _ui.value.lxSources.map { it.id }.filter { it != id }
            for (oldId in activeOld) {
                favCache.removeByLxSourceId(oldId)
            }
            favCache.clearUnrecognizedForLxSource(id)
            refreshFavoriteCacheSnapshot()

            val newList = repo.setPrimaryLxSource(id)
            val lib = repo.loadLibrary()
            _ui.update { it.copy(lxSources = newList, settings = lib.settings) }
            launchLxSync(lib.settings, triggerFavCache = true)
            val name = newList.firstOrNull { it.id == id }?.name ?: "自定义音源"
            showToast("已设为主音源：$name（已清理旧音源缓存）")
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
            for (src in _ui.value.lxSources) {
                favCache.removeByLxSourceId(src.id)
            }
            refreshFavoriteCacheSnapshot()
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
            favCache.removeByLxSourceId(id)
            refreshFavoriteCacheSnapshot()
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
        _ui.update {
            val sourceChanged = it.settings?.defaultSource != updated.defaultSource
            it.copy(settings = updated, searchSource = if (sourceChanged) updated.defaultSource else it.searchSource)
        }
        viewModelScope.launch {
            val saved = repo.saveSettings(updated)
            _ui.update {
                val sourceChanged = it.settings?.defaultSource != saved.defaultSource
                it.copy(settings = saved, searchSource = if (sourceChanged) saved.defaultSource else it.searchSource)
            }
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

    fun exportBackupJson(
        scopes: uniffi.aria_uniffi.FfiBackupScopeSelection = uniffi.aria_uniffi.FfiBackupScopeSelection(true, true, true, true, true),
        onReady: (String) -> Unit
    ) {
        viewModelScope.launch {
            runCatching { repo.exportBackupJson(scopes, false) }
                .onSuccess(onReady)
                .onFailure { showToast("导出失败：${it.message}") }
        }
    }

    fun importBackupJson(
        json: String,
        scopes: uniffi.aria_uniffi.FfiBackupScopeSelection = uniffi.aria_uniffi.FfiBackupScopeSelection(true, true, true, true, true),
        merge: Boolean = true
    ) {
        viewModelScope.launch {
            runCatching { repo.importBackupJson(json, scopes, merge) }
                .onSuccess { summary ->
                    applyRestoredSummary(summary)
                    showToast("恢复成功：收藏 ${summary.totalFavorites} 首，歌单 ${summary.totalPlaylists} 个，快捷歌单 ${summary.totalQuickPlaylists} 个")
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

    fun inspectWebDav(
        config: FfiWebDavConfig,
        onResult: (Result<uniffi.aria_uniffi.FfiBackupInspectResult>) -> Unit
    ) {
        viewModelScope.launch {
            val res = runCatching { repo.webdavInspect(config) }
            onResult(res)
        }
    }

    fun uploadWebDav(
        config: FfiWebDavConfig,
        scopes: uniffi.aria_uniffi.FfiBackupScopeSelection = uniffi.aria_uniffi.FfiBackupScopeSelection(true, true, true, true, true),
        onResult: (String) -> Unit
    ) {
        viewModelScope.launch {
            runCatching { repo.webdavUpload(config, scopes) }
                .onSuccess { res ->
                    _ui.update { it.copy(settings = res.settings) }
                    onResult("上传成功 (${res.bytesUploaded} bytes)")
                }
                .onFailure { onResult("上传失败：${it.message}") }
        }
    }

    fun downloadWebDav(
        config: FfiWebDavConfig,
        scopes: uniffi.aria_uniffi.FfiBackupScopeSelection = uniffi.aria_uniffi.FfiBackupScopeSelection(true, true, true, true, true),
        merge: Boolean = true,
        onResult: (String) -> Unit
    ) {
        viewModelScope.launch {
            runCatching { repo.webdavDownload(config, scopes, merge) }
                .onSuccess { res ->
                    applyRestoredSummary(res.summary)
                    onResult("云端恢复完成：收藏 ${res.summary.totalFavorites} 首，歌单 ${res.summary.totalPlaylists} 个，快捷歌单 ${res.summary.totalQuickPlaylists} 个，音源 ${res.summary.totalSources} 个")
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
        viewModelScope.launch {
            favCache.adoptExistingFiles(lib.favorites, syncManifestAfter = false)
            favCache.pruneNotInFavorites(favKeys)
            refreshFavoriteCacheSnapshot()
            launchLxSync(lib.settings, triggerFavCache = true)
            refreshCacheStats()
        }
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
