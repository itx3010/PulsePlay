package com.pulseplay.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.pulseplay.android.ui.components.MiniPlayerBar
import com.pulseplay.android.ui.components.NowPlayingOverlay
import com.pulseplay.android.ui.screens.AlbumDetailScreen
import com.pulseplay.android.ui.screens.ArtistDetailScreen
import com.pulseplay.android.ui.screens.HomeScreen
import com.pulseplay.android.ui.screens.LibraryScreen
import com.pulseplay.android.ui.screens.PlaylistDetailScreen
import com.pulseplay.android.ui.screens.SearchScreen
import com.pulseplay.android.ui.screens.StationDetailScreen
import com.pulseplay.android.ui.screens.ThemesSettingsScreen
import com.pulseplay.android.ui.theme.LiveThemeBackdrop
import com.pulseplay.android.ui.theme.PulsePlayTheme
import com.pulseplay.android.ui.theme.PulseThemes

@Composable
fun PulsePlayRoot(viewModel: PulseViewModel) {
    val ui by viewModel.ui.collectAsStateWithLifecycle()
    val library by viewModel.library.collectAsStateWithLifecycle()
    val history by viewModel.history.collectAsStateWithLifecycle()
    val settings by viewModel.settings.collectAsStateWithLifecycle()
    val playback by viewModel.playback.collectAsStateWithLifecycle()
    val telemetry by viewModel.beatTelemetry.collectAsStateWithLifecycle()

    val themeSpec = remember(settings.themeId) { PulseThemes.byId(settings.themeId) }
    val likedIds = remember(library.likedTracks) { library.likedTracks.mapTo(HashSet()) { it.id } }
    val dynamicAccent = playback.dynamicAccentRgb?.let { Color(it.first, it.second, it.third) }
    val snackbarHostState = remember { SnackbarHostState() }

    LaunchedEffect(Unit) {
        viewModel.toasts.collect { msg ->
            snackbarHostState.showSnackbar(msg)
        }
    }

    // Predictable Android back navigation
    BackHandler(enabled = ui.showNowPlaying || ui.detailStack.isNotEmpty() || ui.activeTab != MainTab.HOME) {
        when {
            ui.showNowPlaying -> viewModel.setNowPlayingVisible(false)
            ui.detailStack.isNotEmpty() -> viewModel.popDetail()
            ui.activeTab != MainTab.HOME -> viewModel.selectTab(MainTab.HOME)
        }
    }

    PulsePlayTheme(spec = themeSpec) {
        Box(modifier = Modifier.fillMaxSize()) {
            // Full-bleed Live Animated / Ambient Theme Backdrop
            LiveThemeBackdrop(
                theme = themeSpec,
                beatEnergy = telemetry.energy,
                motionEnabled = settings.liveMotionEnabled,
                dynamicAccent = dynamicAccent
            )

            // Main Shell: Content + MiniPlayer + Bottom Nav
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
            ) {
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    val activeDetail = ui.detailStack.lastOrNull()
                    if (activeDetail != null) {
                        when (activeDetail) {
                            is DetailRoute.Artist -> ArtistDetailScreen(
                                profile = ui.artistProfile,
                                isLoading = ui.isArtistLoading,
                                isFavoriteArtist = settings.favoriteArtists.any { it.equals(activeDetail.artistName, ignoreCase = true) },
                                playback = playback,
                                likedIds = likedIds,
                                onBack = { viewModel.popDetail() },
                                onToggleFavoriteArtist = viewModel::toggleFavoriteArtist,
                                onStartRadio = { id -> viewModel.openStation(id, "radio") },
                                onPlayTracks = viewModel::playTracks,
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue,
                                onOpenArtist = viewModel::openArtist,
                                onOpenAlbum = viewModel::openAlbum
                            )
                            is DetailRoute.Album -> AlbumDetailScreen(
                                album = ui.albumDetails,
                                isLoading = ui.isAlbumLoading,
                                isSaved = library.savedAlbums.any { it.id == activeDetail.albumId },
                                playback = playback,
                                likedIds = likedIds,
                                onBack = { viewModel.popDetail() },
                                onToggleSaveAlbum = viewModel::toggleSaveAlbum,
                                onPlayTracks = viewModel::playTracks,
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue,
                                onOpenArtist = viewModel::openArtist
                            )
                            is DetailRoute.Station -> StationDetailScreen(
                                station = ui.stationDetails,
                                isLoading = ui.isStationLoading,
                                playback = playback,
                                likedIds = likedIds,
                                onBack = { viewModel.popDetail() },
                                onPlayTracks = viewModel::playTracks,
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue
                            )
                            is DetailRoute.PlaylistView -> PlaylistDetailScreen(
                                playlist = activeDetail.playlist,
                                playback = playback,
                                likedIds = likedIds,
                                onBack = { viewModel.popDetail() },
                                onPlayTracks = viewModel::playTracks,
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue
                            )
                        }
                    } else {
                        when (ui.activeTab) {
                            MainTab.HOME -> HomeScreen(
                                feed = ui.homeFeed,
                                isLoading = ui.isHomeLoading,
                                error = ui.homeError,
                                playback = playback,
                                likedIds = likedIds,
                                beatEnergy = telemetry.energy,
                                onRefresh = { viewModel.loadHomeFeed(force = true) },
                                onOpenThemes = { viewModel.selectTab(MainTab.THEMES) },
                                onPlayTracks = { list, idx -> viewModel.playTracks(list, idx, false) },
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue,
                                onOpenStation = viewModel::openStation,
                                onOpenArtist = viewModel::openArtist,
                                onOpenAlbum = viewModel::openAlbum,
                                bottomContentPadding = PaddingValues(bottom = 8.dp)
                            )
                            MainTab.SEARCH -> SearchScreen(
                                query = ui.searchQuery,
                                isSearching = ui.isSearching,
                                result = ui.searchResult,
                                playback = playback,
                                likedIds = likedIds,
                                onQueryChange = viewModel::onSearchQueryChange,
                                onSubmitQuery = viewModel::submitSearch,
                                onPlayTracks = { list, idx -> viewModel.playTracks(list, idx, false) },
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue,
                                onOpenArtist = viewModel::openArtist,
                                onOpenAlbum = viewModel::openAlbum
                            )
                            MainTab.LIBRARY -> LibraryScreen(
                                library = library,
                                history = history,
                                playback = playback,
                                likedIds = likedIds,
                                isImporting = ui.isImporting,
                                importStatus = ui.importStatus,
                                onImportSpotifyUrl = viewModel::importSpotifyUrl,
                                onImportBulkLinks = viewModel::importBulkSpotifyLinks,
                                onImportExportFile = viewModel::importExportFile,
                                onPlayTracks = { list, idx -> viewModel.playTracks(list, idx, false) },
                                onToggleLike = viewModel::toggleLike,
                                onAddToQueue = viewModel::addToQueue,
                                onOpenPlaylist = viewModel::openPlaylist,
                                onDeletePlaylist = viewModel::deletePlaylist,
                                onOpenAlbum = viewModel::openAlbum
                            )
                            MainTab.THEMES -> ThemesSettingsScreen(
                                settings = settings,
                                cacheStats = ui.cacheStats,
                                onSelectTheme = viewModel::selectTheme,
                                onToggleLiveMotion = viewModel::setLiveMotionEnabled,
                                onClearAudioCache = viewModel::clearAudioCache
                            )
                        }
                    }

                    SnackbarHost(
                        hostState = snackbarHostState,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(horizontal = 12.dp, vertical = 8.dp)
                    )
                }

                // Docked Beat-Reactive Mini-Player
                if (playback.currentTrack != null) {
                    MiniPlayerBar(
                        playback = playback,
                        telemetry = telemetry,
                        onOpenFullPlayer = { viewModel.setNowPlayingVisible(true) },
                        onTogglePlayPause = viewModel::togglePlayPause,
                        onSkipNext = viewModel::skipNext
                    )
                }

                // Bottom Navigation Bar
                NavigationBar(
                    containerColor = themeSpec.bgPanel.copy(alpha = if (themeSpec.isLive) 0.86f else 0.98f),
                    contentColor = themeSpec.textPrimary,
                    tonalElevation = 0.dp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .border(0.5.dp, themeSpec.stroke)
                        .navigationBarsPadding()
                ) {
                    val itemColors = NavigationBarItemDefaults.colors(
                        selectedIconColor = themeSpec.accent,
                        selectedTextColor = themeSpec.accent,
                        unselectedIconColor = themeSpec.textMuted,
                        unselectedTextColor = themeSpec.textMuted,
                        indicatorColor = themeSpec.accentTint
                    )

                    NavigationBarItem(
                        selected = ui.activeTab == MainTab.HOME && ui.detailStack.isEmpty(),
                        onClick = { viewModel.selectTab(MainTab.HOME) },
                        icon = { Icon(Icons.Rounded.Home, contentDescription = "Home") },
                        label = { Text("Home") },
                        colors = itemColors
                    )
                    NavigationBarItem(
                        selected = ui.activeTab == MainTab.SEARCH && ui.detailStack.isEmpty(),
                        onClick = { viewModel.selectTab(MainTab.SEARCH) },
                        icon = { Icon(Icons.Rounded.Search, contentDescription = "Search") },
                        label = { Text("Search") },
                        colors = itemColors
                    )
                    NavigationBarItem(
                        selected = ui.activeTab == MainTab.LIBRARY && ui.detailStack.isEmpty(),
                        onClick = { viewModel.selectTab(MainTab.LIBRARY) },
                        icon = { Icon(Icons.Rounded.LibraryMusic, contentDescription = "Library") },
                        label = { Text("Library") },
                        colors = itemColors
                    )
                    NavigationBarItem(
                        selected = ui.activeTab == MainTab.THEMES && ui.detailStack.isEmpty(),
                        onClick = { viewModel.selectTab(MainTab.THEMES) },
                        icon = { Icon(Icons.Rounded.Palette, contentDescription = "Themes") },
                        label = { Text("Themes") },
                        colors = itemColors
                    )
                }
            }

            // Full-Screen Now Playing Sheet
            AnimatedVisibility(
                visible = ui.showNowPlaying && playback.currentTrack != null,
                enter = slideInVertically(initialOffsetY = { it }) + fadeIn(),
                exit = slideOutVertically(targetOffsetY = { it }) + fadeOut()
            ) {
                NowPlayingOverlay(
                    playback = playback,
                    telemetry = telemetry,
                    isLiked = playback.currentTrack?.let { likedIds.contains(it.id) } ?: false,
                    likedIds = likedIds,
                    onDismiss = { viewModel.setNowPlayingVisible(false) },
                    onTogglePlayPause = viewModel::togglePlayPause,
                    onSkipNext = viewModel::skipNext,
                    onSkipPrevious = viewModel::skipPrevious,
                    onSeekTo = viewModel::seekTo,
                    onToggleShuffle = viewModel::toggleShuffle,
                    onCycleRepeat = viewModel::cycleRepeat,
                    onToggleLike = viewModel::toggleLike,
                    onOpenArtist = viewModel::openArtist,
                    onSelectQueueIndex = viewModel::selectQueueIndex
                )
            }
        }
    }
}
