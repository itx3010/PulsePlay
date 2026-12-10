import SwiftUI
import UIKit

enum PulseTab: String, CaseIterable, Identifiable {
    case home
    case search
    case library
    case themes

    var id: String { rawValue }

    var title: String {
        switch self {
        case .home: return "Home"
        case .search: return "Search"
        case .library: return "Library"
        case .themes: return "Themes"
        }
    }

    var icon: String {
        switch self {
        case .home: return "house.fill"
        case .search: return "magnifyingglass"
        case .library: return "music.note.list"
        case .themes: return "paintpalette.fill"
        }
    }
}

enum PulseRoute: Hashable {
    case artist(id: String, name: String)
    case album(id: String, title: String)
    case station(artistId: String, kind: String, title: String)
    case playlist(id: String)
    case likedSongs
    case recentlyPlayed
}

enum HomeRegionFilter: String, CaseIterable, Identifiable {
    case all = "All"
    case arab = "Arab"
    case global = "Global"

    var id: String { rawValue }
}

@MainActor
final class PulseViewModel: ObservableObject {
    let store: PulseStore
    let catalog: DeezerCatalogClient
    let importer: SpotifyImporter
    let audioResolver: YouTubeAudioResolver
    let playback: PlaybackManager

    @Published var selectedTab: PulseTab = .home
    @Published var path: [PulseRoute] = []
    @Published var isNowPlayingPresented: Bool = false

    // Home Feed
    @Published var homeFeed: HomeFeed = HomeFeed()
    @Published var isLoadingHome: Bool = false
    @Published var homeError: String? = nil
    @Published var homeRegion: HomeRegionFilter = .all

    // Search
    @Published var searchQuery: String = ""
    @Published var searchResponse: SearchResponse = SearchResponse(source: "deezer")
    @Published var isSearching: Bool = false
    @Published var hasSearched: Bool = false

    // Importer & Settings state
    @Published var isImporting: Bool = false
    @Published var cacheStats: (mappedVideos: Int, liveStreams: Int) = (0, 0)

    // Toast feedback
    @Published var toastMessage: String? = nil
    @Published var toastIsError: Bool = false

    private var searchTask: Task<Void, Never>?
    private var toastTask: Task<Void, Never>?
    private var searchGeneration: UInt64 = 0
    private var pendingImmediateQuery: String? = nil

    init() {
        let store = PulseStore()
        let catalog = DeezerCatalogClient()
        let importer = SpotifyImporter()
        let resolver = YouTubeAudioResolver(store: store)
        let playback = PlaybackManager(audioResolver: resolver, store: store)

        self.store = store
        self.catalog = catalog
        self.importer = importer
        self.audioResolver = resolver
        self.playback = playback

        Task {
            await loadHomeFeed()
            await refreshCacheStats()
        }
    }

    var currentTheme: PulseThemeSpec {
        PulseThemes.byId(store.settings.themeId)
    }

    // MARK: - Navigation & Toast

    func navigate(_ route: PulseRoute) {
        if isNowPlayingPresented {
            isNowPlayingPresented = false
        }
        path.append(route)
    }

