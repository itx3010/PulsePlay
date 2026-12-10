import SwiftUI

struct HomeView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    var body: some View {
        let theme = vm.currentTheme
        let feed = vm.homeFeed
        let filteredMixes = filterByRegion(feed.topMixes, region: \.region)
        let filteredStations = filterByRegion(feed.stations, region: \.region)
        let filteredShowcase = filterByRegion(feed.madeForYou, region: \.region)

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 26) {
                headerSection(theme: theme)

                if vm.isLoadingHome && feed.topMixes.isEmpty && feed.globalTracks.isEmpty {
                    loadingState(theme: theme)
                } else if let err = vm.homeError, feed.topMixes.isEmpty && feed.globalTracks.isEmpty {
                    PulseEmptyState(
                        icon: "wifi.exclamationmark",
                        title: "Catalog Unavailable",
                        message: err,
                        actionTitle: "Retry",
                        theme: theme
                    ) {
                        Task { await vm.loadHomeFeed(force: true) }
                    }
                } else {
                    if !store.history.recentTracks.isEmpty {
                        recentJumpBackSection(theme: theme)
                    }

                    if !filteredShowcase.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Made For You", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 12) {
                                    ForEach(filteredShowcase) { card in
                                        ShowcaseBannerCard(card: card, theme: theme) {
                                            vm.navigate(.station(artistId: card.artistId, kind: card.kind, title: card.title))
                                        }
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .padding(.horizontal, -16)
                        }
                    }

                    if !filteredMixes.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Your Top Mixes", subtitle: "Curated around your artists", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 12) {
                                    ForEach(filteredMixes) { mix in
                                        MixCardItem(mix: mix, theme: theme) {
                                            vm.navigate(.station(artistId: mix.artistId, kind: "mix", title: mix.title))
                                        }
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .padding(.horizontal, -16)
                        }
                    }

                    if !filteredStations.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Artist Radio Stations", subtitle: "Endless mixes with related artists", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 12) {
                                    ForEach(filteredStations) { station in
                                        TriAvatarStationCard(station: station, theme: theme) {
                                            vm.navigate(.station(artistId: station.artistId, kind: "radio", title: station.title))
                                        }
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .padding(.horizontal, -16)
                        }
                    }

                    if !feed.favoriteArtists.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Favorite Artists", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 14) {
                                    ForEach(feed.favoriteArtists) { artist in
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

                    if vm.homeRegion != .global && !feed.arabTrending.isEmpty {
                        trackSection(
                            title: "Arab Trending",
                            subtitle: "Top regional hits right now",
                            tracks: Array(feed.arabTrending.prefix(10)),
                            theme: theme
                        )
                    }

                    if !feed.recommendedToday.isEmpty {
                        trackSection(
                            title: "Recommended Today",
                            tracks: Array(feed.recommendedToday.prefix(8)),
                            theme: theme
                        )
                    }

                    if vm.homeRegion != .arab && !feed.globalTracks.isEmpty {
                        trackSection(
                            title: "Global Charts",
                            subtitle: "Top Pop, Hip-Hop & Global tracks",
                            tracks: Array(feed.globalTracks.prefix(10)),
                            theme: theme
                        )
                    }

                    if !feed.globalAlbums.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            PulseSectionHeader(title: "Trending Albums", theme: theme)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 12) {
                                    ForEach(feed.globalAlbums) { album in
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
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .refreshable {
            await vm.loadHomeFeed(force: true)
        }
    }

    private func headerSection(theme: PulseThemeSpec) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .center) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(greetingText())
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(theme.accent)
                    Text("PulsePlay")
                        .font(.system(size: 26, weight: .bold))
                        .tracking(-0.5)
                        .foregroundStyle(theme.textPrimary)
                }

                Spacer()

                Button {
                    vm.navigate(.likedSongs)
                } label: {
                    Image(systemName: "heart.fill")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(theme.accent)
                        .frame(width: 38, height: 38)
                        .background(theme.bgElevated)
                        .clipShape(Circle())
                        .overlay(Circle().stroke(theme.stroke, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Liked Songs")

                Button {
                    Task { await vm.loadHomeFeed(force: true) }
                } label: {
                    Image(systemName: "arrow.clockwise")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(theme.textSecondary)
                        .frame(width: 38, height: 38)
                        .background(theme.bgElevated)
                        .clipShape(Circle())
                        .overlay(Circle().stroke(theme.stroke, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Refresh Home")
            }

            HStack(spacing: 8) {
                ForEach(HomeRegionFilter.allCases) { region in
                    PulseFilterChip(
                        title: region.rawValue,
                        isSelected: vm.homeRegion == region,
                        theme: theme
                    ) {
                        withAnimation(.easeInOut(duration: 0.18)) {
                            vm.homeRegion = region
                        }
                    }
                }
                Spacer()
            }
        }
    }

    private func recentJumpBackSection(theme: PulseThemeSpec) -> some View {
        let items = Array(store.history.recentTracks.prefix(6))
        let columns = [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)]
        return VStack(alignment: .leading, spacing: 12) {
            PulseSectionHeader(title: "Jump Back In", actionTitle: "See all", theme: theme) {
                vm.navigate(.recentlyPlayed)
            }
            LazyVGrid(columns: columns, spacing: 10) {
                ForEach(Array(items.enumerated()), id: \.offset) { _, recent in
                    let trk = recent.toTrack()
                    Button {
                        let list = store.history.recentTracks.map { $0.toTrack() }
                        vm.playTrack(trk, in: list)
                    } label: {
                        HStack(spacing: 10) {
                            ArtworkImage(urlString: recent.image, cornerRadius: 8, theme: theme)
                                .frame(width: 48, height: 48)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(recent.title)
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(theme.textPrimary)
                                    .lineLimit(1)
                                Text(recent.artist)
                                    .font(.system(size: 11))
                                    .foregroundStyle(theme.textSecondary)
                                    .lineLimit(1)
                            }
                            Spacer(minLength: 0)
                        }
                        .padding(6)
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

    private func trackSection(title: String, subtitle: String? = nil, tracks: [Track], theme: PulseThemeSpec) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            PulseSectionHeader(title: title, subtitle: subtitle, actionTitle: "Play all", theme: theme) {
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

    private func loadingState(theme: PulseThemeSpec) -> some View {
        VStack(spacing: 14) {
            ProgressView()
                .scaleEffect(1.1)
                .tint(theme.accent)
            Text("Building your personalized mixes...")
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(theme.textSecondary)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 60)
    }

    private func filterByRegion<T>(_ items: [T], region: KeyPath<T, String>) -> [T] {
        switch vm.homeRegion {
        case .all: return items
        case .arab: return items.filter { $0[keyPath: region] == "arab" }
        case .global: return items.filter { $0[keyPath: region] == "global" }
        }
    }

    private func greetingText() -> String {
        let hour = Calendar.current.component(.hour, from: Date())
        switch hour {
        case 5..<12: return "Good morning"
        case 12..<18: return "Good afternoon"
        default: return "Good evening"
        }
    }
}
