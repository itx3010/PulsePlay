import SwiftUI
import UniformTypeIdentifiers

enum LibrarySegment: String, CaseIterable, Identifiable {
    case playlists = "Playlists"
    case liked = "Liked"
    case albums = "Albums"
    case recent = "Recent"

    var id: String { rawValue }
}

struct LibraryView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    @State private var segment: LibrarySegment = .playlists
    @State private var showUrlSheet: Bool = false
    @State private var showBulkSheet: Bool = false
    @State private var showFileImporter: Bool = false

    @State private var spotifyUrlInput: String = ""
    @State private var bulkLinksInput: String = ""
    @State private var bulkPlaylistName: String = ""
    @State private var bulkSaveAsLiked: Bool = false

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 20) {
                headerSection(theme: theme)
                importActionStrip(theme: theme)
                segmentPicker(theme: theme)

                switch segment {
                case .playlists:
                    playlistsSection(theme: theme)
                case .liked:
                    likedTracksSection(theme: theme)
                case .albums:
                    savedAlbumsSection(theme: theme)
                case .recent:
                    recentTracksSection(theme: theme)
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .sheet(isPresented: $showUrlSheet) {
            spotifyUrlSheet(theme: theme)
                .presentationDetents([.medium])
                .presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $showBulkSheet) {
            bulkLinksSheet(theme: theme)
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
        }
        .fileImporter(
            isPresented: $showFileImporter,
            allowedContentTypes: [.commaSeparatedText, .json, .plainText],
            allowsMultipleSelection: false
        ) { result in
            switch result {
            case .success(let urls):
                if let first = urls.first {
                    vm.importExportFile(url: first)
                }
            case .failure(let err):
                vm.showToast(err.localizedDescription, isError: true)
            }
        }
    }

    private func headerSection(theme: PulseThemeSpec) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text("Your Library")
                    .font(.system(size: 26, weight: .bold))
                    .tracking(-0.5)
                    .foregroundStyle(theme.textPrimary)
                Text("\(store.library.playlists.count) playlists · \(store.library.likedTracks.count) liked")
                    .font(.system(size: 12, weight: .medium).monospacedDigit())
                    .foregroundStyle(theme.textMuted)
            }
            Spacer()
        }
    }

    private func importActionStrip(theme: PulseThemeSpec) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Label("Import from Spotify (No Premium Needed)", systemImage: "square.and.arrow.down")
                    .font(.system(size: 13, weight: .bold))
                    .foregroundStyle(theme.textPrimary)
                Spacer()
                if vm.isImporting {
                    ProgressView().scaleEffect(0.8).tint(theme.accent)
                }
            }

            HStack(spacing: 8) {
                importPill(icon: "link", title: "Public URL", theme: theme) {
                    showUrlSheet = true
                }
                importPill(icon: "doc.on.clipboard", title: "Bulk Links", theme: theme) {
                    showBulkSheet = true
                }
                importPill(icon: "doc.text", title: "CSV / JSON", theme: theme) {
                    showFileImporter = true
                }
            }
        }
        .padding(14)
        .background(theme.bgPanel)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(theme.stroke, lineWidth: 1)
        )
    }

    private func importPill(icon: String, title: String, theme: PulseThemeSpec, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: 6) {
                Image(systemName: icon)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(theme.accent)
                Text(title)
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(theme.textPrimary)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 10)
            .background(theme.bgElevated)
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .stroke(theme.stroke, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .disabled(vm.isImporting)
    }

    private func segmentPicker(theme: PulseThemeSpec) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(LibrarySegment.allCases) { item in
                    PulseFilterChip(
                        title: item.rawValue,
                        isSelected: segment == item,
                        theme: theme
                    ) {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            segment = item
                        }
                    }
                }
            }
        }
    }

    private func playlistsSection(theme: PulseThemeSpec) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Button {
                vm.navigate(.likedSongs)
            } label: {
                HStack(spacing: 12) {
                    ZStack {
                        LinearGradient(
                            colors: [theme.accent, theme.secondary],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                        Image(systemName: "heart.fill")
                            .font(.system(size: 20, weight: .bold))
                            .foregroundStyle(Color.white)
                    }
                    .frame(width: 56, height: 56)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))

                    VStack(alignment: .leading, spacing: 3) {
                        Text("Liked Songs")
                            .font(.system(size: 16, weight: .bold))
                            .foregroundStyle(theme.textPrimary)
                        Text("\(store.library.likedTracks.count) tracks")
                            .font(.system(size: 12).monospacedDigit())
                            .foregroundStyle(theme.textSecondary)
                    }
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(theme.textMuted)
                }
                .padding(10)
                .background(theme.bgCard)
                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .stroke(theme.stroke, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)

            if store.library.playlists.isEmpty {
                PulseEmptyState(
                    icon: "music.note.list",
                    title: "No Imported Playlists Yet",
                    message: "Paste a public Spotify playlist link, bulk track links, or import an Exportify CSV / GDPR JSON file above.",
                    actionTitle: "Import Spotify URL",
                    theme: theme
                ) {
                    showUrlSheet = true
                }
            } else {
                ForEach(store.library.playlists) { pl in
                    HStack(spacing: 12) {
                        ArtworkImage(urlString: pl.image, cornerRadius: 10, fallbackIcon: "music.note.list", theme: theme)
                            .frame(width: 56, height: 56)

                        VStack(alignment: .leading, spacing: 3) {
                            Text(pl.name)
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundStyle(theme.textPrimary)
                                .lineLimit(1)
                            Text("\(pl.tracks.count) tracks · \(pl.owner)")
                                .font(.system(size: 12).monospacedDigit())
                                .foregroundStyle(theme.textSecondary)
                                .lineLimit(1)
                        }

                        Spacer()

                        Menu {
                            Button {
                                playback.playTrackList(pl.tracks, startIndex: 0)
                            } label: {
                                Label("Play All", systemImage: "play.fill")
                            }
                            Button(role: .destructive) {
                                vm.deletePlaylist(id: pl.id)
                            } label: {
                                Label("Delete Playlist", systemImage: "trash")
                            }
                        } label: {
                            Image(systemName: "ellipsis")
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundStyle(theme.textMuted)
                                .frame(width: 32, height: 32)
                        }
                    }
                    .padding(10)
                    .background(theme.bgCard)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )
                    .contentShape(Rectangle())
                    .onTapGesture {
                        vm.navigate(.playlist(id: pl.id))
                    }
                }
            }
        }
    }

    private func likedTracksSection(theme: PulseThemeSpec) -> some View {
        let tracks = store.library.likedTracks
        return Group {
            if tracks.isEmpty {
                PulseEmptyState(
                    icon: "heart",
                    title: "No Liked Songs",
                    message: "Tap the heart on any track to save it here for instant playback.",
                    theme: theme
                )
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    PulseSectionHeader(title: "Liked Songs", actionTitle: "Play all", theme: theme) {
                        playback.playTrackList(tracks, startIndex: 0)
                    }
                    VStack(spacing: 2) {
                        ForEach(Array(tracks.enumerated()), id: \.offset) { _, track in
                            TrackRow(
                                track: track,
                                isCurrent: playback.currentTrack?.id == track.id,
                                isPlaying: playback.isPlaying && playback.currentTrack?.id == track.id,
                                isLiked: true,
                                theme: theme,
                                onTap: { vm.playTrack(track, in: tracks) },
                                onToggleLike: { vm.toggleLike(track) },
                                onAddToQueue: { vm.addToQueue(track) },
                                onOpenArtist: { vm.navigate(.artist(id: track.artistId, name: track.artist)) }
                            )
                        }
                    }
                    .padding(6)
                    .background(theme.bgPanel)
                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )
                }
            }
        }
    }

    private func savedAlbumsSection(theme: PulseThemeSpec) -> some View {
        let albums = store.library.savedAlbums
        let cols = [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)]
        return Group {
            if albums.isEmpty {
                PulseEmptyState(
                    icon: "opticaldisc",
                    title: "No Saved Albums",
                    message: "Open any album and tap Save to keep it in your library.",
                    theme: theme
                )
            } else {
                LazyVGrid(columns: cols, spacing: 14) {
                    ForEach(albums) { album in
                        Button {
                            vm.navigate(.album(id: album.id, title: album.name))
                        } label: {
                            VStack(alignment: .leading, spacing: 7) {
                                ArtworkImage(urlString: album.image, cornerRadius: 12, fallbackIcon: "opticaldisc", theme: theme)
                                    .aspectRatio(1, contentMode: .fit)
                                Text(album.name)
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(theme.textPrimary)
                                    .lineLimit(1)
                                Text(album.artist)
                                    .font(.system(size: 12))
                                    .foregroundStyle(theme.textSecondary)
                                    .lineLimit(1)
                            }
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
    }

    private func recentTracksSection(theme: PulseThemeSpec) -> some View {
        let tracks = store.history.recentTracks.map { $0.toTrack() }
        return Group {
            if tracks.isEmpty {
                PulseEmptyState(
                    icon: "clock",
                    title: "No Listening History",
                    message: "Tracks you play will appear here automatically.",
                    theme: theme
                )
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    PulseSectionHeader(title: "Recently Played", actionTitle: "Play all", theme: theme) {
                        playback.playTrackList(tracks, startIndex: 0)
                    }
                    VStack(spacing: 2) {
                        ForEach(Array(tracks.enumerated()), id: \.offset) { _, track in
                            TrackRow(
                                track: track,
                                isCurrent: playback.currentTrack?.id == track.id,
                                isPlaying: playback.isPlaying && playback.currentTrack?.id == track.id,
                                isLiked: vm.isLiked(track),
                                theme: theme,
                                onTap: { vm.playTrack(track, in: tracks) },
                                onToggleLike: { vm.toggleLike(track) },
                                onAddToQueue: { vm.addToQueue(track) },
                                onOpenArtist: { vm.navigate(.artist(id: track.artistId, name: track.artist)) }
                            )
                        }
                    }
                    .padding(6)
                    .background(theme.bgPanel)
                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )
                }
            }
        }
    }

    // MARK: - Importer Sheets

    private func spotifyUrlSheet(theme: PulseThemeSpec) -> some View {
        NavigationStack {
            ZStack {
                theme.bgOuter.ignoresSafeArea()
                VStack(alignment: .leading, spacing: 16) {
                    Text("Paste any public Spotify playlist, album, or track URL (or spotify: URI).")
                        .font(.system(size: 13))
                        .foregroundStyle(theme.textSecondary)

                    TextField("https://open.spotify.com/playlist/...", text: $spotifyUrlInput)
                        .font(.system(size: 14))
                        .foregroundStyle(theme.textPrimary)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .padding(12)
                        .background(theme.bgElevated)
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .stroke(theme.stroke, lineWidth: 1)
                        )

                    Button {
                        let url = spotifyUrlInput
                        Task {
                            let ok = await vm.importSpotifyPublicUrl(url)
                            if ok {
                                spotifyUrlInput = ""
                                showUrlSheet = false
                            }
                        }
                    } label: {
                        HStack {
                            if vm.isImporting {
                                ProgressView().tint(theme.accentFg)
                            }
                            Text(vm.isImporting ? "Importing..." : "Import Playlist")
                                .font(.system(size: 15, weight: .bold))
                        }
                        .foregroundStyle(theme.accentFg)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 13)
                        .background(theme.accent)
                        .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .disabled(vm.isImporting || spotifyUrlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                    Spacer()
                }
                .padding(20)
            }
            .navigationTitle("Import Spotify URL")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Cancel") { showUrlSheet = false }
                        .foregroundStyle(theme.textSecondary)
                }
            }
        }
    }

    private func bulkLinksSheet(theme: PulseThemeSpec) -> some View {
        let detectedCount = SpotifyImporter.extractBulkTrackIds(bulkLinksInput).count
        return NavigationStack {
            ZStack {
                theme.bgOuter.ignoresSafeArea()
                VStack(alignment: .leading, spacing: 14) {
                    Text("Copy tracks from Spotify (up to 500 track URLs or URIs) and paste them below.")
                        .font(.system(size: 13))
                        .foregroundStyle(theme.textSecondary)

                    Toggle("Add directly to Liked Songs", isOn: $bulkSaveAsLiked)
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(theme.textPrimary)
                        .tint(theme.accent)

                    if !bulkSaveAsLiked {
                        TextField("Playlist name (optional)", text: $bulkPlaylistName)
                            .font(.system(size: 14))
                            .foregroundStyle(theme.textPrimary)
                            .padding(12)
                            .background(theme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }

                    TextEditor(text: $bulkLinksInput)
                        .font(.system(size: 13))
                        .foregroundStyle(theme.textPrimary)
                        .scrollContentBackground(.hidden)
                        .padding(10)
                        .frame(minHeight: 160)
                        .background(theme.bgElevated)
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .stroke(theme.stroke, lineWidth: 1)
                        )

                    HStack {
                        Text("\(detectedCount) Spotify track link(s) detected")
                            .font(.system(size: 12, weight: .medium).monospacedDigit())
                            .foregroundStyle(detectedCount > 0 ? theme.accent : theme.textMuted)
                        Spacer()
                    }

                    Button {
                        let raw = bulkLinksInput
                        let name = bulkPlaylistName
                        let asLiked = bulkSaveAsLiked
                        Task {
                            let ok = await vm.importBulkTrackLinks(raw, playlistName: name, saveAsLiked: asLiked)
                            if ok {
                                bulkLinksInput = ""
                                bulkPlaylistName = ""
                                showBulkSheet = false
                            }
                        }
                    } label: {
                        HStack {
                            if vm.isImporting {
                                ProgressView().tint(theme.accentFg)
                            }
                            Text(vm.isImporting ? "Importing Tracks..." : "Import \(detectedCount) Track(s)")
                                .font(.system(size: 15, weight: .bold))
                        }
                        .foregroundStyle(theme.accentFg)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 13)
                        .background(detectedCount > 0 ? theme.accent : theme.bgHover)
                        .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .disabled(vm.isImporting || detectedCount == 0)

                    Spacer()
                }
                .padding(20)
            }
            .navigationTitle("Bulk Spotify Links")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Cancel") { showBulkSheet = false }
                        .foregroundStyle(theme.textSecondary)
                }
            }
        }
    }
}
