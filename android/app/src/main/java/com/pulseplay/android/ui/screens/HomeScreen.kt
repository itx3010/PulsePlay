package com.pulseplay.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.HomeFeed
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.components.AlbumSquareCard
import com.pulseplay.android.ui.components.ArtistAvatarCard
import com.pulseplay.android.ui.components.MixCardItem
import com.pulseplay.android.ui.components.SectionHeader
import com.pulseplay.android.ui.components.ShowcaseBannerCard
import com.pulseplay.android.ui.components.TrackRow
import com.pulseplay.android.ui.components.TriAvatarStationCard
import com.pulseplay.android.ui.theme.LocalPulseTheme

@Composable
fun HomeScreen(
    feed: HomeFeed?,
    isLoading: Boolean,
    error: String?,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    beatEnergy: Float,
    onRefresh: () -> Unit,
    onOpenThemes: () -> Unit,
    onPlayTracks: (List<Track>, Int) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartRadio: (Track) -> Unit,
    onOpenStation: (String, String) -> Unit,
    onOpenArtist: (String?, String) -> Unit,
    onOpenAlbum: (String) -> Unit,
    bottomContentPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
            top = 10.dp,
            bottom = bottomContentPadding.calculateBottomPadding() + 18.dp
        ),
        verticalArrangement = Arrangement.spacedBy(20.dp)
    ) {
        // Branded Header
        item(key = "header") {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        modifier = Modifier
                            .size(11.dp)
                            .clip(CircleShape)
                            .background(theme.accent.copy(alpha = (0.72f + beatEnergy * 0.28f).coerceAtMost(1f)))
                    )
                    Spacer(Modifier.width(9.dp))
                    Column {
                        Text(
                            text = "PulsePlay",
                            style = MaterialTheme.typography.headlineLarge,
                            color = theme.textPrimary
                        )
                        Text(
                            text = theme.name + if (theme.isLive) " · Live" else "",
                            style = MaterialTheme.typography.bodySmall,
                            color = theme.textMuted
                        )
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onRefresh) {
                        Icon(
                            imageVector = Icons.Rounded.Refresh,
                            contentDescription = "Refresh home feed",
                            tint = theme.textSecondary
                        )
                    }
                    IconButton(onClick = onOpenThemes) {
                        Icon(
                            imageVector = Icons.Rounded.Palette,
                            contentDescription = "Themes & Settings",
                            tint = theme.accent
                        )
                    }
                }
            }
        }

        if (isLoading && feed == null) {
            item(key = "loading") {
                Box(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 84.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        CircularProgressIndicator(color = theme.accent, strokeWidth = 3.dp)
                        Spacer(Modifier.height(12.dp))
                        Text(
                            text = "Loading Arab & Global mixes...",
                            style = MaterialTheme.typography.bodyMedium,
                            color = theme.textSecondary
                        )
                    }
                }
            }
        } else if (error != null && feed == null) {
            item(key = "error") {
                Surface(
                    color = theme.bgCard,
                    border = BorderStroke(1.dp, theme.stroke),
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)
                ) {
                    Column(modifier = Modifier.padding(16.dp)) {
                        Text("Could not load catalog", style = MaterialTheme.typography.titleLarge, color = theme.textPrimary)
                        Spacer(Modifier.height(4.dp))
                        Text(error, style = MaterialTheme.typography.bodySmall, color = theme.textSecondary)
                        Spacer(Modifier.height(12.dp))
                        Button(
                            onClick = onRefresh,
                            colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                        ) {
                            Text("Retry")
                        }
                    }
                }
            }
        } else if (feed != null) {
            // 1. Made For You Showcase
            if (feed.madeForYou.isNotEmpty()) {
                item(key = "made_for_you") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionHeader("Made for you", "Personalized mixes & artist stations")
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            items(feed.madeForYou, key = { it.id }) { card ->
                                ShowcaseBannerCard(
                                    card = card,
                                    onClick = { onOpenStation(card.artistId, card.kind) }
                                )
                            }
                        }
                    }
                }
            }

            // 2. Top Mixes
            if (feed.topMixes.isNotEmpty()) {
                item(key = "top_mixes") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionHeader("Top Mixes", "Curated around your favorite voices")
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            items(feed.topMixes, key = { it.id }) { mix ->
                                MixCardItem(
                                    mix = mix,
                                    onClick = { onOpenStation(mix.artistId, "mix") }
                                )
                            }
                        }
                    }
                }
            }

            // 3. Arab Trending
            if (feed.arabTrending.isNotEmpty()) {
                item(key = "arab_header") {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("Arab Trending", style = MaterialTheme.typography.headlineMedium, color = theme.textPrimary)
                            Text("Top tracks across Arabic pop, hip-hop & indie", style = MaterialTheme.typography.bodySmall, color = theme.textMuted)
                        }
                        Surface(
                            onClick = { onPlayTracks(feed.arabTrending, 0) },
                            color = theme.accentTint,
                            shape = RoundedCornerShape(999.dp)
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(Icons.Rounded.PlayArrow, contentDescription = null, tint = theme.accent, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(4.dp))
                                Text("Play all", style = MaterialTheme.typography.labelMedium, color = theme.accent, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                }
                itemsIndexed(feed.arabTrending.take(8), key = { _, t -> "arab_${t.id}" }) { idx, track ->
                    Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                        TrackRow(
                            track = track,
                            isCurrent = playback.currentTrack?.id == track.id,
                            isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                            isLiked = likedIds.contains(track.id),
                            onClick = { onPlayTracks(feed.arabTrending, idx) },
                            onToggleLike = { onToggleLike(track) },
                            onQueueClick = { onAddToQueue(track) },
                            onStartRadio = { onStartRadio(track) },
                            indexLabel = idx + 1
                        )
                    }
                }
            }

            // 4. Artist Radio Stations
            if (feed.stations.isNotEmpty()) {
                item(key = "stations") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionHeader("Artist Radio Stations", "Endless stations inspired by each artist")
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            items(feed.stations, key = { it.id }) { st ->
                                TriAvatarStationCard(
                                    station = st,
                                    onClick = { onOpenStation(st.artistId, "radio") }
                                )
                            }
                        }
                    }
                }
            }

            // 5. Global & English Pop & Rap
            if (feed.globalTracks.isNotEmpty()) {
                item(key = "global_header") {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("Global Pop & Rap", style = MaterialTheme.typography.headlineMedium, color = theme.textPrimary)
                            Text("Interleaved Global, Pop & Hip-Hop charts", style = MaterialTheme.typography.bodySmall, color = theme.textMuted)
                        }
                        Surface(
                            onClick = { onPlayTracks(feed.globalTracks, 0) },
                            color = theme.accentTint,
                            shape = RoundedCornerShape(999.dp)
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(Icons.Rounded.PlayArrow, contentDescription = null, tint = theme.accent, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(4.dp))
                                Text("Play all", style = MaterialTheme.typography.labelMedium, color = theme.accent)
                            }
                        }
                    }
                }
                itemsIndexed(feed.globalTracks.take(8), key = { _, t -> "glob_${t.id}" }) { idx, track ->
                    Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                        TrackRow(
                            track = track,
                            isCurrent = playback.currentTrack?.id == track.id,
                            isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                            isLiked = likedIds.contains(track.id),
                            onClick = { onPlayTracks(feed.globalTracks, idx) },
                            onToggleLike = { onToggleLike(track) },
                            onQueueClick = { onAddToQueue(track) },
                            onStartRadio = { onStartRadio(track) },
                            indexLabel = idx + 1
                        )
                    }
                }
            }

            // 6. Favorite Artists
            if (feed.favoriteArtists.isNotEmpty()) {
                item(key = "fav_artists") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionHeader("Favorite Artists", "Tap to explore top tracks, albums & fans also like")
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            items(feed.favoriteArtists, key = { it.id }) { artist ->
                                ArtistAvatarCard(
                                    artist = artist,
                                    onClick = { onOpenArtist(artist.id, artist.name) }
                                )
                            }
                        }
                    }
                }
            }

            // 7. Global Albums
            if (feed.globalAlbums.isNotEmpty()) {
                item(key = "global_albums") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionHeader("Top Albums")
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            items(feed.globalAlbums, key = { it.id }) { album ->
                                AlbumSquareCard(
                                    album = album,
                                    onClick = { onOpenAlbum(album.id) }
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