    func showToast(_ message: String, isError: Bool = false) {
        toastTask?.cancel()
        toastIsError = isError
        withAnimation(.spring(response: 0.32, dampingFraction: 0.85)) {
            toastMessage = message
        }
        toastTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 2_600_000_000)
            guard !Task.isCancelled else { return }
            await MainActor.run {
                withAnimation(.easeOut(duration: 0.22)) {
                    self?.toastMessage = nil
                }
            }
        }
    }

    // MARK: - Home Feed

    func loadHomeFeed(force: Bool = false) async {
        if isLoadingHome && !force { return }
        isLoadingHome = true
        homeError = nil
        let feed = await catalog.getHomeFeed(
            favoriteArtists: store.settings.favoriteArtists,
            history: store.history,
            library: store.library
        )
        homeFeed = feed
        if feed.topMixes.isEmpty && feed.globalTracks.isEmpty && feed.arabTrending.isEmpty {
            homeError = "Couldn't reach the music catalog. Check your internet connection and try again."
        }
        isLoadingHome = false
    }

    // MARK: - Debounced Search with YouTube Fallback

    func onSearchQueryChanged(_ newValue: String) {
        let clean = newValue.trimmingCharacters(in: .whitespacesAndNewlines)
        if let pending = pendingImmediateQuery, pending == clean {
            pendingImmediateQuery = nil
            return
        }
        pendingImmediateQuery = nil
        searchTask?.cancel()
        searchGeneration &+= 1
        let gen = searchGeneration
        if clean.isEmpty {
            isSearching = false
            hasSearched = false
            searchResponse = SearchResponse(source: "deezer")
            return
        }

        searchTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 340_000_000)
            guard !Task.isCancelled, let self, self.searchGeneration == gen else { return }
            await self.performSearch(query: clean, generation: gen)
        }
    }

    func selectQuickSeed(_ seed: String) {
        let clean = seed.trimmingCharacters(in: .whitespacesAndNewlines)
        pendingImmediateQuery = clean
        searchQuery = seed
        submitSearch()
    }

    func submitSearch() {
        searchTask?.cancel()
        searchGeneration &+= 1
        let gen = searchGeneration
        let clean = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else {
            isSearching = false
            return
        }
        searchTask = Task { [weak self] in
            await self?.performSearch(query: clean, generation: gen)
        }
    }

    private func performSearch(query: String, generation: UInt64) async {
        isSearching = true
        let deezer = await catalog.searchCatalog(query: query)
        guard !Task.isCancelled, searchGeneration == generation else { return }

        if deezer.tracks.isEmpty && deezer.artists.isEmpty && deezer.albums.isEmpty {
            let ytTracks = await audioResolver.searchTracks(query: query, limit: 15)
            guard !Task.isCancelled, searchGeneration == generation else { return }
            searchResponse = SearchResponse(
                source: "youtube",
                topResult: ytTracks.first.map { .track($0) },
                tracks: ytTracks,
                artists: [],
                albums: []
            )
        } else {
            searchResponse = deezer
        }
        hasSearched = true
        isSearching = false
    }

    func searchYouTubeDirectly() async {
        let clean = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        searchTask?.cancel()
        searchGeneration &+= 1
        let gen = searchGeneration
        isSearching = true
        let ytTracks = await audioResolver.searchTracks(query: clean, limit: 18)
        guard !Task.isCancelled, searchGeneration == gen else { return }
        searchResponse = SearchResponse(
            source: "youtube",
            topResult: ytTracks.first.map { .track($0) },
            tracks: ytTracks,
            artists: [],
            albums: []
        )
        hasSearched = true
        isSearching = false
    }

    // MARK: - Playback & Library Actions

    func playTrack(_ track: Track, in list: [Track]? = nil) {
        if let list, let idx = list.firstIndex(where: { $0.id == track.id }) {
            playback.playTrackList(list, startIndex: idx)
        } else {
            playback.playTrackList([track], startIndex: 0)
        }
    }

    func toggleLike(_ track: Track) {
        let liked = store.toggleLikeTrack(track)
        showToast(liked ? "Added to Liked Songs" : "Removed from Liked Songs")
    }

    func isLiked(_ track: Track) -> Bool {
        store.library.likedTracks.contains { $0.id == track.id }
    }

    func addToQueue(_ track: Track) {
        playback.addToQueue(track)
        showToast("Added \"\(track.title)\" to queue")
    }

    func toggleSaveAlbum(_ details: AlbumDetails) {
        let saved = SavedAlbum(
            id: details.id,
            name: details.title,
            artist: details.artist,
            artistId: details.artistId,
            image: details.image,
            releaseDate: details.releaseDate,
            tracks: details.tracks
        )
        let isNowSaved = store.toggleSaveAlbum(saved)
        showToast(isNowSaved ? "Saved album to Library" : "Removed album from Library")
    }

    func isAlbumSaved(_ albumId: String) -> Bool {
        store.library.savedAlbums.contains { $0.id == albumId }
    }

    func toggleFavoriteArtist(_ name: String) {
        let followed = store.toggleFavoriteArtist(name)
        showToast(followed ? "Following \(name)" : "Unfollowed \(name)")
    }

    func isFavoriteArtist(_ name: String) -> Bool {
        store.settings.favoriteArtists.contains { $0.caseInsensitiveCompare(name) == .orderedSame }
    }

    // MARK: - Spotify Importers

    func importSpotifyPublicUrl(_ rawUrl: String) async -> Bool {
        guard !isImporting else { return false }
        isImporting = true
        defer { isImporting = false }
        do {
            let playlist = try await importer.importPublicSpotifyUrl(rawUrl)
            store.upsertPlaylists([playlist])
            showToast("Imported \"\(playlist.name)\" (\(playlist.tracks.count) tracks)")
            return true
        } catch {
            showToast(error.localizedDescription, isError: true)
            return false
        }
    }

    func importBulkTrackLinks(_ rawText: String, playlistName: String, saveAsLiked: Bool) async -> Bool {
        guard !isImporting else { return false }
        isImporting = true
        defer { isImporting = false }
        do {
            let result = try await importer.importBulkTrackUrls(rawText)
            guard !result.tracks.isEmpty else {
                showToast("Could not load any tracks from those Spotify links.", isError: true)
                return false
            }
            if saveAsLiked {
                let added = store.addLikedTracks(result.tracks)
                showToast("Added \(added) tracks to Liked Songs")
            } else {
                let cleanName = playlistName.trimmingCharacters(in: .whitespacesAndNewlines)
                let title = cleanName.isEmpty ? "Spotify Paste Import" : cleanName
                let pl = Playlist(
                    id: "bulk_\(SpotifyImporter.sha256Short("\(title)::\(result.tracks.count)::\(Date().timeIntervalSince1970)", length: 10))",
                    name: title,
                    description: "Imported \(result.tracks.count) tracks from Spotify links",
                    owner: "Bulk Import",
                    image: result.tracks.first(where: { !$0.image.isEmpty })?.image ?? "",
                    origin: "spotify-url",
                    tracks: result.tracks
                )
                store.upsertPlaylists([pl])
                showToast("Imported \"\(title)\" (\(result.tracks.count) tracks)")
            }
            return true
        } catch {
            showToast(error.localizedDescription, isError: true)
            return false
        }
    }

    nonisolated static func readAndParseExportFile(url: URL, importer: SpotifyImporter) throws -> [Playlist] {
        let accessed = url.startAccessingSecurityScopedResource()
        defer { if accessed { url.stopAccessingSecurityScopedResource() } }
        let data = try Data(contentsOf: url)
        guard let text = String(data: data, encoding: .utf8) ?? String(data: data, encoding: .utf16) else {
            throw SpotifyImportError.message("Could not decode file as UTF-8 text.")
        }
        return try importer.importExportFile(fileName: url.lastPathComponent, content: text)
    }

    func importExportFile(url: URL) {
        guard !isImporting else { return }
        isImporting = true
        let importer = self.importer
        Task {
            defer { isImporting = false }
            do {
                let playlists = try await Task.detached(priority: .userInitiated) {
                    try Self.readAndParseExportFile(url: url, importer: importer)
                }.value
                store.upsertPlaylists(playlists)
                let total = playlists.reduce(0) { $0 + $1.tracks.count }
                showToast("Imported \(playlists.count) playlist(s) (\(total) tracks)")
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func deletePlaylist(id: String) {
        store.deletePlaylist(id: id)
        showToast("Deleted playlist")
    }

    // MARK: - Audio Cache Stats

    func refreshCacheStats() async {
        let stats = await audioResolver.cacheStats()
        cacheStats = (stats.0, stats.1)
    }

    func clearAudioCache() async {
        await audioResolver.clearCaches()
        await refreshCacheStats()
        showToast("Cleared audio resolution cache")
    }
}

@main
struct PulsePlayApp: App {
    private static let isRunningUnitTests =
        ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil

    init() {
        guard !Self.isRunningUnitTests else { return }
        let appearance = UINavigationBarAppearance()
        appearance.configureWithTransparentBackground()
        UINavigationBar.appearance().standardAppearance = appearance
        UINavigationBar.appearance().scrollEdgeAppearance = appearance
    }

    var body: some Scene {
        WindowGroup {
            if Self.isRunningUnitTests {
                Color.clear
            } else {
                PulsePlayMainScene()
            }
        }
    }
}

private struct PulsePlayMainScene: View {
    @StateObject private var vm = PulseViewModel()

    var body: some View {
        RootView()
            .environmentObject(vm)
            .environmentObject(vm.store)
            .environmentObject(vm.playback)
            .preferredColorScheme(.dark)
    }
}
