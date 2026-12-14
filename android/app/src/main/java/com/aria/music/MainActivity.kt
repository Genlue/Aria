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
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Extension
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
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
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.layerBackdropSource
import com.aria.music.ui.liquidglass.liquidGlass
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.glassdesign.components.DockItem
import com.glassdesign.components.DockOrientation
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassNavColumn
import com.glassdesign.components.GlassNavDock
import com.glassdesign.components.GlassNavItem
import com.glassdesign.components.GlassNavSection
import com.glassdesign.glass.LocalCrystalBackdrop
import com.glassdesign.theme.GlassTheme
import com.glassdesign.theme.LocalGlassBackdrop
import com.glassdesign.theme.ResolvedGlassTier
import com.glassdesign.tokens.GlassGeneratedTokens
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop as rememberStageBackdrop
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
                val rootStageBackdrop = rememberStageBackdrop()
                val useLiveStageBackdrop = GlassTheme.resolvedTier != ResolvedGlassTier.SolidFallback
                val screenWidth = LocalConfiguration.current.screenWidthDp
                val wideScreen = screenWidth >= 840
                val useFloatingLeftDock = wideScreen && screenWidth < 1200
                val usePersistentSidebar = screenWidth >= 1200
                val shellNavWidth = if (usePersistentSidebar) GlassGeneratedTokens.Metrics.navWidth else if (useFloatingLeftDock) 80.dp else 0.dp
                val navBarBottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                val bottomOverlayClearance = navBarBottom + if (state.currentTrack != null) {
                    if (wideScreen) 96.dp else 174.dp
                } else {
                    if (wideScreen) 24.dp else 98.dp
                }
                val dockItems = remember {
                    listOf(
                        DockItem("discover", "发现", GlassGeneratedTokens.IconKey.COMPASS),
                        DockItem("search", "搜索", GlassGeneratedTokens.IconKey.SEARCH),
                        DockItem("library", "音乐库", GlassGeneratedTokens.IconKey.ALBUM),
                        DockItem("sources", "音源", GlassGeneratedTokens.IconKey.PUZZLE),
                        DockItem("settings", "设置", GlassGeneratedTokens.IconKey.SETTINGS),
                    )
                }

                CompositionLocalProvider(
                    LocalLiquidBackdrop provides rootBackdrop,
                    LocalCrystalBackdrop provides rootBackdrop,
                    LocalGlassBackdrop provides if (useLiveStageBackdrop) rootStageBackdrop else null,
                    LocalLiquidContentPadding provides PaddingValues(
                        start = if (useFloatingLeftDock) shellNavWidth else 0.dp,
                        bottom = bottomOverlayClearance
                    )
                ) {
                    // B 的非线性 + A 的弹跳融合弹簧（stiffness = 315, dampingRatio = 0.85）
                    val morphSpring = remember { spring<Float>(dampingRatio = 0.85f, stiffness = 315f) }
                    val expandAnim = remember { Animatable(if (state.nowPlayingExpanded) 1f else 0f) }
                    val morphScope = rememberCoroutineScope()
                    var isDraggingMorph by remember { mutableStateOf(false) }
                    var rootSize by remember { mutableStateOf(IntSize.Zero) }
                    var miniBarRect by remember { mutableStateOf<Rect?>(null) }
                    val density = LocalDensity.current

                    LaunchedEffect(state.nowPlayingExpanded) {
                        if (!isDraggingMorph) {
                            val target = if (state.nowPlayingExpanded) 1f else 0f
                            expandAnim.animateTo(targetValue = target, animationSpec = morphSpring)
                        }
                    }

                    val morphTravelPx = (rootSize.height.toFloat() * 0.72f).coerceAtLeast(with(density) { 420.dp.toPx() })
                    val handleMorphDragStart: () -> Unit = {
                        isDraggingMorph = true
                        morphScope.launch { expandAnim.stop() }
                    }
                    val handleMorphDragDelta: (Float) -> Unit = { deltaY ->
                        morphScope.launch {
                            val rawDeltaP = -deltaY / morphTravelPx
                            val cur = expandAnim.value
                            val next = when {
                                cur + rawDeltaP > 1f -> 1f + ((cur + rawDeltaP - 1f) * 0.14f).coerceAtMost(0.08f)
                                cur + rawDeltaP < 0f -> ((cur + rawDeltaP) * 0.14f).coerceAtLeast(-0.08f)
                                else -> cur + rawDeltaP
                            }
                            expandAnim.snapTo(next)
                        }
                    }
                    val handleMorphDragEnd: (Float) -> Unit = { velocityYPxPerSec ->
                        val velP = (-velocityYPxPerSec / morphTravelPx).coerceIn(-6f, 6f)
                        val cur = expandAnim.value
                        val shouldExpand = when {
                            velP > 0.65f -> true
                            velP < -0.65f -> false
                            else -> cur > 0.34f
                        }
                        isDraggingMorph = false
                        vm.setNowPlayingExpanded(shouldExpand)
                        morphScope.launch {
                            expandAnim.animateTo(
                                targetValue = if (shouldExpand) 1f else 0f,
                                initialVelocity = velP,
                                animationSpec = morphSpring
                            )
                        }
                    }

                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .onSizeChanged { rootSize = it }
                    ) {
                        // Layer 1: Underlying restrained neutral canvas + edge-to-edge scrolling content
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .graphicsLayer {
                                    val pClamp = expandAnim.value.coerceIn(0f, 1f)
                                    val bgScale = 1f - 0.065f * pClamp
                                    scaleX = bgScale
                                    scaleY = bgScale
                                    if (pClamp > 0.002f) {
                                        clip = true
                                        shape = RoundedCornerShape((24f * pClamp).dp)
                                    }
                                }
                                .then(if (useLiveStageBackdrop) Modifier.layerBackdrop(rootStageBackdrop) else Modifier)
                                .layerBackdropSource(rootBackdrop)
                        ) {
                            LiquidGlassAmbientBackground(
                                accentColor = MaterialTheme.colorScheme.primary,
                                isPlaying = state.isPlaying
                            )

                            Row(modifier = Modifier.fillMaxSize()) {
                                if (usePersistentSidebar) {
                                    GlassNavColumn(modifier = Modifier.width(shellNavWidth).fillMaxHeight()) {
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(
                                                    horizontal = GlassGeneratedTokens.Spacing.s5,
                                                    vertical = GlassGeneratedTokens.Spacing.s4,
                                                ),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                        ) {
                                            Text(
                                                text = "Aria",
                                                color = GlassTheme.colors.textPrimary,
                                                fontSize = GlassGeneratedTokens.Typography.fs22,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                        GlassNavSection(label = "导航")
                                        dockItems.forEachIndexed { index, item ->
                                            val selected = state.activeTab.ordinal == index &&
                                                !(item.id == "library" && state.openedUserPlaylistId != null && state.playlists.any { it.pinned && it.id == state.openedUserPlaylistId })
                                            GlassNavItem(
                                                icon = item.icon,
                                                label = item.label,
                                                selected = selected,
                                                onClick = {
                                                    if (MainTab.entries[index] == MainTab.LIBRARY) {
                                                        vm.openUserPlaylist(null)
                                                    }
                                                    vm.selectTab(MainTab.entries[index])
                                                },
                                            )
                                        }
                                        val quickPlaylists = state.playlists.filter { it.pinned }
                                        if (quickPlaylists.isNotEmpty()) {
                                            Spacer(Modifier.height(GlassGeneratedTokens.Spacing.s4))
                                            GlassNavSection(label = "快捷歌单")
                                            quickPlaylists.forEach { pl ->
                                                key(pl.id) {
                                                    val plSelected = state.activeTab == MainTab.LIBRARY && state.openedUserPlaylistId == pl.id
                                                    GlassNavItem(
                                                        icon = GlassGeneratedTokens.IconKey.PIN,
                                                        label = pl.name,
                                                        selected = plSelected,
                                                        badge = pl.tracks.size.toString(),
                                                        onClick = { vm.openUserPlaylist(pl.id) },
                                                    )
                                                }
                                            }
                                        }
                                    }
                                    GlassDivider(vertical = true)
                                }

                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxHeight()
                                ) {
                                    CompositionLocalProvider(
                                        LocalLiquidBackdrop provides null,
                                        LocalCrystalBackdrop provides null,
                                        LocalGlassBackdrop provides null,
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
                            }
                        }

                        // Layer 2: Floating MiniPlayer + GlassDesign v0.15.7 unified floating dock (left on tablet, bottom on phone)
                        if (wideScreen) {
                            if (useFloatingLeftDock) {
                                GlassNavDock(
                                    items = dockItems,
                                    selectedId = dockItems.getOrNull(state.activeTab.ordinal)?.id ?: "discover",
                                    onSelect = { selectedId ->
                                        val idx = dockItems.indexOfFirst { it.id == selectedId }
                                        if (idx >= 0) {
                                            if (MainTab.entries[idx] == MainTab.LIBRARY) vm.openUserPlaylist(null)
                                            vm.selectTab(MainTab.entries[idx])
                                        }
                                    },
                                    orientation = DockOrientation.Left,
                                    modifier = Modifier.align(Alignment.CenterStart),
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .align(Alignment.BottomCenter)
                                    .fillMaxWidth()
                                    .padding(start = shellNavWidth)
                                    .navigationBarsPadding()
                                    .padding(horizontal = 20.dp, vertical = 10.dp)
                            ) {
                                state.currentTrack?.let { track ->
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .onGloballyPositioned { coords -> miniBarRect = coords.boundsInRoot() }
                                            .graphicsLayer {
                                                val p = expandAnim.value
                                                val fade = morphSmoothstep(0f, 0.22f, p)
                                                alpha = 1f - fade
                                                val bounce = p.coerceAtMost(0f)
                                                scaleX = 1f + bounce * 0.45f
                                                scaleY = 1f + bounce * 0.90f
                                            }
                                    ) {
                                        MiniPlayerBar(
                                            track = track,
                                            isPlaying = state.isPlaying,
                                            isLoading = state.isLoadingStream,
                                            progressFlow = vm.progress,
                                            backdrop = rootBackdrop,
                                            onClick = { vm.setNowPlayingExpanded(true) },
                                            onTogglePlay = { vm.togglePlay() },
                                            onNext = { vm.playNext() },
                                            onOpenQueue = { vm.setShowQueueSheet(true) },
                                            onDragStart = handleMorphDragStart,
                                            onDragDelta = handleMorphDragDelta,
                                            onDragEnd = handleMorphDragEnd
                                        )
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
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .onGloballyPositioned { coords -> miniBarRect = coords.boundsInRoot() }
                                            .graphicsLayer {
                                                val p = expandAnim.value
                                                val fade = morphSmoothstep(0f, 0.22f, p)
                                                alpha = 1f - fade
                                                val bounce = p.coerceAtMost(0f)
                                                scaleX = 1f + bounce * 0.45f
                                                scaleY = 1f + bounce * 0.90f
                                            }
                                    ) {
                                        MiniPlayerBar(
                                            track = track,
                                            isPlaying = state.isPlaying,
                                            isLoading = state.isLoadingStream,
                                            progressFlow = vm.progress,
                                            backdrop = rootBackdrop,
                                            onClick = { vm.setNowPlayingExpanded(true) },
                                            onTogglePlay = { vm.togglePlay() },
                                            onNext = { vm.playNext() },
                                            onOpenQueue = { vm.setShowQueueSheet(true) },
                                            onDragStart = handleMorphDragStart,
                                            onDragDelta = handleMorphDragDelta,
                                            onDragEnd = handleMorphDragEnd
                                        )
                                    }
                                }
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .graphicsLayer {
                                            val dockFade = morphSmoothstep(0f, 0.35f, expandAnim.value)
                                            alpha = 1f - dockFade
                                            translationY = 48.dp.toPx() * dockFade
                                        }
                                ) {
                                    LiquidGlassBottomTabs(
                                        tabs = LIQUID_TABS,
                                        selectedIndex = state.activeTab.ordinal,
                                        onSelect = { idx -> MainTab.entries.getOrNull(idx)?.let { vm.selectTab(it) } },
                                        backdrop = rootBackdrop
                                    )
                                }
                            }
                        }

                        // Layer 3: Floating Glass Snackbar
                        SnackbarHost(
                            hostState = snackbarHostState,
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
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
                                        blurRadius = 10.dp,
                                        chromaticAberration = 0f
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

                        // Depth scrim behind morphing immersive player
                        val showMorphOverlay = state.nowPlayingExpanded || isDraggingMorph || expandAnim.value > 0.003f
                        if (showMorphOverlay) {
                            Box(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .graphicsLayer {
                                        alpha = 0.46f * expandAnim.value.coerceIn(0f, 1f)
                                    }
                                    .background(Color.Black)
                            )

                            // Layer 4: Spring-Morph Immersive NowPlaying Overlay originating from MiniPlayerBar
                            val morphShape = remember(miniBarRect) {
                                object : Shape {
                                    override fun createOutline(
                                        size: Size,
                                        layoutDirection: LayoutDirection,
                                        density: Density
                                    ): Outline {
                                        val pClamp = expandAnim.value.coerceIn(0f, 1f)
                                        val fallbackW = (size.width - with(density) { 28.dp.toPx() }).coerceAtLeast(120f)
                                        val fallbackH = with(density) { 68.dp.toPx() }
                                        val fallbackTop = (size.height - with(density) { 156.dp.toPx() }).coerceAtLeast(0f)
                                        val src = miniBarRect ?: Rect(
                                            left = (size.width - fallbackW) * 0.5f,
                                            top = fallbackTop,
                                            right = (size.width + fallbackW) * 0.5f,
                                            bottom = fallbackTop + fallbackH
                                        )
                                        val l = src.left * (1f - pClamp)
                                        val t = src.top * (1f - pClamp)
                                        val r = src.right + (size.width - src.right) * pClamp
                                        val b = src.bottom + (size.height - src.bottom) * pClamp
                                        val rad = with(density) { (26f * (1f - pClamp)).dp.toPx() }
                                        return Outline.Rounded(
                                            RoundRect(
                                                left = l,
                                                top = t,
                                                right = r,
                                                bottom = b,
                                                cornerRadius = CornerRadius(rad, rad)
                                            )
                                        )
                                    }
                                }
                            }
                            Box(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .graphicsLayer {
                                        val p = expandAnim.value
                                        alpha = morphSmoothstep(0f, 0.14f, p)
                                        val overshoot = (p - 1f).coerceAtLeast(0f)
                                        val osScale = 1f + overshoot * 0.35f
                                        scaleX = osScale
                                        scaleY = osScale
                                        clip = p < 0.998f
                                        shape = morphShape
                                    }
                            ) {
                                NowPlayingScreen(
                                    state = state,
                                    vm = vm,
                                    onDragStart = handleMorphDragStart,
                                    onDragDelta = handleMorphDragDelta,
                                    onDragEnd = handleMorphDragEnd,
                                    contentRevealAlpha = { morphSmoothstep(0.18f, 0.74f, expandAnim.value) },
                                    contentRevealProgress = { expandAnim.value }
                                )
                            }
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

private fun morphSmoothstep(edge0: Float, edge1: Float, x: Float): Float {
    val t = ((x - edge0) / (edge1 - edge0)).coerceIn(0f, 1f)
    return t * t * (3f - 2f * t)
}
