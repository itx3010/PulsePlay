package com.pulseplay.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.SearchResponse
import com.pulseplay.android.data.model.TopSearchResult
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.components.AlbumSquareCard
import com.pulseplay.android.ui.components.ArtistAvatarCard
import com.pulseplay.android.ui.components.ArtworkImage
import com.pulseplay.android.ui.components.PulseFilterChip
import com.pulseplay.android.ui.components.SectionHeader
import com.pulseplay.android.ui.components.TrackRow
import com.pulseplay.android.ui.theme.LocalPulseTheme

@Composable
fun SearchScreen(
    query: String,
    isSearching: Boolean,
    result: SearchResponse?,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    onQueryChange: (String) -> Unit,
    onSubmitQuery: () -> Unit,
    onPlayTracks: (List<Track>, Int) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartRadio: (Track) -> Unit,
    onOpenArtist: (String?, String) -> Unit,
    onOpenAlbum: (String) -> Unit,
    onVisibleTracksChanged: (List<Track>) -> Unit = {},
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current
    var filter by remember { mutableStateOf("all") }

    val quickQueries = remember {
        listOf("AL SHAMI", "Amr Diab", "Siilawy", "The Weeknd", "Travis Scott", "TUL8TE", "Billie Eilish", "Marwan Pablo")
    }

    Column(modifier = Modifier.fillMaxSize()) {
        // Header + Search Input
        Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
            Text("Search", style = MaterialTheme.typography.headlineLarge, color = theme.textPrimary)
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = query,
                onValueChange = onQueryChange,
                placeholder = { Text("Songs, artists, albums...", color = theme.textMuted) },
                leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null, tint = theme.textSecondary) },
                trailingIcon = {
                    if (query.isNotEmpty()) {
                        IconButton(onClick = { onQueryChange("") }) {
                            Icon(Icons.Rounded.Close, contentDescription = "Clear search", tint = theme.textMuted)
                        }
                    }
                },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { onSubmitQuery() }),
                shape = RoundedCornerShape(14.dp),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedContainerColor = theme.bgCard,
                    unfocusedContainerColor = theme.bgCard,
                    focusedBorderColor = theme.accent,
                    unfocusedBorderColor = theme.stroke,
                    focusedTextColor = theme.textPrimary,
                    unfocusedTextColor = theme.textPrimary,
                    cursorColor = theme.accent
                ),
                modifier = Modifier.fillMaxWidth()
            )
        }

        if (query.isBlank()) {
            // Empty state: instant discovery suggestions
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    start = 16.dp, end = 16.dp, top = 8.dp,
                    bottom = bottomPadding.calculateBottomPadding() + 20.dp
                ),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                item {
                    Text(
                        text = "Quick Searches",
                        style = MaterialTheme.typography.titleLarge,
                        color = theme.textPrimary
                    )
                    Spacer(Modifier.height(8.dp))
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(quickQueries) { q ->
                            PulseFilterChip(
                                label = q,
                                selected = false,
                                onClick = { onQueryChange(q) }
                            )
                        }
                    }
                }
                item {
                    Surface(
                        color = theme.bgCard,
                        border = BorderStroke(1.dp, theme.stroke),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text("Catalog + YouTube Audio Fallback", style = MaterialTheme.typography.titleMedium, color = theme.textPrimary)
                            Spacer(Modifier.height(4.dp))
                            Text(
                                "Search millions of tracks, artists, and albums from Deezer. If a track isn't in the catalog, PulsePlay automatically searches YouTube directly on-device.",
                                style = MaterialTheme.typography.bodySmall,
                                color = theme.textSecondary
                            )
                        }
                    }
                }
            }
        } else if (isSearching && result == null) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = theme.accent, strokeWidth = 3.dp)
            }
        } else if (result != null) {
            val resultsListState = rememberLazyListState()
            val displayedTracks = remember(result, filter) {
                when (filter) {
                    "all" -> result.tracks.take(10)
                    "tracks" -> result.tracks
                    else -> emptyList()
                }
            }
            val trackByKey = remember(displayedTracks) {
                displayedTracks.mapIndexed { idx, t -> "sr_${t.id}_$idx" to t }.toMap()
            }

            LaunchedEffect(resultsListState, trackByKey) {
                if (trackByKey.isEmpty()) return@LaunchedEffect
                snapshotFlow {
                    resultsListState.layoutInfo.visibleItemsInfo.mapNotNull { info ->
                        trackByKey[info.key as? String]
                    }
                }
                    .distinctUntilChanged { old, new ->
                        old.size == new.size && old.zip(new).all { (a, b) -> a.id == b.id }
                    }
                    .collect { visible ->
                        if (visible.isNotEmpty()) {
                            onVisibleTracksChanged(visible)
                        }
                    }
            }

            LazyRow(
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                item { PulseFilterChip("All", filter == "all", { filter = "all" }) }
                if (result.tracks.isNotEmpty()) item { PulseFilterChip("Tracks (${result.tracks.size})", filter == "tracks", { filter = "tracks" }) }
                if (result.artists.isNotEmpty()) item { PulseFilterChip("Artists (${result.artists.size})", filter == "artists", { filter = "artists" }) }
                if (result.albums.isNotEmpty()) item { PulseFilterChip("Albums (${result.albums.size})", filter == "albums", { filter = "albums" }) }
            }

            LazyColumn(
                state = resultsListState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    top = 8.dp,
                    bottom = bottomPadding.calculateBottomPadding() + 20.dp
                ),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                // Top Result
                val topHit = result.topResult
                if (filter == "all" && topHit != null) {
                    item(key = "top_result") {
                        Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                            Text("Top Result", style = MaterialTheme.typography.titleLarge, color = theme.textPrimary)
                            Spacer(Modifier.height(8.dp))
                            when (topHit) {
                                is TopSearchResult.ArtistHit -> {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(14.dp))
                                            .background(theme.bgCard)
                                            .border(1.dp, theme.strokeStrong, RoundedCornerShape(14.dp))
                                            .clickable { onOpenArtist(topHit.artist.id, topHit.artist.name) }
                                            .padding(14.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        ArtworkImage(
                                            url = topHit.artist.image,
                                            contentDescription = topHit.artist.name,
                                            isCircle = true,
                                            modifier = Modifier.size(66.dp)
                                        )
                                        Spacer(Modifier.width(14.dp))
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text("ARTIST", style = MaterialTheme.typography.labelSmall, color = theme.accent)
                                            Text(topHit.artist.name, style = MaterialTheme.typography.headlineMedium, color = theme.textPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        }
                                    }
                                }
                                is TopSearchResult.TrackHit -> {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(14.dp))
                                            .background(theme.bgCard)
                                            .border(1.dp, theme.strokeStrong, RoundedCornerShape(14.dp))
                                            .clickable { onPlayTracks(result.tracks, 0) }
                                            .padding(14.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        ArtworkImage(
                                            url = topHit.track.image,
                                            contentDescription = topHit.track.title,
                                            cornerRadius = 10.dp,
                                            modifier = Modifier.size(66.dp)
                                        )
                                        Spacer(Modifier.width(14.dp))
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = if (result.source == "youtube") "YOUTUBE AUDIO" else "SONG",
                                                style = MaterialTheme.typography.labelSmall,
                                                color = theme.accent
                                            )
                                            Text(topHit.track.title, style = MaterialTheme.typography.titleLarge, color = theme.textPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                            Text(topHit.track.artist, style = MaterialTheme.typography.bodySmall, color = theme.textSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        }
                                        Surface(color = theme.accent, shape = CircleShape, modifier = Modifier.size(40.dp)) {
                                            Box(contentAlignment = Alignment.Center) {
                                                Icon(Icons.Rounded.PlayArrow, contentDescription = "Play", tint = theme.accentFg)
                                            }
                                        }
                                    }
                                }
                                else -> Unit
                            }
                        }
                    }
                }

                // Tracks
                if ((filter == "all" || filter == "tracks") && result.tracks.isNotEmpty()) {
                    item(key = "tracks_hdr") {
                        SectionHeader("Tracks", if (result.source == "youtube") "Direct YouTube results" else null)
                    }
                    val list = if (filter == "all") result.tracks.take(10) else result.tracks
                    itemsIndexed(list, key = { idx, t -> "sr_${t.id}_$idx" }) { idx, track ->
                        Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                            TrackRow(
                                track = track,
                                isCurrent = playback.currentTrack?.id == track.id,
                                isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                                isLiked = likedIds.contains(track.id),
                                onClick = { onPlayTracks(result.tracks, idx) },
                                onToggleLike = { onToggleLike(track) },
                                onQueueClick = { onAddToQueue(track) },
                                onStartRadio = { onStartRadio(track) }
                            )
                        }
                    }
                }

                // Artists
                if ((filter == "all" || filter == "artists") && result.artists.isNotEmpty()) {
                    item(key = "artists_sec") {
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SectionHeader("Artists")
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                items(result.artists, key = { it.id }) { artist ->
                                    ArtistAvatarCard(artist = artist, onClick = { onOpenArtist(artist.id, artist.name) })
                                }
                            }
                        }
                    }
                }

                // Albums
                if ((filter == "all" || filter == "albums") && result.albums.isNotEmpty()) {
                    item(key = "albums_sec") {
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SectionHeader("Albums")
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                items(result.albums, key = { it.id }) { album ->
                                    AlbumSquareCard(album = album, onClick = { onOpenAlbum(album.id) })
                                }
                            }
                        }
                    }
                }

                if (result.tracks.isEmpty() && result.artists.isEmpty() && result.albums.isEmpty()) {
                    item(key = "empty_search") {
                        Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                            Text("No matches found for \"$query\".", style = MaterialTheme.typography.bodyMedium, color = theme.textMuted)
                        }
                    }
                }
            }
        }
    }
}
