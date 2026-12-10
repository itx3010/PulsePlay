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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Bookmark
import androidx.compose.material.icons.rounded.BookmarkBorder
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.AlbumDetails
import com.pulseplay.android.data.model.ArtistProfile
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.StationDetails
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.components.AlbumSquareCard
import com.pulseplay.android.ui.components.ArtistAvatarCard
import com.pulseplay.android.ui.components.ArtworkImage
import com.pulseplay.android.ui.components.SectionHeader
import com.pulseplay.android.ui.components.TrackRow
import com.pulseplay.android.ui.theme.LocalPulseTheme

@Composable
fun ArtistDetailScreen(
    profile: ArtistProfile?,
    isLoading: Boolean,
    isFavoriteArtist: Boolean,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    onBack: () -> Unit,
    onToggleFavoriteArtist: (String) -> Unit,
    onStartRadio: (String) -> Unit,
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartTrackRadio: (Track) -> Unit,
    onOpenArtist: (String?, String) -> Unit,
    onOpenAlbum: (String) -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current
    if (isLoading && profile == null) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator(color = theme.accent)
        }
        return
    }
    val artist = profile ?: return

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding.calculateBottomPadding() + 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        item(key = "hero") {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            listOf(theme.accent.copy(alpha = 0.24f), Color.Transparent)
                        )
                    )
                    .padding(horizontal = 16.dp, vertical = 10.dp)
            ) {
                Column {
                    IconButton(onClick = onBack, modifier = Modifier.size(36.dp)) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = theme.textPrimary)
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        ArtworkImage(
                            url = artist.image,
                            contentDescription = artist.name,
                            isCircle = true,
                            modifier = Modifier.size(96.dp)
                        )
                        Spacer(Modifier.width(16.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text("ARTIST", style = MaterialTheme.typography.labelSmall, color = theme.accent)
                            Text(
                                text = artist.name,
                                style = MaterialTheme.typography.headlineLarge,
                                color = theme.textPrimary,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (artist.fans > 0L) {
                                Text(
                                    text = "${formatFans(artist.fans)} fans",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = theme.textSecondary
                                )
                            }
                        }
                    }
                    Spacer(Modifier.height(14.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Button(
                            onClick = { if (artist.topTracks.isNotEmpty()) onPlayTracks(artist.topTracks, 0, false) },
                            enabled = artist.topTracks.isNotEmpty(),
                            colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                        ) {
                            Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("Play")
                        }
                        if (artist.id.isNotBlank()) {
                            OutlinedButton(
                                onClick = { onStartRadio(artist.id) },
                                border = BorderStroke(1.dp, theme.strokeStrong)
                            ) {
                                Icon(Icons.Rounded.Radio, contentDescription = null, tint = theme.textPrimary, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(5.dp))
                                Text("Radio", color = theme.textPrimary)
                            }
                        }
                        OutlinedButton(
                            onClick = { onToggleFavoriteArtist(artist.name) },
                            border = BorderStroke(1.dp, if (isFavoriteArtist) theme.accent else theme.strokeStrong)
                        ) {
                            Icon(
                                imageVector = if (isFavoriteArtist) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                contentDescription = null,
                                tint = if (isFavoriteArtist) theme.accent else theme.textPrimary,
                                modifier = Modifier.size(16.dp)
                            )
                            Spacer(Modifier.width(5.dp))
                            Text(
                                text = if (isFavoriteArtist) "Following" else "Follow",
                                color = if (isFavoriteArtist) theme.accent else theme.textPrimary
                            )
                        }
                    }
                }
            }
        }

        if (artist.topTracks.isNotEmpty()) {
            item(key = "top_tracks_hdr") { SectionHeader("Popular Tracks") }
            itemsIndexed(artist.topTracks, key = { idx, t -> "at_${t.id}_$idx" }) { idx, track ->
                Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                    TrackRow(
                        track = track,
                        isCurrent = playback.currentTrack?.id == track.id,
                        isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                        isLiked = likedIds.contains(track.id),
                        onClick = { onPlayTracks(artist.topTracks, idx, false) },
                        onToggleLike = { onToggleLike(track) },
                        onQueueClick = { onAddToQueue(track) },
                        onStartRadio = { onStartTrackRadio(track) },
                        indexLabel = idx + 1
                    )
                }
            }
        }

        if (artist.albums.isNotEmpty()) {
            item(key = "albums") {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    SectionHeader("Discography")
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        items(artist.albums, key = { it.id }) { alb ->
                            AlbumSquareCard(album = alb, onClick = { onOpenAlbum(alb.id) })
                        }
                    }
                }
            }
        }

        if (artist.relatedArtists.isNotEmpty()) {
            item(key = "fans_also_like") {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    SectionHeader("Fans also like")
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        items(artist.relatedArtists, key = { it.id }) { rel ->
                            ArtistAvatarCard(artist = rel, onClick = { onOpenArtist(rel.id, rel.name) })
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun AlbumDetailScreen(
    album: AlbumDetails?,
    isLoading: Boolean,
    isSaved: Boolean,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    onBack: () -> Unit,
    onToggleSaveAlbum: (AlbumDetails) -> Unit,
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartTrackRadio: (Track) -> Unit,
    onOpenArtist: (String?, String) -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current
    if (isLoading && album == null) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator(color = theme.accent)
        }
        return
    }
    val alb = album ?: return

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding.calculateBottomPadding() + 20.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        item(key = "album_hdr") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Brush.verticalGradient(listOf(theme.accent.copy(alpha = 0.22f), Color.Transparent)))
                    .padding(horizontal = 16.dp, vertical = 10.dp)
            ) {
                IconButton(onClick = onBack, modifier = Modifier.size(36.dp)) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = theme.textPrimary)
                }
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ArtworkImage(url = alb.image, contentDescription = alb.title, cornerRadius = 14.dp, modifier = Modifier.size(104.dp))
                    Spacer(Modifier.width(14.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text("ALBUM", style = MaterialTheme.typography.labelSmall, color = theme.accent)
                        Text(alb.title, style = MaterialTheme.typography.headlineMedium, color = theme.textPrimary, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = alb.artist,
                            style = MaterialTheme.typography.titleMedium,
                            color = theme.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        if (alb.releaseDate.isNotBlank()) {
                            Text("${alb.releaseDate} · ${alb.tracks.size} tracks", style = MaterialTheme.typography.bodySmall, color = theme.textMuted)
                        }
                    }
                }
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = { if (alb.tracks.isNotEmpty()) onPlayTracks(alb.tracks, 0, false) },
                        colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                    ) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Play")
                    }
                    OutlinedButton(
                        onClick = { if (alb.tracks.isNotEmpty()) onPlayTracks(alb.tracks, 0, true) },
                        border = BorderStroke(1.dp, theme.strokeStrong)
                    ) {
                        Icon(Icons.Rounded.Shuffle, contentDescription = null, tint = theme.textPrimary, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("Shuffle", color = theme.textPrimary)
                    }
                    OutlinedButton(
                        onClick = { onToggleSaveAlbum(alb) },
                        border = BorderStroke(1.dp, if (isSaved) theme.accent else theme.strokeStrong)
                    ) {
                        Icon(
                            imageVector = if (isSaved) Icons.Rounded.Bookmark else Icons.Rounded.BookmarkBorder,
                            contentDescription = null,
                            tint = if (isSaved) theme.accent else theme.textPrimary,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(Modifier.width(4.dp))
                        Text(if (isSaved) "Saved" else "Save", color = if (isSaved) theme.accent else theme.textPrimary)
                    }
                }
            }
        }

        itemsIndexed(alb.tracks, key = { idx, t -> "alb_${t.id}_$idx" }) { idx, track ->
            Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                TrackRow(
                    track = track,
                    isCurrent = playback.currentTrack?.id == track.id,
                    isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                    isLiked = likedIds.contains(track.id),
                    onClick = { onPlayTracks(alb.tracks, idx, false) },
                    onToggleLike = { onToggleLike(track) },
                    onQueueClick = { onAddToQueue(track) },
                    onStartRadio = { onStartTrackRadio(track) },
                    indexLabel = idx + 1
                )
            }
        }
    }
}

