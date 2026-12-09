import SwiftUI

// MARK: - Artist Detail View (Top Tracks, Albums, Fans Also Like)

struct ArtistDetailView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    let artistId: String
    let artistName: String

    @State private var profile: ArtistProfile? = nil
    @State private var isLoading: Bool = true

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 22) {
                if isLoading {
                    ProgressView()
                        .tint(theme.accent)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 80)
                } else if let profile {
                    artistHero(profile: profile, theme: theme)

                    if !profile.topTracks.isEmpty {
                        VStack(alignment: .leading, spacing: 10) {
                            PulseSectionHeader(title: "Popular Tracks", theme: theme)
                            VStack(spacing: 2) {
                                ForEach(Array(profile.topTracks.enumerated()), id: \.element.id) { idx, track in
                                    TrackRow(
                                        track: track,
                                        indexNumber: idx + 1,
                                        isCurrent: playback.currentTrack?.id == track.id,
                                        isPlaying: playback.isPlaying && playback.currentTrack?.id == track.id,
                                        isLiked: vm.isLiked(track),
                                        theme: theme,
                                        onTap: { vm.playTrack(track, in: profile.topTracks) },
                                        onToggleLike: { vm.toggleLike(track) },
                                        onAddToQueue: { vm.addToQueue(track) }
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

                    if !profile.albums.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Discography", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 12) {
                                    ForEach(profile.albums) { album in
                                        AlbumSquareCard(album: album, theme: theme) {
                                            vm.navigate(.album(id: album.id, title: album.title))
                                        }
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .padding(.horizontal, -16)
                        }
                    }

                    if !profile.relatedArtists.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Fans Also Like", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 14) {
                                    ForEach(profile.relatedArtists) { rel in
                                        ArtistAvatarCard(artist: rel, theme: theme) {
                                            vm.navigate(.artist(id: rel.id, name: rel.name))
                                        }
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .padding(.horizontal, -16)
                        }
                    }
                } else {
                    PulseEmptyState(
                        icon: "person.slash",
                        title: "Artist Not Found",
                        message: "Could not load catalog details for \(artistName).",
                        theme: theme
                    )
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .navigationBarTitleDisplayMode(.inline)
        .task(id: "\(artistId)-\(artistName)") {
            isLoading = true
            profile = await vm.catalog.getArtistProfile(
                artistId: artistId.isEmpty ? nil : artistId,
                artistName: artistName
            )
            isLoading = false
        }
    }

    private func artistHero(profile: ArtistProfile, theme: PulseThemeSpec) -> some View {
        let followed = vm.isFavoriteArtist(profile.name)
        return VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 16) {
                ArtworkImage(urlString: profile.image, cornerRadius: 50, fallbackIcon: "person.fill", theme: theme)
                    .frame(width: 96, height: 96)
                    .clipShape(Circle())
                    .overlay(Circle().stroke(theme.strokeStrong, lineWidth: 1.5))

                VStack(alignment: .leading, spacing: 5) {
                    Text(profile.name)
                        .font(.system(size: 24, weight: .bold))
                        .tracking(-0.4)
                        .foregroundStyle(theme.textPrimary)
                        .lineLimit(2)

                    if profile.fans > 0 {
                        Text("\(formatCompactNumber(profile.fans)) fans · \(profile.albumCount) releases")
                            .font(.system(size: 13).monospacedDigit())
                            .foregroundStyle(theme.textSecondary)
                    }
                }
                Spacer(minLength: 0)
            }

            HStack(spacing: 10) {
                if !profile.topTracks.isEmpty {
                    Button {
                        playback.playTrackList(profile.topTracks, startIndex: 0)
                    } label: {
                        Label("Play", systemImage: "play.fill")
                            .font(.system(size: 14, weight: .bold))
                            .foregroundStyle(theme.accentFg)
                            .padding(.horizontal, 20)
                            .padding(.vertical, 10)
                            .background(theme.accent)
                            .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }

                if !profile.id.isEmpty {
                    Button {
                        vm.navigate(.station(artistId: profile.id, kind: "radio", title: "\(profile.name) Radio"))
                    } label: {
                        Label("Radio", systemImage: "dot.radiowaves.left.and.right")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(theme.textPrimary)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 10)
                            .background(theme.bgElevated)
                            .clipShape(Capsule())
                            .overlay(Capsule().stroke(theme.stroke, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }

                Button {
                    vm.toggleFavoriteArtist(profile.name)
                } label: {
                    Label(followed ? "Following" : "Follow", systemImage: followed ? "checkmark" : "plus")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(followed ? theme.accent : theme.textSecondary)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)
                        .background(followed ? theme.accentTint : theme.bgElevated)
                        .clipShape(Capsule())
                        .overlay(Capsule().stroke(followed ? theme.accent.opacity(0.4) : theme.stroke, lineWidth: 1))
                }
                .buttonStyle(.plain)
            }
        }
        .padding(16)
        .background(theme.bgPanel)
        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .stroke(theme.stroke, lineWidth: 1)
        )
    }
}

// MARK: - Album Detail View

struct AlbumDetailView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    let albumId: String
    let fallbackTitle: String

    @State private var details: AlbumDetails? = nil
    @State private var isLoading: Bool = true

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 18) {
                if isLoading {
                    ProgressView().tint(theme.accent).frame(maxWidth: .infinity).padding(.vertical, 80)
                } else if let album = details {
                    let saved = vm.isAlbumSaved(album.id)

                    VStack(alignment: .leading, spacing: 14) {
                        HStack(spacing: 16) {
                            ArtworkImage(urlString: album.image, cornerRadius: 14, fallbackIcon: "opticaldisc", theme: theme)
                                .frame(width: 112, height: 112)
                                .overlay(
                                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                                        .stroke(theme.strokeStrong, lineWidth: 1)
                                )

                            VStack(alignment: .leading, spacing: 5) {
                                Text("ALBUM")
                                    .font(.system(size: 10, weight: .bold))
                                    .tracking(1.1)
                                    .foregroundStyle(theme.accent)
                                Text(album.title)
                                    .font(.system(size: 20, weight: .bold))
                                    .foregroundStyle(theme.textPrimary)
                                    .lineLimit(2)

                                Button {
                                    vm.navigate(.artist(id: album.artistId, name: album.artist))
                                } label: {
                                    Text(album.artist)
                                        .font(.system(size: 14, weight: .semibold))
                                        .foregroundStyle(theme.textSecondary)
                                }
                                .buttonStyle(.plain)

                                Text("\(album.releaseDate) · \(album.tracks.count) tracks")
                                    .font(.system(size: 12).monospacedDigit())
                                    .foregroundStyle(theme.textMuted)
                            }
                            Spacer(minLength: 0)
                        }

                        HStack(spacing: 10) {
                            Button {
                                playback.playTrackList(album.tracks, startIndex: 0)
                            } label: {
                                Label("Play", systemImage: "play.fill")
                                    .font(.system(size: 14, weight: .bold))
                                    .foregroundStyle(theme.accentFg)
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 10)
                                    .background(theme.accent)
                                    .clipShape(Capsule())
                            }
                            .buttonStyle(.plain)
                            .disabled(album.tracks.isEmpty)

                            Button {
                                playback.playTrackList(album.tracks, startIndex: 0, shuffle: true)
                            } label: {
                                Label("Shuffle", systemImage: "shuffle")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(theme.textPrimary)
                                    .padding(.horizontal, 16)
                                    .padding(.vertical, 10)
                                    .background(theme.bgElevated)
                                    .clipShape(Capsule())
                                    .overlay(Capsule().stroke(theme.stroke, lineWidth: 1))
                            }
                            .buttonStyle(.plain)

                            Button {
                                vm.toggleSaveAlbum(album)
                            } label: {
                                Label(saved ? "Saved" : "Save", systemImage: saved ? "bookmark.fill" : "bookmark")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(saved ? theme.accent : theme.textSecondary)
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 10)
                                    .background(saved ? theme.accentTint : theme.bgElevated)
                                    .clipShape(Capsule())
                                    .overlay(Capsule().stroke(theme.stroke, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(16)
                    .background(theme.bgPanel)
                    .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )

                    VStack(spacing: 2) {
                        ForEach(Array(album.tracks.enumerated()), id: \.element.id) { idx, track in
                            TrackRow(
                                track: track,
                                indexNumber: idx + 1,
                                isCurrent: playback.currentTrack?.id == track.id,
                                isPlaying: playback.isPlaying && playback.currentTrack?.id == track.id,
                                isLiked: vm.isLiked(track),
                                theme: theme,
                                onTap: { vm.playTrack(track, in: album.tracks) },
                                onToggleLike: { vm.toggleLike(track) },
                                onAddToQueue: { vm.addToQueue(track) }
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
                } else {
                    PulseEmptyState(
                        icon: "opticaldisc",
                        title: "Album Unavailable",
                        message: "Could not load tracks for \(fallbackTitle).",
                        theme: theme
                    )
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .navigationBarTitleDisplayMode(.inline)
        .task(id: albumId) {
            isLoading = true
            details = await vm.catalog.getAlbumDetails(albumId: albumId)
            isLoading = false
        }
    }
}

// MARK: - Mix / Radio Station Detail View

struct StationDetailView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    let artistId: String
    let kind: String
    let fallbackTitle: String

    @State private var station: StationDetails? = nil
    @State private var isLoading: Bool = true

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 18) {
                if isLoading {
                    ProgressView().tint(theme.accent).frame(maxWidth: .infinity).padding(.vertical, 80)
                } else if let station {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack(spacing: 16) {
                            ArtworkImage(urlString: station.image, cornerRadius: 16, fallbackIcon: "dot.radiowaves.left.and.right", theme: theme)
                                .frame(width: 100, height: 100)

                            VStack(alignment: .leading, spacing: 5) {
                                Text(station.kind == "mix" ? "PERSONALIZED MIX" : "ARTIST RADIO")
                                    .font(.system(size: 10, weight: .bold))
                                    .tracking(1.1)
                                    .foregroundStyle(theme.accent)
                                Text(station.title)
                                    .font(.system(size: 21, weight: .bold))
                                    .foregroundStyle(theme.textPrimary)
                                    .lineLimit(2)
                                Text(station.subtitle)
                                    .font(.system(size: 13))
                                    .foregroundStyle(theme.textSecondary)
                                    .lineLimit(2)
                            }
                            Spacer(minLength: 0)
                        }

                        HStack(spacing: 10) {
                            Button {
                                playback.playTrackList(station.tracks, startIndex: 0)
                            } label: {
                                Label("Play Station", systemImage: "play.fill")
                                    .font(.system(size: 14, weight: .bold))
                                    .foregroundStyle(theme.accentFg)
                                    .padding(.horizontal, 22)
                                    .padding(.vertical, 10)
                                    .background(theme.accent)
                                    .clipShape(Capsule())
                            }
                            .buttonStyle(.plain)
                            .disabled(station.tracks.isEmpty)

                            Button {
                                playback.playTrackList(station.tracks, startIndex: 0, shuffle: true)
                            } label: {
                                Label("Shuffle", systemImage: "shuffle")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(theme.textPrimary)
                                    .padding(.horizontal, 16)
                                    .padding(.vertical, 10)
                                    .background(theme.bgElevated)
                                    .clipShape(Capsule())
                                    .overlay(Capsule().stroke(theme.stroke, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(16)
                    .background(theme.bgPanel)
                    .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )

                    VStack(spacing: 2) {
                        ForEach(Array(station.tracks.enumerated()), id: \.element.id) { idx, track in
                            TrackRow(
                                track: track,
                                indexNumber: idx + 1,
                                isCurrent: playback.currentTrack?.id == track.id,
                                isPlaying: playback.isPlaying && playback.currentTrack?.id == track.id,
                                isLiked: vm.isLiked(track),
                                theme: theme,
                                onTap: { vm.playTrack(track, in: station.tracks) },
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
                } else {
                    PulseEmptyState(
                        icon: "dot.radiowaves.left.and.right",
                        title: "Station Unavailable",
                        message: "Could not load tracks for \(fallbackTitle).",
                        theme: theme
                    )
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .navigationBarTitleDisplayMode(.inline)
        .task(id: "\(artistId)-\(kind)") {
            isLoading = true
            station = await vm.catalog.getArtistRadio(artistId: artistId, kind: kind)
            isLoading = false
        }
    }
}

// MARK: - Playlist / Liked / Recently Played Collection View

struct PlaylistDetailView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    let title: String
    let subtitle: String
    let image: String
    let tracks: [Track]
    var playlistIdToDelete: String? = nil

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 18) {
                VStack(alignment: .leading, spacing: 14) {
                    HStack(spacing: 16) {
                        ArtworkImage(urlString: image, cornerRadius: 14, fallbackIcon: "music.note.list", theme: theme)
                            .frame(width: 96, height: 96)

                        VStack(alignment: .leading, spacing: 5) {
                            Text(title)
                                .font(.system(size: 22, weight: .bold))
                                .foregroundStyle(theme.textPrimary)
                                .lineLimit(2)
                            Text(subtitle)
                                .font(.system(size: 13))
                                .foregroundStyle(theme.textSecondary)
                                .lineLimit(2)
                            Text("\(tracks.count) tracks")
                                .font(.system(size: 12, weight: .medium).monospacedDigit())
                                .foregroundStyle(theme.textMuted)
                        }
                        Spacer(minLength: 0)
                    }

                    HStack(spacing: 10) {
                        Button {
                            playback.playTrackList(tracks, startIndex: 0)
                        } label: {
                            Label("Play", systemImage: "play.fill")
                                .font(.system(size: 14, weight: .bold))
                                .foregroundStyle(theme.accentFg)
                                .padding(.horizontal, 22)
                                .padding(.vertical, 10)
                                .background(theme.accent)
                                .clipShape(Capsule())
                        }
                        .buttonStyle(.plain)
                        .disabled(tracks.isEmpty)

                        Button {
                            playback.playTrackList(tracks, startIndex: 0, shuffle: true)
                        } label: {
                            Label("Shuffle", systemImage: "shuffle")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(theme.textPrimary)
                                .padding(.horizontal, 16)
                                .padding(.vertical, 10)
                                .background(theme.bgElevated)
                                .clipShape(Capsule())
                                .overlay(Capsule().stroke(theme.stroke, lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                        .disabled(tracks.isEmpty)

                        if let deleteId = playlistIdToDelete {
                            Spacer()
                            Button(role: .destructive) {
                                vm.deletePlaylist(id: deleteId)
                                dismiss()
                            } label: {
                                Image(systemName: "trash")
                                    .font(.system(size: 15, weight: .semibold))
                                    .foregroundStyle(theme.danger)
                                    .frame(width: 38, height: 38)
                                    .background(theme.bgElevated)
                                    .clipShape(Circle())
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Delete playlist")
                        }
                    }
                }
                .padding(16)
                .background(theme.bgPanel)
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .stroke(theme.stroke, lineWidth: 1)
                )

                if tracks.isEmpty {
                    PulseEmptyState(
                        icon: "music.note",
                        title: "No Tracks",
                        message: "This list doesn't have any tracks yet.",
                        theme: theme
                    )
                } else {
                    VStack(spacing: 2) {
                        ForEach(Array(tracks.enumerated()), id: \.element.id) { idx, track in
                            TrackRow(
                                track: track,
                                indexNumber: idx + 1,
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
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .navigationBarTitleDisplayMode(.inline)
    }
}
