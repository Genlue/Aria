package com.aria.music

import android.Manifest
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Extension
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewmodel.compose.viewModel
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.MainTab
import com.aria.music.ui.components.EqualizerSheet
import com.aria.music.ui.components.FallbackPickerSheet
import com.aria.music.ui.components.MiniPlayerBar
import com.aria.music.ui.components.PlaylistPickerSheet
import com.aria.music.ui.components.QueueSheet
import com.aria.music.ui.components.TrackSourceSheet
import com.aria.music.ui.screens.DiscoverScreen
import com.aria.music.ui.screens.LibraryScreen
import com.aria.music.ui.screens.NowPlayingScreen
import com.aria.music.ui.screens.SearchScreen
import com.aria.music.ui.screens.SettingsScreen
import com.aria.music.ui.screens.SourcesScreen
import com.aria.music.ui.theme.AriaTheme

class MainActivity : ComponentActivity() {
    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        requestRuntimePermissions()

        setContent {
            val vm: AriaViewModel = viewModel()
            val state by vm.ui.collectAsState()
            val snackbarHostState = remember { SnackbarHostState() }

            LaunchedEffect(state.toastMessage) {
                val msg = state.toastMessage ?: return@LaunchedEffect
                snackbarHostState.showSnackbar(msg)
                vm.clearToast()
            }

            BackHandler(enabled = state.nowPlayingExpanded) {
                vm.setNowPlayingExpanded(false)
            }

            AriaTheme(
                themeMode = state.settings?.themeMode ?: "dark",
                accentColorKey = state.settings?.accentColor ?: "indigo"
            ) {
                Box(modifier = Modifier.fillMaxSize()) {
                    Scaffold(
                        snackbarHost = { SnackbarHost(snackbarHostState) },
                        bottomBar = {
                            Column {
                                val track = state.currentTrack
                                if (track != null) {
                                    MiniPlayerBar(
                                        track = track,
                                        isPlaying = state.isPlaying,
                                        isLoading = state.isLoadingStream,
                                        progressFlow = vm.progress,
                                        onClick = { vm.setNowPlayingExpanded(true) },
                                        onTogglePlay = { vm.togglePlay() },
                                        onNext = { vm.playNext() },
                                        onOpenQueue = { vm.setShowQueueSheet(true) }
                                    )
                                }
                                NavigationBar {
                                    MainTab.entries.forEach { tab ->
                                        val icon = when (tab) {
                                            MainTab.DISCOVER -> Icons.Rounded.Explore
                                            MainTab.SEARCH -> Icons.Rounded.Search
                                            MainTab.LIBRARY -> Icons.Rounded.LibraryMusic
                                            MainTab.SOURCES -> Icons.Rounded.Extension
                                            MainTab.SETTINGS -> Icons.Rounded.Settings
                                        }
                                        NavigationBarItem(
                                            selected = state.activeTab == tab,
                                            onClick = { vm.selectTab(tab) },
                                            icon = { Icon(icon, contentDescription = tab.label) },
                                            label = { Text(tab.label) }
                                        )
                                    }
                                }
                            }
                        }
                    ) { innerPadding ->
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(innerPadding)
                        ) {
                            when (state.activeTab) {
                                MainTab.DISCOVER -> DiscoverScreen(state, vm)
                                MainTab.SEARCH -> SearchScreen(state, vm)
                                MainTab.LIBRARY -> LibraryScreen(state, vm)
                                MainTab.SOURCES -> SourcesScreen(state, vm)
                                MainTab.SETTINGS -> SettingsScreen(state, vm)
                            }
                        }
                    }

                    AnimatedVisibility(
                        visible = state.nowPlayingExpanded,
                        enter = slideInVertically { it },
                        exit = slideOutVertically { it }
                    ) {
                        NowPlayingScreen(state, vm)
                    }

                    if (state.showQueueSheet) {
                        QueueSheet(
                            queue = state.queue,
                            currentIndex = state.queueIndex,
                            onDismiss = { vm.setShowQueueSheet(false) },
                            onSelectIndex = { idx -> vm.playTracks(state.queue, idx) }
                        )
                    }

                    if (state.showEqSheet) {
                        EqualizerSheet(
                            currentPreset = state.settings?.eqPreset ?: "flat",
                            currentBands = state.settings?.eqBands ?: List(10) { 0.0 },
                            onDismiss = { vm.setShowEqSheet(false) },
                            onPreview = { bands -> vm.previewEqBands(bands) },
                            onApply = { preset, bands -> vm.setEqPreset(preset, bands) }
                        )
                    }

                    state.playlistPickerTrack?.let { track ->
                        PlaylistPickerSheet(
                            track = track,
                            playlists = state.playlists,
                            onDismiss = { vm.openPlaylistPicker(null) },
                            onCreateAndAdd = { name -> vm.createPlaylist(name, listOf(track)) },
                            onSelectPlaylist = { pid -> vm.addTrackToPlaylist(track, pid) }
                        )
                    }

                    state.fallbackPickerTrack?.let { track ->
                        FallbackPickerSheet(
                            track = track,
                            candidates = state.fallbackCandidates,
                            isLoading = state.loadingFallback,
                            onDismiss = { vm.closeFallbackPicker() },
                            onPick = { cand -> vm.applyFallbackTrack(track, cand) }
                        )
                    }

                    if (state.showTrackSourceSheet) {
                        state.currentTrack?.let { curTrack ->
                            TrackSourceSheet(
                                track = curTrack,
                                activeSourceLabel = state.activeSourceLabel,
                                activeQuality = state.activeQuality,
                                activeLxSourceId = state.activeLxSourceId,
                                activeLxSourceName = state.activeLxSourceName,
                                fromFavoriteCache = state.currentPlayFromFavoriteCache,
                                preferredQuality = state.settings?.quality ?: "320k",
                                lxSources = state.lxSources,
                                lxInitResults = state.lxInitResults,
                                activeLxIds = vm.activeLxIdsInOrder(),
                                candidates = state.sourceSheetCandidates,
                                isLoadingCandidates = state.loadingSourceCandidates,
                                filteredUnrecognizedCount = state.filteredUnrecognizedCandidatesCount,
                                searchQuery = state.sourceSheetSearchQuery,
                                onSearchQueryChange = { vm.updateSourceSheetSearchQuery(it) },
                                onSearchSubmit = { vm.searchTrackSourceCandidates() },
                                onSelectQuality = { q -> vm.switchCurrentTrackQuality(q) },
                                onSelectLxSource = { sid -> vm.switchCurrentTrackLxSource(sid) },
                                onSelectCandidate = { cand -> vm.applySourceSwitchTrack(curTrack, cand) },
                                onDismiss = { vm.closeTrackSourceSheet() }
                            )
                        }
                    }
                }
            }
        }
    }

    private fun requestRuntimePermissions() {
        val perms = buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                add(Manifest.permission.POST_NOTIFICATIONS)
                add(Manifest.permission.READ_MEDIA_AUDIO)
            } else {
                add(Manifest.permission.READ_EXTERNAL_STORAGE)
            }
        }
        if (perms.isNotEmpty()) {
            permissionLauncher.launch(perms.toTypedArray())
        }
    }
}