@Composable
fun StationDetailScreen(
    station: StationDetails?,
    isLoading: Boolean,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    onBack: () -> Unit,
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartTrackRadio: (Track) -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current
    if (isLoading && station == null) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator(color = theme.accent)
        }
        return
    }
    val st = station ?: return

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding.calculateBottomPadding() + 20.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        item(key = "st_hdr") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Brush.verticalGradient(listOf(theme.secondary.copy(alpha = 0.20f), Color.Transparent)))
                    .padding(horizontal = 16.dp, vertical = 10.dp)
            ) {
                IconButton(onClick = onBack, modifier = Modifier.size(36.dp)) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = theme.textPrimary)
                }
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ArtworkImage(url = st.image, contentDescription = st.title, cornerRadius = 16.dp, modifier = Modifier.size(96.dp))
                    Spacer(Modifier.width(14.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(st.kind.uppercase(), style = MaterialTheme.typography.labelSmall, color = theme.secondary)
                        Text(st.title, style = MaterialTheme.typography.headlineMedium, color = theme.textPrimary, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Spacer(Modifier.height(4.dp))
                        Text(st.subtitle, style = MaterialTheme.typography.bodySmall, color = theme.textSecondary, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                }
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = { if (st.tracks.isNotEmpty()) onPlayTracks(st.tracks, 0, false) },
                        colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                    ) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Play Station")
                    }
                    OutlinedButton(
                        onClick = { if (st.tracks.isNotEmpty()) onPlayTracks(st.tracks, 0, true) },
                        border = BorderStroke(1.dp, theme.strokeStrong)
                    ) {
                        Icon(Icons.Rounded.Shuffle, contentDescription = null, tint = theme.textPrimary, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("Shuffle", color = theme.textPrimary)
                    }
                }
            }
        }

        itemsIndexed(st.tracks, key = { idx, t -> "st_${t.id}_$idx" }) { idx, track ->
            Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                TrackRow(
                    track = track,
                    isCurrent = playback.currentTrack?.id == track.id,
                    isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                    isLiked = likedIds.contains(track.id),
                    onClick = { onPlayTracks(st.tracks, idx, false) },
                    onToggleLike = { onToggleLike(track) },
                    onQueueClick = { onAddToQueue(track) },
                    onStartRadio = { onStartTrackRadio(track) },
                    indexLabel = idx + 1
                )
            }
        }
    }
}

