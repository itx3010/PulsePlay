import SwiftUI

struct SearchView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    @FocusState private var searchFocused: Bool

    private let quickSeeds = [
        "AL SHAMI", "Amr Diab", "Siilawy", "The Weeknd",
        "Nassif Zeytoun", "Marwan Pablo", "Eminem", "Billie Eilish"
    ]

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 20) {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Search")
                        .font(.system(size: 26, weight: .bold))
                        .tracking(-0.5)
                        .foregroundStyle(theme.textPrimary)

                    HStack(spacing: 10) {
                        Image(systemName: "magnifyingglass")
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(searchFocused ? theme.accent : theme.textMuted)

                        TextField("Songs, artists, albums, or YouTube...", text: $vm.searchQuery)
                            .font(.system(size: 15))
                            .foregroundStyle(theme.textPrimary)
                            .submitLabel(.search)
                            .focused($searchFocused)
                            .onSubmit { vm.submitSearch() }
                            .onChange(of: vm.searchQuery) { newVal in
                                vm.onSearchQueryChanged(newVal)
                            }

                        if !vm.searchQuery.isEmpty {
                            Button {
                                vm.searchQuery = ""
                                vm.onSearchQueryChanged("")
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .font(.system(size: 16))
                                    .foregroundStyle(theme.textMuted)
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Clear search")
                        }
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 11)
                    .background(theme.bgElevated)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .stroke(searchFocused ? theme.accent : theme.stroke, lineWidth: 1)
                    )
                }

                if vm.isSearching {
                    HStack(spacing: 10) {
                        ProgressView().tint(theme.accent)
                        Text("Searching catalog & YouTube...")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(theme.textSecondary)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 40)
                } else if !vm.hasSearched {
                    quickBrowseSection(theme: theme)
                } else {
                    resultsSection(theme: theme)
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
    }

    private func quickBrowseSection(theme: PulseThemeSpec) -> some View {
        let cols = [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)]
        return VStack(alignment: .leading, spacing: 14) {
            PulseSectionHeader(title: "Popular Searches", subtitle: "Tap any artist to explore", theme: theme)
            LazyVGrid(columns: cols, spacing: 10) {
                ForEach(quickSeeds, id: \.self) { seed in
                    Button {
                        vm.searchQuery = seed
                        vm.submitSearch()
                    } label: {
                        HStack {
                            Text(seed)
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(theme.textPrimary)
                                .lineLimit(1)
                            Spacer()
                            Image(systemName: "arrow.up.left")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(theme.textMuted)
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 13)
                        .background(theme.bgCard)
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .stroke(theme.stroke, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private func resultsSection(theme: PulseThemeSpec) -> some View {
        let res = vm.searchResponse
        return VStack(alignment: .leading, spacing: 22) {
            if res.tracks.isEmpty && res.artists.isEmpty && res.albums.isEmpty {
                PulseEmptyState(
                    icon: "magnifyingglass",
                    title: "No Matches Found",
                    message: "Try a different song title or search YouTube audio directly.",
                    actionTitle: "Search YouTube Directly",
                    theme: theme
                ) {
                    Task { await vm.searchYouTubeDirectly() }
                }
            } else {
                HStack(spacing: 8) {
                    Label(
                        res.source == "youtube" ? "YouTube Audio Results" : "Catalog Results",
                        systemImage: res.source == "youtube" ? "play.rectangle.fill" : "music.note"
                    )
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(res.source == "youtube" ? theme.secondary : theme.accent)

                    Spacer()

                    if res.source != "youtube" {
                        Button {
                            Task { await vm.searchYouTubeDirectly() }
                        } label: {
                            Text("Search YouTube instead")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(theme.textSecondary)
                        }
                        .buttonStyle(.plain)
                    }
                }

                if let top = res.topResult {
                    topResultCard(top, theme: theme)
                }

                if !res.tracks.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        PulseSectionHeader(title: "Tracks", theme: theme)
                        VStack(spacing: 2) {
                            ForEach(res.tracks) { track in
                                TrackRow(
                                    track: track,
                                    isCurrent: playback.currentTrack?.id == track.id,
                                    isPlaying: playback.isPlaying && playback.currentTrack?.id == track.id,
                                    isLiked: vm.isLiked(track),
                                    theme: theme,
                                    onTap: { vm.playTrack(track, in: res.tracks) },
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

                if !res.artists.isEmpty {
                    VStack(alignment: .leading, spacing: 10) {
                        PulseSectionHeader(title: "Artists", theme: theme)
                        ScrollView(.horizontal, showsIndicators: false) {
                            LazyHStack(spacing: 14) {
                                ForEach(res.artists) { artist in
                                    ArtistAvatarCard(artist: artist, theme: theme) {
                                        vm.navigate(.artist(id: artist.id, name: artist.name))
                                    }
                                }
                            }
                            .padding(.horizontal, 16)
                        }
                        .padding(.horizontal, -16)
                    }
                }

                if !res.albums.isEmpty {
                    VStack(alignment: .leading, spacing: 10) {
                        PulseSectionHeader(title: "Albums", theme: theme)
                        ScrollView(.horizontal, showsIndicators: false) {
                            LazyHStack(spacing: 12) {
                                ForEach(res.albums) { album in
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
            }
        }
    }

    @ViewBuilder
    private func topResultCard(_ top: TopSearchResult, theme: PulseThemeSpec) -> some View {
        switch top {
        case .artist(let artist):
            Button {
                vm.navigate(.artist(id: artist.id, name: artist.name))
            } label: {
                HStack(spacing: 14) {
                    ArtworkImage(urlString: artist.image, cornerRadius: 34, fallbackIcon: "person.fill", theme: theme)
                        .frame(width: 68, height: 68)
                        .clipShape(Circle())
                    VStack(alignment: .leading, spacing: 4) {
                        Text("TOP RESULT")
                            .font(.system(size: 10, weight: .bold))
                            .tracking(1.0)
                            .foregroundStyle(theme.accent)
                        Text(artist.name)
                            .font(.system(size: 19, weight: .bold))
                            .foregroundStyle(theme.textPrimary)
                            .lineLimit(1)
                        Text(artist.fans > 0 ? "Artist · \(formatCompactNumber(artist.fans)) fans" : "Artist")
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textSecondary)
                    }
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(theme.textMuted)
                }
                .padding(14)
                .background(theme.bgCard)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .stroke(theme.strokeStrong, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)

        case .track(let track):
            Button {
                vm.playTrack(track, in: vm.searchResponse.tracks)
            } label: {
                HStack(spacing: 14) {
                    ArtworkImage(urlString: track.image, cornerRadius: 12, theme: theme)
                        .frame(width: 68, height: 68)
                    VStack(alignment: .leading, spacing: 4) {
                        Text("TOP RESULT")
                            .font(.system(size: 10, weight: .bold))
                            .tracking(1.0)
                            .foregroundStyle(theme.accent)
                        Text(track.title)
                            .font(.system(size: 18, weight: .bold))
                            .foregroundStyle(theme.textPrimary)
                            .lineLimit(1)
                        Text("Track · \(track.artist)")
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textSecondary)
                            .lineLimit(1)
                    }
                    Spacer()
                    Image(systemName: "play.circle.fill")
                        .font(.system(size: 36))
                        .foregroundStyle(theme.accent)
                }
                .padding(14)
                .background(theme.bgCard)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .stroke(theme.strokeStrong, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
        }
    }
}
