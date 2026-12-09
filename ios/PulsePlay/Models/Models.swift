import Foundation

struct Track: Codable, Identifiable, Equatable, Hashable {
    let id: String
    let title: String
    let artist: String
    var artistId: String = ""
    var artistImage: String = ""
    var album: String = ""
    var albumId: String = ""
    var durationMs: Int64 = 0
    var image: String = ""
    var spotifyUri: String = ""
    var previewUrl: String = ""
    var youtubeId: String = ""
    var source: String = "catalog" // "catalog" | "spotify" | "youtube"
}

struct Playlist: Codable, Identifiable, Equatable, Hashable {
    let id: String
    var name: String
    var description: String = ""
    var owner: String = "PulsePlay"
    var image: String = ""
    var origin: String = "custom" // "spotify-url" | "spotify-json" | "spotify-csv" | "custom"
    var tracks: [Track] = []
}

struct SavedAlbum: Codable, Identifiable, Equatable, Hashable {
    let id: String
    let name: String
    let artist: String
    var artistId: String = ""
    var image: String = ""
    var releaseDate: String = ""
    var tracks: [Track] = []
}

struct RecentTrack: Codable, Identifiable, Equatable {
    let id: String
    let title: String
    let artist: String
    var artistId: String = ""
    var image: String = ""
    var durationMs: Int64 = 0
    var youtubeId: String = ""
    var playedAtMs: Int64 = Int64(Date().timeIntervalSince1970 * 1000)

    func toTrack() -> Track {
        Track(
            id: id,
            title: title,
            artist: artist,
            artistId: artistId,
            durationMs: durationMs,
            image: image,
            youtubeId: youtubeId
        )
    }
}

struct LibraryData: Codable, Equatable {
    var likedTracks: [Track] = []
    var playlists: [Playlist] = []
    var savedAlbums: [SavedAlbum] = []
}

struct HistoryData: Codable, Equatable {
    var recentTracks: [RecentTrack] = []
}

struct AppSettings: Codable, Equatable {
    var themeId: String = "cosmic-drift"
    var liveMotionEnabled: Bool = true
    var favoriteArtists: [String] = []
}

struct Artist: Codable, Identifiable, Equatable, Hashable {
    let id: String
    let name: String
    var image: String = ""
    var fans: Int64 = 0
    var albumCount: Int64 = 0
}

struct AlbumSummary: Codable, Identifiable, Equatable, Hashable {
    let id: String
    let title: String
    let artist: String
    var artistId: String = ""
    var image: String = ""
    var releaseDate: String = ""
    var trackCount: Int = 0
}

struct ArtistProfile: Equatable {
    let id: String
    let name: String
    var image: String = ""
    var fans: Int64 = 0
    var albumCount: Int64 = 0
    var topTracks: [Track] = []
    var albums: [AlbumSummary] = []
    var relatedArtists: [Artist] = []
}

struct AlbumDetails: Equatable {
    let id: String
    let title: String
    let artist: String
    var artistId: String = ""
    var image: String = ""
    var releaseDate: String = ""
    var trackCount: Int = 0
    var tracks: [Track] = []
}

struct MixCard: Identifiable, Equatable, Hashable {
    let id: String
    let artistId: String
    let artistName: String
    let title: String
    let subtitle: String
    let image: String
    let accentColorHex: String
    let region: String
}

struct StationCard: Identifiable, Equatable, Hashable {
    let id: String
    let artistId: String
    let artistName: String
    let title: String
    let subtitle: String
    let centerImage: String
    let leftImage: String
    let rightImage: String
    let bgColorHex: String
    let region: String
}

struct ShowcaseCard: Identifiable, Equatable, Hashable {
    let id: String
    let kind: String // "mix" | "radio"
    let artistId: String
    let kicker: String
    let title: String
    let subtitle: String
    let image: String
    let accentColorHex: String
    let region: String
}

struct StationDetails: Equatable {
    let id: String
    let kind: String
    let title: String
    let artistName: String
    let artistId: String
    let image: String
    var relatedImages: [String] = []
    var subtitle: String = ""
    var tracks: [Track] = []
}

struct HomeFeed: Equatable {
    var topMixes: [MixCard] = []
    var stations: [StationCard] = []
    var favoriteArtists: [Artist] = []
    var arabTrending: [Track] = []
    var recommendedToday: [Track] = []
    var madeForYou: [ShowcaseCard] = []
    var globalTracks: [Track] = []
    var globalAlbums: [AlbumSummary] = []
}

enum TopSearchResult: Equatable {
    case artist(Artist)
    case track(Track)
}

struct SearchResponse: Equatable {
    let source: String // "deezer" | "youtube"
    var topResult: TopSearchResult? = nil
    var tracks: [Track] = []
    var artists: [Artist] = []
    var albums: [AlbumSummary] = []
}

struct ResolvedAudioStream: Codable, Equatable {
    let videoId: String
    let streamUrl: String
    var mimeType: String = "audio/mp4"
    var bitrateKbps: Int = 128
    var durationSec: Int64 = 0
    var title: String = ""
    let expiresAtMs: Int64
}

struct AudioCacheSnapshot: Codable, Equatable {
    var ytMap: [String: String] = [:]
    var streamCache: [String: ResolvedAudioStream] = [:]
}

enum RepeatMode: String, CaseIterable {
    case off, all, one
}
