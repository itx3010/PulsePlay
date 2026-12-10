package com.pulseplay.android.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.HistoryData
import com.pulseplay.android.data.model.LibraryData
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.stats.ListeningStatsData
import com.pulseplay.android.data.stats.ListeningStatsEngine
import com.pulseplay.android.data.stats.StatsRange
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.components.ArtworkImage
import com.pulseplay.android.ui.components.PulseFilterChip
import com.pulseplay.android.ui.components.TrackRow
import com.pulseplay.android.ui.theme.LocalPulseTheme

@Composable
fun LibraryScreen(
    library: LibraryData,
    history: HistoryData,
    listeningStats: ListeningStatsData,
    playback: PlaybackUiState,
    likedIds: Set<String>,
    isImporting: Boolean,
    importStatus: String?,
    onImportSpotifyUrl: (String) -> Unit,
    onImportBulkLinks: (String) -> Unit,
    onImportExportFile: (String, String) -> Unit,
    onPlayTracks: (List<Track>, Int) -> Unit,
    onToggleLike: (Track) -> Unit,
    onAddToQueue: (Track) -> Unit,
    onStartRadio: (Track) -> Unit,
    onOpenPlaylist: (Playlist) -> Unit,
    onDeletePlaylist: (String) -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenWrapped: () -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current
    val context = LocalContext.current
    val coroutineScope = rememberCoroutineScope()

    var activeTab by remember { mutableStateOf("playlists") }
    var spotifyUrlInput by remember { mutableStateOf("") }
    var bulkLinksInput by remember { mutableStateOf("") }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            coroutineScope.launch(Dispatchers.IO) {
                val fileName = runCatching {
                    context.contentResolver.query(uri, null, null, null, null)?.use { c ->
                        val nameIdx = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                        if (c.moveToFirst() && nameIdx >= 0) c.getString(nameIdx) else null
                    }
                }.getOrNull() ?: uri.lastPathSegment ?: "spotify_export.csv"

                val text = runCatching {
                    context.contentResolver.openInputStream(uri)?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }
                }.getOrNull().orEmpty()

                if (text.isNotBlank()) {
                    withContext(Dispatchers.Main) {
                        onImportExportFile(fileName, text)
                    }
                }
            }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        // Header + quick Import CTA
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text("Library", style = MaterialTheme.typography.headlineLarge, color = theme.textPrimary)
            Surface(
                onClick = { activeTab = if (activeTab == "import") "playlists" else "import" },
                color = if (activeTab == "import") theme.accent else theme.accentTint,
                shape = RoundedCornerShape(999.dp)
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        imageVector = Icons.Rounded.PlaylistAdd,
                        contentDescription = null,
                        tint = if (activeTab == "import") theme.accentFg else theme.accent,
                        modifier = Modifier.size(16.dp)
                    )
                    Spacer(Modifier.width(5.dp))
                    Text(
                        text = "Spotify Import",
                        style = MaterialTheme.typography.labelMedium,
                        color = if (activeTab == "import") theme.accentFg else theme.accent
                    )
                }
            }
        }

        // Filter Chips
        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            item { PulseFilterChip("Playlists (${library.playlists.size})", activeTab == "playlists", { activeTab = "playlists" }) }
            item { PulseFilterChip("Liked (${library.likedTracks.size})", activeTab == "liked", { activeTab = "liked" }) }
            item { PulseFilterChip("Albums (${library.savedAlbums.size})", activeTab == "albums", { activeTab = "albums" }) }
            item { PulseFilterChip("Recent (${history.recentTracks.size})", activeTab == "recent", { activeTab = "recent" }) }
            item { PulseFilterChip("Import", activeTab == "import", { activeTab = "import" }) }
        }

        val weekSummary = remember(listeningStats.events) {
            ListeningStatsEngine.computeSummary(listeningStats.events, StatsRange.WEEK)
        }

        Surface(
            onClick = onOpenWrapped,
            color = theme.bgCard,
            border = BorderStroke(1.dp, theme.accent.copy(alpha = 0.40f)),
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 6.dp)
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Surface(
                    color = theme.accentTint,
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.size(40.dp)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.Rounded.BarChart,
                            contentDescription = null,
                            tint = theme.accent,
                            modifier = Modifier.size(22.dp)
                        )
                    }
                }
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Pulse Wrapped",
                        style = MaterialTheme.typography.titleMedium,
                        color = theme.textPrimary
                    )
                    val subtitle = if (weekSummary.totalPlays > 0) {
                        "${ListeningStatsEngine.formatListeningTime(weekSummary.totalSeconds)} this week · ${weekSummary.currentStreakDays}d streak · Share card"
                    } else {
                        "Local listening stats, top artists & share card"
                    }
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                        color = theme.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Icon(
                    imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                    contentDescription = "Open Pulse Wrapped",
                    tint = theme.accent
                )
            }
        }

        if (!importStatus.isNullOrBlank()) {
            Surface(
                color = theme.accentTint,
                border = BorderStroke(1.dp, theme.accent.copy(alpha = 0.4f)),
                shape = RoundedCornerShape(10.dp),
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)
            ) {
                Text(
                    text = importStatus,
                    style = MaterialTheme.typography.bodySmall,
                    color = theme.textPrimary,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
                )
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                top = 8.dp,
                bottom = bottomPadding.calculateBottomPadding() + 20.dp
            ),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            when (activeTab) {
                "import" -> {
                    item(key = "import_url") {
                        Surface(
                            color = theme.bgCard,
                            border = BorderStroke(1.dp, theme.stroke),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)
                        ) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Icon(Icons.Rounded.Link, contentDescription = null, tint = theme.accent, modifier = Modifier.size(18.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Public Spotify Playlist / Album / Track URL", style = MaterialTheme.typography.titleMedium, color = theme.textPrimary)
                                }
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "No Spotify Premium or login required. Paste any public link or spotify: URI.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = theme.textSecondary
                                )
                                Spacer(Modifier.height(10.dp))
                                OutlinedTextField(
                                    value = spotifyUrlInput,
                                    onValueChange = { spotifyUrlInput = it },
                                    placeholder = { Text("https://open.spotify.com/playlist/...", color = theme.textMuted) },
                                    singleLine = true,
                                    shape = RoundedCornerShape(10.dp),
                                    colors = OutlinedTextFieldDefaults.colors(
                                        focusedBorderColor = theme.accent,
                                        unfocusedBorderColor = theme.stroke,
                                        focusedTextColor = theme.textPrimary,
                                        unfocusedTextColor = theme.textPrimary
                                    ),
                                    modifier = Modifier.fillMaxWidth()
                                )
                                Spacer(Modifier.height(10.dp))
                                Button(
                                    onClick = {
                                        if (spotifyUrlInput.isNotBlank()) {
                                            onImportSpotifyUrl(spotifyUrlInput)
                                            spotifyUrlInput = ""
                                        }
                                    },
                                    enabled = !isImporting && spotifyUrlInput.isNotBlank(),
                                    colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                                ) {
                                    if (isImporting) {
                                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = theme.accentFg)
                                        Spacer(Modifier.width(8.dp))
                                    }
                                    Text("Import Public Link")
                                }
                            }
                        }
                    }

                    item(key = "import_file") {
                        Surface(
                            color = theme.bgCard,
                            border = BorderStroke(1.dp, theme.stroke),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)
                        ) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Icon(Icons.Rounded.FileUpload, contentDescription = null, tint = theme.secondary, modifier = Modifier.size(18.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Exportify .CSV or Spotify GDPR .JSON", style = MaterialTheme.typography.titleMedium, color = theme.textPrimary)
                                }
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "Pick Playlist1.json, YourLibrary.json, or any Exportify CSV from your phone storage.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = theme.textSecondary
                                )
                                Spacer(Modifier.height(10.dp))
                                OutlinedButton(
                                    onClick = {
                                        filePicker.launch(arrayOf("text/*", "application/json", "application/octet-stream", "*/*"))
                                    },
                                    enabled = !isImporting,
                                    border = BorderStroke(1.dp, theme.strokeStrong)
                                ) {
                                    Icon(Icons.Rounded.FileUpload, contentDescription = null, tint = theme.textPrimary, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Choose .csv or .json File", color = theme.textPrimary)
                                }
                            }
                        }
                    }

                    item(key = "import_bulk") {
                        Surface(
                            color = theme.bgCard,
                            border = BorderStroke(1.dp, theme.stroke),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)
                        ) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Text("Bulk Paste Spotify Track Links", style = MaterialTheme.typography.titleMedium, color = theme.textPrimary)
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "Paste up to 500 copied Spotify track URLs or URIs to import straight into Liked Songs.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = theme.textSecondary
                                )
                                Spacer(Modifier.height(10.dp))
                                OutlinedTextField(
                                    value = bulkLinksInput,
                                    onValueChange = { bulkLinksInput = it },
                                    placeholder = { Text("Paste track links here...", color = theme.textMuted) },
                                    minLines = 3,
                                    maxLines = 5,
                                    shape = RoundedCornerShape(10.dp),
                                    colors = OutlinedTextFieldDefaults.colors(
                                        focusedBorderColor = theme.accent,
                                        unfocusedBorderColor = theme.stroke,
                                        focusedTextColor = theme.textPrimary,
                                        unfocusedTextColor = theme.textPrimary
                                    ),
                                    modifier = Modifier.fillMaxWidth()
                                )
                                Spacer(Modifier.height(10.dp))
                                Button(
                                    onClick = {
                                        if (bulkLinksInput.isNotBlank()) {
                                            onImportBulkLinks(bulkLinksInput)
                                            bulkLinksInput = ""
                                        }
                                    },
                                    enabled = !isImporting && bulkLinksInput.isNotBlank(),
                                    colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                                ) {
                                    Text("Import Tracks to Liked Songs")
                                }
                            }
                        }
                    }
                }

                "playlists" -> {
                    if (library.playlists.isEmpty()) {
                        item(key = "empty_pl") {
                            Surface(
                                color = theme.bgCard,
                                border = BorderStroke(1.dp, theme.stroke),
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)
                            ) {
                                Column(modifier = Modifier.padding(18.dp)) {
                                    Text("No playlists yet", style = MaterialTheme.typography.titleLarge, color = theme.textPrimary)
                                    Spacer(Modifier.height(4.dp))
                                    Text(
                                        "Import any public Spotify playlist URL, Exportify CSV, or GDPR JSON in seconds — no Premium required.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = theme.textSecondary
                                    )
                                    Spacer(Modifier.height(12.dp))
                                    Button(
                                        onClick = { activeTab = "import" },
                                        colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                                    ) {
                                        Text("Open Spotify Import")
                                    }
                                }
                            }
                        }
                    } else {
                        items(library.playlists, key = { it.id }) { pl ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(theme.bgCard)
                                    .border(1.dp, theme.stroke, RoundedCornerShape(12.dp))
                                    .clickable { onOpenPlaylist(pl) }
                                    .padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                ArtworkImage(
                                    url = pl.image.ifBlank { pl.tracks.firstOrNull { it.image.isNotBlank() }?.image.orEmpty() },
                                    contentDescription = pl.name,
                                    cornerRadius = 10.dp,
                                    modifier = Modifier.size(54.dp)
                                )
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(pl.name, style = MaterialTheme.typography.titleMedium, color = theme.textPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text("${pl.tracks.size} tracks · ${pl.owner}", style = MaterialTheme.typography.bodySmall, color = theme.textSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                                IconButton(onClick = { if (pl.tracks.isNotEmpty()) onPlayTracks(pl.tracks, 0) }) {
                                    Icon(Icons.Rounded.PlayArrow, contentDescription = "Play playlist", tint = theme.accent)
                                }
                                IconButton(onClick = { onDeletePlaylist(pl.id) }) {
                                    Icon(Icons.Rounded.DeleteOutline, contentDescription = "Delete playlist", tint = theme.textMuted)
                                }
                            }
                        }
                    }
                }

                "liked" -> {
                    if (library.likedTracks.isEmpty()) {
                        item(key = "empty_liked") {
                            Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                                Text("Tap the heart on any track to save it here.", style = MaterialTheme.typography.bodyMedium, color = theme.textMuted)
                            }
                        }
                    } else {
                        item(key = "play_liked") {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text("${library.likedTracks.size} Liked Songs", style = MaterialTheme.typography.titleMedium, color = theme.textSecondary)
                                Button(
                                    onClick = { onPlayTracks(library.likedTracks, 0) },
                                    colors = ButtonDefaults.buttonColors(containerColor = theme.accent, contentColor = theme.accentFg)
                                ) {
                                    Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                                    Spacer(Modifier.width(4.dp))
                                    Text("Play all")
                                }
                            }
                        }
                        itemsIndexed(library.likedTracks, key = { idx, t -> "lk_${t.id}_$idx" }) { idx, track ->
                            Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                                TrackRow(
                                    track = track,
                                    isCurrent = playback.currentTrack?.id == track.id,
                                    isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                                    isLiked = true,
                                    onClick = { onPlayTracks(library.likedTracks, idx) },
                                    onToggleLike = { onToggleLike(track) },
                                    onQueueClick = { onAddToQueue(track) },
                                    onStartRadio = { onStartRadio(track) }
                                )
                            }
                        }
                    }
                }

                "albums" -> {
                    if (library.savedAlbums.isEmpty()) {
                        item(key = "empty_albums") {
                            Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                                Text("Save albums from any album page to keep them here.", style = MaterialTheme.typography.bodyMedium, color = theme.textMuted)
                            }
                        }
                    } else {
                        items(library.savedAlbums, key = { it.id }) { alb ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(theme.bgCard)
                                    .border(1.dp, theme.stroke, RoundedCornerShape(12.dp))
                                    .clickable { onOpenAlbum(alb.id) }
                                    .padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                ArtworkImage(url = alb.image, contentDescription = alb.name, cornerRadius = 8.dp, modifier = Modifier.size(52.dp))
                                Spacer(Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(alb.name, style = MaterialTheme.typography.titleMedium, color = theme.textPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text("${alb.artist} · ${alb.tracks.size} tracks", style = MaterialTheme.typography.bodySmall, color = theme.textSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                            }
                        }
                    }
                }

                "recent" -> {
                    val tracks = history.recentTracks.map { it.toTrack() }
                    if (tracks.isEmpty()) {
                        item(key = "empty_recent") {
                            Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                                Text("Tracks you play will appear here.", style = MaterialTheme.typography.bodyMedium, color = theme.textMuted)
                            }
                        }
                    } else {
                        itemsIndexed(tracks, key = { idx, t -> "rec_${t.id}_$idx" }) { idx, track ->
                            Box(modifier = Modifier.padding(horizontal = 6.dp)) {
                                TrackRow(
                                    track = track,
                                    isCurrent = playback.currentTrack?.id == track.id,
                                    isPlaying = playback.isPlaying && playback.currentTrack?.id == track.id,
                                    isLiked = likedIds.contains(track.id),
                                    onClick = { onPlayTracks(tracks, idx) },
                                    onToggleLike = { onToggleLike(track) },
                                    onQueueClick = { onAddToQueue(track) },
                                    onStartRadio = { onStartRadio(track) }
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
