import SwiftUI

private struct PulseBackdropLayer: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        LiveThemeBackdrop(
            theme: vm.currentTheme,
            beatEnergy: playback.beatEnergy,
            motionEnabled: store.settings.liveMotionEnabled && !reduceMotion,
            dynamicAccent: playback.dynamicAccent
        )
    }
}

struct RootView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    var body: some View {
        let theme = vm.currentTheme

        ZStack(alignment: .bottom) {
            NavigationStack(path: $vm.path) {
                ZStack {
                    PulseBackdropLayer()
                    switch vm.selectedTab {
                    case .home:
                        HomeView()
                    case .search:
                        SearchView()
                    case .library:
                        LibraryView()
                    case .themes:
                        ThemesSettingsView()
                    }
                }
                .toolbar(.hidden, for: .navigationBar)
                .navigationDestination(for: PulseRoute.self) { route in
                    ZStack {
                        PulseBackdropLayer()
                        destinationView(for: route)
                    }
                }
            }
            .tint(theme.accent)

            VStack(spacing: 8) {
                if let toast = vm.toastMessage {
                    toastBanner(message: toast, isError: vm.toastIsError, theme: theme)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }

                MiniPlayerBar(theme: theme)

                bottomTabBar(theme: theme)
            }
        }
        .fullScreenCover(isPresented: $vm.isNowPlayingPresented) {
            NowPlayingView()
                .environmentObject(vm)
                .environmentObject(store)
                .environmentObject(playback)
        }
    }

    @ViewBuilder
    private func destinationView(for route: PulseRoute) -> some View {
        switch route {
        case .artist(let id, let name):
            ArtistDetailView(artistId: id, artistName: name)
        case .album(let id, let title):
            AlbumDetailView(albumId: id, fallbackTitle: title)
        case .station(let artistId, let kind, let title):
            StationDetailView(artistId: artistId, kind: kind, fallbackTitle: title)
        case .playlist(let id):
            if let pl = store.library.playlists.first(where: { $0.id == id }) {
                PlaylistDetailView(
                    title: pl.name,
                    subtitle: pl.description.isEmpty ? pl.owner : pl.description,
                    image: pl.image,
                    tracks: pl.tracks,
                    playlistIdToDelete: pl.id
                )
            } else {
                PlaylistDetailView(title: "Playlist", subtitle: "", image: "", tracks: [])
            }
        case .likedSongs:
            PlaylistDetailView(
                title: "Liked Songs",
                subtitle: "Saved favorites on this device",
                image: store.library.likedTracks.first?.image ?? "",
                tracks: store.library.likedTracks
            )
        case .recentlyPlayed:
            let recentTracks = store.history.recentTracks.map { $0.toTrack() }
            PlaylistDetailView(
                title: "Recently Played",
                subtitle: "Your latest listening history",
                image: recentTracks.first?.image ?? "",
                tracks: recentTracks
            )
        }
    }

    private func bottomTabBar(theme: PulseThemeSpec) -> some View {
        HStack(spacing: 0) {
            ForEach(PulseTab.allCases) { tab in
                let selected = vm.selectedTab == tab
                Button {
                    if vm.selectedTab == tab {
                        vm.path.removeAll()
                    } else {
                        vm.selectedTab = tab
                        vm.path.removeAll()
                    }
                } label: {
                    VStack(spacing: 4) {
                        Image(systemName: tab.icon)
                            .font(.system(size: 19, weight: selected ? .bold : .medium))
                        Text(tab.title)
                            .font(.system(size: 10, weight: selected ? .bold : .medium))
                    }
                    .foregroundStyle(selected ? theme.accent : theme.textMuted)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 9)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 8)
        .padding(.bottom, 4)
        .background(theme.bgPanel.opacity(0.95))
        .background(.ultraThinMaterial)
        .overlay(
            Rectangle()
                .fill(theme.stroke)
                .frame(height: 0.75),
            alignment: .top
        )
    }

    private func toastBanner(message: String, isError: Bool, theme: PulseThemeSpec) -> some View {
        HStack(spacing: 8) {
            Image(systemName: isError ? "exclamationmark.triangle.fill" : "checkmark.circle.fill")
                .font(.system(size: 14, weight: .bold))
                .foregroundStyle(isError ? theme.danger : theme.accent)
            Text(message)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(theme.textPrimary)
                .lineLimit(2)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(theme.bgElevated.opacity(0.96))
        .clipShape(Capsule())
        .overlay(
            Capsule()
                .stroke(isError ? theme.danger.opacity(0.5) : theme.accent.opacity(0.45), lineWidth: 1)
        )
        .padding(.horizontal, 20)
    }
}
