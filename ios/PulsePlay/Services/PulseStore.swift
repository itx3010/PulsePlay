import Foundation

@MainActor
final class PulseStore: ObservableObject {
    @Published private(set) var library: LibraryData
    @Published private(set) var history: HistoryData
    @Published private(set) var settings: AppSettings

    private let baseURL: URL
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    init(directory: URL? = nil) {
        let dir = directory ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("PulsePlayData", isDirectory: true)
        self.baseURL = dir
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)

        self.library = Self.load(dir.appendingPathComponent("library.json"), default: LibraryData())
        self.history = Self.load(dir.appendingPathComponent("history.json"), default: HistoryData())
        self.settings = Self.load(dir.appendingPathComponent("settings.json"), default: AppSettings())
    }

    nonisolated private static func load<T: Decodable>(_ url: URL, default defaultValue: T) -> T {
        guard let data = try? Data(contentsOf: url),
              let decoded = try? JSONDecoder().decode(T.self, from: data) else {
            return defaultValue
        }
        return decoded
    }

    private func save<T: Encodable>(_ value: T, fileName: String) {
        let target = baseURL.appendingPathComponent(fileName)
        guard let data = try? encoder.encode(value) else { return }
        try? data.write(to: target, options: .atomic)
    }

    @discardableResult
    func toggleLikeTrack(_ track: Track) -> Bool {
        if library.likedTracks.contains(where: { $0.id == track.id }) {
            library.likedTracks.removeAll { $0.id == track.id }
            save(library, fileName: "library.json")
            return false
        } else {
            library.likedTracks.insert(track, at: 0)
            save(library, fileName: "library.json")
            return true
        }
    }

    @discardableResult
    func addLikedTracks(_ tracks: [Track]) -> Int {
        var existing = Set(library.likedTracks.map(\.id))
        var fresh: [Track] = []
        for t in tracks where existing.insert(t.id).inserted {
            fresh.append(t)
        }
        guard !fresh.isEmpty else { return 0 }
        library.likedTracks.insert(contentsOf: fresh, at: 0)
        save(library, fileName: "library.json")
        return fresh.count
    }

    func upsertPlaylists(_ incoming: [Playlist]) {
        guard !incoming.isEmpty else { return }
        var seen = Set<String>()
        var merged: [Playlist] = []
        for p in incoming where seen.insert(p.id).inserted {
            merged.append(p)
        }
        for p in library.playlists where seen.insert(p.id).inserted {
            merged.append(p)
        }
        library.playlists = merged
        save(library, fileName: "library.json")
    }

    func deletePlaylist(id: String) {
        library.playlists.removeAll { $0.id == id }
        save(library, fileName: "library.json")
    }

    @discardableResult
    func toggleSaveAlbum(_ album: SavedAlbum) -> Bool {
        if library.savedAlbums.contains(where: { $0.id == album.id }) {
            library.savedAlbums.removeAll { $0.id == album.id }
            save(library, fileName: "library.json")
            return false
        } else {
            library.savedAlbums.insert(album, at: 0)
            save(library, fileName: "library.json")
            return true
        }
    }

    func recordPlayedTrack(_ track: Track) {
        let entry = RecentTrack(
            id: track.id,
            title: track.title,
            artist: track.artist,
            artistId: track.artistId,
            image: track.image,
            durationMs: track.durationMs,
            youtubeId: track.youtubeId,
            playedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
        )
        var list = history.recentTracks.filter { $0.id != track.id }
        list.insert(entry, at: 0)
        history.recentTracks = Array(list.prefix(80))
        save(history, fileName: "history.json")
    }

    func setTheme(_ themeId: String) {
        settings.themeId = themeId
        save(settings, fileName: "settings.json")
    }

    func setLiveMotionEnabled(_ enabled: Bool) {
        settings.liveMotionEnabled = enabled
        save(settings, fileName: "settings.json")
    }

    @discardableResult
    func toggleFavoriteArtist(_ name: String) -> Bool {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return false }
        if settings.favoriteArtists.contains(where: { $0.caseInsensitiveCompare(clean) == .orderedSame }) {
            settings.favoriteArtists.removeAll { $0.caseInsensitiveCompare(clean) == .orderedSame }
            save(settings, fileName: "settings.json")
            return false
        } else {
            settings.favoriteArtists.insert(clean, at: 0)
            if settings.favoriteArtists.count > 24 {
                settings.favoriteArtists = Array(settings.favoriteArtists.prefix(24))
            }
            save(settings, fileName: "settings.json")
            return true
        }
    }

    nonisolated func audioCacheURL() -> URL {
        baseURL.appendingPathComponent("audio_cache.json")
    }

    nonisolated func readAudioCache() -> AudioCacheSnapshot {
        Self.load(audioCacheURL(), default: AudioCacheSnapshot())
    }

    nonisolated func writeAudioCache(_ snapshot: AudioCacheSnapshot) {
        guard let data = try? JSONEncoder().encode(snapshot) else { return }
        try? data.write(to: audioCacheURL(), options: .atomic)
    }
}
