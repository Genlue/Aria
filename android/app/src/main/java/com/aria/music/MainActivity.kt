package com.aria.music

import android.Manifest
import android.app.Activity
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Extension
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.MainTab
import com.aria.music.ui.components.EqualizerSheet
import com.aria.music.ui.components.FallbackPickerSheet
import com.aria.music.ui.components.MiniPlayerBar
import com.aria.music.ui.components.PlaylistPickerSheet
import com.aria.music.ui.components.QueueSheet
import com.aria.music.ui.components.TrackSourceSheet
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidGlassAmbientBackground
import com.aria.music.ui.liquidglass.LiquidGlassBottomTabs
import com.aria.music.ui.liquidglass.LiquidTabItem
import com.aria.music.ui.liquidglass.LocalLiquidBackdrop
import com.glassdesign.glass.LocalCrystalBackdrop
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.interactiveHighlight
import com.aria.music.ui.liquidglass.layerBackdropSource
import com.aria.music.ui.liquidglass.liquidGlass
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.aria.music.ui.screens.DiscoverScreen
import com.aria.music.ui.screens.LibraryScreen
import com.aria.music.ui.screens.NowPlayingScreen
import com.aria.music.ui.screens.SearchScreen
import com.aria.music.ui.screens.SettingsScreen
import com.aria.music.ui.screens.SourcesScreen
import com.aria.music.ui.theme.AriaTheme
import com.aria.music.ui.theme.LocalAriaDarkTheme