@Composable
fun PlaylistDetailScreen(
    playlist: Playlist,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    onBack: () -> Unit,
    onPlayTracks: (List<Track>, Int, Boolean) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartTrackRadio: (Track) -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding.calculateBottomPadding() + 20.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        item(key = "pl_hdr") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Brush.verticalGradient(listOf(theme.accent.copy(alpha = 0.22f), Color.Transparent)))
                    .padding(horizontal = 16.dp, vertical = 10.dp)
            ) {
                IconButton(onClick = onBack, modifier = Modifier.size(36.dp)) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = theme.textPrimary)
                }
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ArtworkImage(
                        url = playlist.image.ifBlank { playlist.tracks.firstOrNull { it.image.isNotBlank() }?.image.orEmpty() },
                        contentDescription = playlist.name,
                        cornerRadius = 14.dp,
                        modifier = Modifier.size(96.dp)
                    )
                    Spacer(Modifier.width(14.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(playlist.origin.uppercase(), style = MaterialTheme.typography.labelSmall, color = theme.accent)
                        Text(playlist.name, style = MaterialTheme.typography.headlineMedium, color = theme.textPrimary, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Spacer(Modifier.height(4.dp))
                        Text("${playlist.tracks.size} tracks · ${playlist.owner}", style = MaterialTheme.typography.bodySmall, color = theme.textSecondary)
                    }
                }
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = { if (playlist.tracks.isNotEmpty()) onPlayTracks(playlist.tracks, 0, false) },
                        colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                    ) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Play All")
                    }
                    OutlinedButton(
                        onClick = { if (playlist.tracks.isNotEmpty()) onPlayTracks(playlist.tracks, 0, true) },
                        border = BorderStroke(1.dp, theme.strokeStrong)
                    ) {
                        Icon(Icons.Rounded.Shuffle, contentDescription = null, tint = theme.textPrimary, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("Shuffle", color = theme.textPrimary)
                    }
                }
            }
        }

        itemsIndexed(playlist.tracks, key = { idx, t -> "pl_${t.id}_$idx" }) { idx, track ->
            Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                TrackRow(
                    track = track,
                    isCurrent = playback.currentTrack?.id == track.id,
                    isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                    isLiked = likedIds.contains(track.id),
                    onClick = { onPlayTracks(playlist.tracks, idx, false) },
                    onToggleLike = { onToggleLike(track) },
                    onQueueClick = { onAddToQueue(track) },
                    onStartRadio = { onStartTrackRadio(track) },
                    indexLabel = idx + 1
                )
            }
        }
    }
}

private fun formatFans(fans: Long): String = when {
    fans >= 1_000_000L -> String.format("%.1fM", fans / 1_000_000.0)
    fans >= 1_000L -> String.format("%.1fK", fans / 1_000.0)
    else -> fans.toString()
}