private val LIQUID_TABS = listOf(
    LiquidTabItem("discover", "发现", Icons.Rounded.Explore),
    LiquidTabItem("search", "搜索", Icons.Rounded.Search),
    LiquidTabItem("library", "音乐库", Icons.Rounded.LibraryMusic),
    LiquidTabItem("sources", "音源", Icons.Rounded.Extension),
    LiquidTabItem("settings", "设置", Icons.Rounded.Settings)
)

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
            BackHandler(enabled = !state.nowPlayingExpanded && state.activeTab == MainTab.LIBRARY && state.openedUserPlaylistId != null) {
                vm.openUserPlaylist(null)
            }

            AriaTheme(
                themeMode = state.settings?.themeMode ?: "dark",
                accentColorKey = state.settings?.accentColor ?: "indigo"
            ) {
                val view = LocalView.current
                val isDark = LocalAriaDarkTheme.current
                val nowPlayingOpen = state.nowPlayingExpanded
                SideEffect {
                    val window = (view.context as? Activity)?.window ?: return@SideEffect
                    val controller = WindowCompat.getInsetsController(window, view)
                    controller.isAppearanceLightStatusBars = !isDark && !nowPlayingOpen
                    controller.isAppearanceLightNavigationBars = !isDark && !nowPlayingOpen
                }

                val rootBackdrop = rememberLayerBackdrop()
                val screenWidth = LocalConfiguration.current.screenWidthDp
                val wideScreen = screenWidth >= 840
                val compactRail = screenWidth < 1200
                val shellNavWidth = if (compactRail) 88.dp else 220.dp
                val bottomOverlayClearance = if (state.currentTrack != null) (if (wideScreen) 92.dp else 168.dp) else (if (wideScreen) 16.dp else 96.dp)

                CompositionLocalProvider(
                    LocalLiquidBackdrop provides rootBackdrop,
                    LocalCrystalBackdrop provides rootBackdrop,
                    LocalLiquidContentPadding provides PaddingValues(bottom = bottomOverlayClearance)
                ) {
                    Box(modifier = Modifier.fillMaxSize()) {
                        // Layer 1: Underlying luminous ambient mesh + scrolling page content recorded once
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .layerBackdropSource(rootBackdrop)
                        ) {
                            LiquidGlassAmbientBackground(
                                accentColor = MaterialTheme.colorScheme.primary,
                                isPlaying = state.isPlaying
                            )

                            Box(modifier = Modifier.fillMaxSize().then(if (wideScreen) Modifier.padding(start = shellNavWidth) else Modifier)) {
                                CompositionLocalProvider(LocalLiquidBackdrop provides null, LocalCrystalBackdrop provides null) {
                                    when (state.activeTab) {
                                        MainTab.DISCOVER -> DiscoverScreen(state, vm)
                                        MainTab.SEARCH -> SearchScreen(state, vm)
                                        MainTab.LIBRARY -> LibraryScreen(state, vm)
                                        MainTab.SOURCES -> SourcesScreen(state, vm)
                                        MainTab.SETTINGS -> SettingsScreen(state, vm)
                                    }
                                }
                            }
                        }

                        // Layer 2: Floating MiniPlayer; phone dock below, tablet rail on the left.
                        if (wideScreen) {
                            val railShape = remember { BottomBarSquircleShape(CornerSize(26.dp), smoothing = 0.6f) }
                            val railItemShape = remember { BottomBarSquircleShape(CornerSize(16.dp), smoothing = 0.6f) }
                            Row(modifier = Modifier.fillMaxSize()) {
                                Column(
                                    modifier = Modifier
                                        .width(shellNavWidth)
                                        .fillMaxHeight()
                                        .navigationBarsPadding()
                                        .padding(if (compactRail) 8.dp else 16.dp)
                                        .liquidGlass(
                                            backdrop = rootBackdrop,
                                            shape = railShape,
                                            blurRadius = 16.dp,
                                            refractionHeight = 16.dp,
                                            refractionAmount = 18.dp,
                                            depthEffect = 0.15f,
                                            chromaticAberration = 0.25f
                                        )
                                        .clip(railShape)
                                        .verticalScroll(rememberScrollState())
                                        .padding(vertical = 20.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp)
                                ) {
                                    if (!compactRail) {
                                        Text(
                                            "Aria",
                                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                                            style = MaterialTheme.typography.headlineSmall,
                                            fontWeight = FontWeight.Bold,
                                            color = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                    LIQUID_TABS.forEachIndexed { index, tab ->
                                        val selected = state.activeTab.ordinal == index &&
                                            !(tab.id == "library" && state.openedUserPlaylistId != null && state.playlists.any { it.pinned && it.id == state.openedUserPlaylistId })
                                        val itemHighlight = rememberInteractiveHighlightState()
                                        val selectedGlassModifier = if (selected) {
                                            Modifier.liquidGlassSurface(
                                                shape = railItemShape,
                                                tint = MaterialTheme.colorScheme.primary.copy(alpha = if (isDark) 0.22f else 0.14f),
                                                highlightAlpha = 1.15f
                                            )
                                        } else {
                                            Modifier
                                        }
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(horizontal = if (compactRail) 4.dp else 10.dp)
                                                .then(selectedGlassModifier)
                                                .interactiveHighlight(
                                                    state = itemHighlight,
                                                    shape = railItemShape,
                                                    highlightColor = if (selected) MaterialTheme.colorScheme.primary else Color.Unspecified,
                                                    enableJelly = false
                                                )
                                                .clip(railItemShape)
                                                .clickable(role = androidx.compose.ui.semantics.Role.Tab) {
                                                    if (MainTab.entries[index] == MainTab.LIBRARY) {
                                                        vm.openUserPlaylist(null)
                                                    }
                                                    vm.selectTab(MainTab.entries[index])
                                                }
                                                .padding(horizontal = if (compactRail) 12.dp else 14.dp, vertical = 14.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = if (compactRail) Arrangement.Center else Arrangement.spacedBy(12.dp)
                                        ) {
                                            Icon(tab.icon, contentDescription = if (compactRail) tab.label else null, tint = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                                            if (!compactRail) Text(tab.label, color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                                        }
                                    }
                                    val quickPlaylists = state.playlists.filter { it.pinned }
                                    if (!compactRail && quickPlaylists.isNotEmpty()) {
                                        Spacer(Modifier.height(6.dp))
                                        Text(
                                            text = "快捷歌单",
                                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant
                                        )
                                        quickPlaylists.forEach { pl ->
                                            key(pl.id) {
                                                val plSelected = state.activeTab == MainTab.LIBRARY && state.openedUserPlaylistId == pl.id
                                                val plHighlight = rememberInteractiveHighlightState()
                                                val plGlassModifier = if (plSelected) {
                                                    Modifier.liquidGlassSurface(
                                                        shape = railItemShape,
                                                        tint = MaterialTheme.colorScheme.primary.copy(alpha = if (isDark) 0.22f else 0.14f),
                                                        highlightAlpha = 1.15f
                                                    )
                                                } else {
                                                    Modifier
                                                }
                                                Row(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .padding(horizontal = 10.dp)
                                                        .then(plGlassModifier)
                                                        .interactiveHighlight(
                                                            state = plHighlight,
                                                            shape = railItemShape,
                                                            highlightColor = if (plSelected) MaterialTheme.colorScheme.primary else Color.Unspecified,
                                                            enableJelly = false
                                                        )
                                                        .clip(railItemShape)
                                                        .clickable { vm.openUserPlaylist(pl.id) }
                                                        .padding(horizontal = 14.dp, vertical = 10.dp),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                                                ) {
                                                    Icon(
                                                        imageVector = Icons.Rounded.PushPin,
                                                        contentDescription = null,
                                                        tint = if (plSelected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.primary.copy(alpha = 0.78f),
                                                        modifier = Modifier.size(16.dp)
                                                    )
                                                    Text(
                                                        text = pl.name,
                                                        color = if (plSelected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                        modifier = Modifier.weight(1f)
                                                    )
                                                    Text(
                                                        text = "${pl.tracks.size}",
                                                        style = MaterialTheme.typography.labelSmall,
                                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                                Box(modifier = Modifier.weight(1f).fillMaxHeight()) {
                                    Box(modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth().navigationBarsPadding().padding(horizontal = 20.dp, vertical = 10.dp)) {
                                        state.currentTrack?.let { track ->
                                            MiniPlayerBar(
                                                track = track,
                                                isPlaying = state.isPlaying,
                                                isLoading = state.isLoadingStream,
                                                progressFlow = vm.progress,
                                                backdrop = rootBackdrop,
                                                onClick = { vm.setNowPlayingExpanded(true) },
                                                onTogglePlay = { vm.togglePlay() },
                                                onNext = { vm.playNext() },
                                                onOpenQueue = { vm.setShowQueueSheet(true) }
                                            )
                                        }
                                    }
                                }
                            }
                        } else {
                            Column(
                                modifier = Modifier
                                    .align(Alignment.BottomCenter)
                                    .fillMaxWidth()
                                    .navigationBarsPadding()
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                                horizontalAlignment = Alignment.CenterHorizontally
                            ) {
                                val track = state.currentTrack
                                if (track != null) {
                                    MiniPlayerBar(
                                        track = track,
                                        isPlaying = state.isPlaying,
                                        isLoading = state.isLoadingStream,
                                        progressFlow = vm.progress,
                                        backdrop = rootBackdrop,
                                        onClick = { vm.setNowPlayingExpanded(true) },
                                        onTogglePlay = { vm.togglePlay() },
                                        onNext = { vm.playNext() },
                                        onOpenQueue = { vm.setShowQueueSheet(true) }
                                    )
                                }
                                LiquidGlassBottomTabs(
                                    tabs = LIQUID_TABS,
                                    selectedIndex = state.activeTab.ordinal,
                                    onSelect = { idx -> MainTab.entries.getOrNull(idx)?.let { vm.selectTab(it) } },
                                    backdrop = rootBackdrop
                                )
                            }
                        }

                        // Layer 3: Floating Glass Snackbar
                        SnackbarHost(
                            hostState = snackbarHostState,
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
                                .navigationBarsPadding()
                                .then(if (wideScreen) Modifier.padding(start = shellNavWidth) else Modifier)
                                .padding(horizontal = 24.dp)
                                .padding(bottom = bottomOverlayClearance + 8.dp)
                        ) { data ->
                            val snackbarShape = remember { BottomBarSquircleShape(CornerSize(24.dp), smoothing = 0.6f) }
                            Box(
                                modifier = Modifier
                                    .liquidGlass(
                                        backdrop = rootBackdrop,
                                        shape = snackbarShape,
                                        blurRadius = 18.dp,
                                        chromaticAberration = 0.3f
                                    )
                                    .padding(horizontal = 18.dp, vertical = 10.dp)
                            ) {
                                Text(
                                    text = data.visuals.message,
                                    style = MaterialTheme.typography.bodySmall,
                                    fontWeight = FontWeight.Medium,
                                    color = MaterialTheme.colorScheme.onSurface
                                )
                            }
                        }

                        // Layer 4: Full-screen Immersive NowPlaying Overlay
                        AnimatedVisibility(
                            visible = state.nowPlayingExpanded,
                            enter = slideInVertically { it } + fadeIn(),
                            exit = slideOutVertically { it } + fadeOut()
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
