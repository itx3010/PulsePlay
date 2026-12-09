import Foundation

actor DeezerCatalogClient {
    static let baseURL = "https://api.deezer.com"

    static let arabSeedArtists = [
        "AL SHAMI", "Amr Diab", "Siilawy", "Nassif Zeytoun",
        "Amjad Jomaa", "Marwan Pablo", "Cairokee", "Ramy Sabry",
        "TUL8TE", "Sherine", "Elissa", "Tamer Hosny"
    ]

    static let globalSeedArtists = [
        "The Weeknd", "Eminem", "Drake", "Adele", "Travis Scott", "Billie Eilish"
    ]

    static let mixAccents = [
        "#4ade80", "#c084fc", "#fb7185", "#38bdf8",
        "#facc15", "#fb923c", "#2dd4bf", "#a78bfa"
    ]

    static let radioPastels = [
        "#b8b8ff", "#ff99c8", "#c7a4ff", "#f896d8",
        "#ffe047", "#7bdcb5", "#ffb385", "#90dbf4"
    ]

    private struct CacheEntry {
        let data: Data
        let expiresAt: Date
    }

    private var cache: [String: CacheEntry] = [:]
    private let maxCacheEntries = 600
    private let session: URLSession

    init(session: URLSession = .shared) {
        self.session = session
    }

    nonisolated static func isValidDeezerId(_ id: String) -> Bool {
        let trimmed = id.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, trimmed.count <= 20 else { return false }
        return trimmed.allSatisfy { $0.isASCII && $0.isNumber }
    }

    nonisolated static func extractUserTopArtists(
        favoriteArtists: [String],
        history: HistoryData,
        library: LibraryData,
        limit: Int = 8
    ) -> [String] {
        var scores: [String: (name: String, score: Int)] = [:]

        func bump(_ raw: String, points: Int) {
            let separators = [",", "&", "feat.", "ft.", " x "]
            var primary = raw
            for sep in separators {
                if let range = primary.range(of: sep, options: .caseInsensitive) {
                    primary = String(primary[..<range.lowerBound])
                }
            }
            primary = primary.trimmingCharacters(in: .whitespacesAndNewlines)
            guard primary.count >= 2, primary.caseInsensitiveCompare("Unknown Artist") != .orderedSame else { return }
            let key = primary.lowercased()
            if let existing = scores[key] {
                scores[key] = (existing.name, existing.score + points)
            } else {
                scores[key] = (primary, points)
            }
        }

        favoriteArtists.forEach { bump($0, points: 8) }
        history.recentTracks.forEach { bump($0.artist, points: 4) }
        library.likedTracks.forEach { bump($0.artist, points: 3) }
        for pl in library.playlists {
            for t in pl.tracks.prefix(40) {
                bump(t.artist, points: 1)
            }
        }

        return scores.values
            .sorted { $0.score > $1.score }
            .prefix(limit)
            .map(\.name)
    }

    private func fetchJSON(path: String, ttlSeconds: TimeInterval) async -> [String: Any]? {
        let now = Date()
        if let hit = cache[path], hit.expiresAt > now {
            return (try? JSONSerialization.jsonObject(with: hit.data)) as? [String: Any]
        }

        guard let url = URL(string: "\(Self.baseURL)\(path)") else { return nil }
        var req = URLRequest(url: url)
        req.timeoutInterval = 15
        req.setValue("application/json", forHTTPHeaderField: "Accept")

        guard let (data, resp) = try? await session.data(for: req),
              let http = resp as? HTTPURLResponse,
              (200...299).contains(http.statusCode),
              let obj = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              obj["error"] == nil else {
            return nil
        }

        if cache.count >= maxCacheEntries {
            cache = cache.filter { $0.value.expiresAt > now }
            if cache.count >= maxCacheEntries {
                for key in Array(cache.keys.prefix(100)) {
                    cache.removeValue(forKey: key)
                }
            }
        }
        cache[path] = CacheEntry(data: data, expiresAt: now.addingTimeInterval(ttlSeconds))
        return obj
    }

    func getHomeFeed(
        favoriteArtists: [String],
        history: HistoryData,
        library: LibraryData
    ) async -> HomeFeed {
        let userTop = Self.extractUserTopArtists(
            favoriteArtists: favoriteArtists,
            history: history,
            library: library,
            limit: 8
        )

        var seenNames = Set<String>()
        var artistPool: [String] = []
        for name in userTop + Self.arabSeedArtists + Self.globalSeedArtists {
            let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
            if !clean.isEmpty, seenNames.insert(clean.lowercased()).inserted {
                artistPool.append(clean)
                if artistPool.count >= 16 { break }
            }
        }

        async let chart0 = fetchJSON(path: "/chart/0?limit=20", ttlSeconds: 900)
        async let chartPop = fetchJSON(path: "/chart/132?limit=12", ttlSeconds: 900)
        async let chartRap = fetchJSON(path: "/chart/116?limit=12", ttlSeconds: 900)

        let resolvedRaw: [Artist] = await withTaskGroup(of: (Int, Artist?).self) { group in
            for (idx, name) in artistPool.enumerated() {
                group.addTask { (idx, await self.resolveArtistByName(name)) }
            }
            var pairs: [(Int, Artist)] = []
            for await (idx, artist) in group {
                if let artist { pairs.append((idx, artist)) }
            }
            return pairs.sorted { $0.0 < $1.0 }.map(\.1)
        }

        var seenIds = Set<String>()
        let resolvedArtists = resolvedRaw.filter { seenIds.insert($0.id).inserted }
        let arabSet = Set(Self.arabSeedArtists.map { $0.lowercased() })

        // Related artists for first 8 seeds
        let mixSeeds = Array(resolvedArtists.prefix(8))
        let relatedLists: [(Artist, [Artist])] = await withTaskGroup(of: (Int, Artist, [Artist]).self) { group in
            for (idx, artist) in mixSeeds.enumerated() {
                group.addTask {
                    let rel = await self.getRelatedArtists(artistId: artist.id, limit: 4)
                    return (idx, artist, rel)
                }
            }
            var out: [(Int, Artist, [Artist])] = []
            for await item in group { out.append(item) }
            return out.sorted { $0.0 < $1.0 }.map { ($0.1, $0.2) }
        }

        let topMixes: [MixCard] = relatedLists.enumerated().map { idx, pair in
            let (artist, related) = pair
            let region = arabSet.contains(artist.name.lowercased()) ? "arab" : "global"
            let subtitle = related.isEmpty
                ? "\(artist.name) essentials"
                : related.prefix(3).map(\.name).joined(separator: ", ") + " and more"
            return MixCard(
                id: "mix_\(artist.id)",
                artistId: artist.id,
                artistName: artist.name,
                title: "\(artist.name) Mix",
                subtitle: subtitle,
                image: artist.image,
                accentColorHex: Self.mixAccents[idx % Self.mixAccents.count],
                region: region
            )
        }

        let stations: [StationCard] = relatedLists.enumerated().map { idx, pair in
            let (artist, related) = pair
            let region = arabSet.contains(artist.name.lowercased()) ? "arab" : "global"
            let leftImg = related.first?.image.isEmpty == false ? related[0].image : artist.image
            let rightImg = related.count > 1 && !related[1].image.isEmpty ? related[1].image : leftImg
            let subtitle = related.isEmpty
                ? "Endless \(artist.name) station"
                : "With " + related.prefix(2).map(\.name).joined(separator: ", ")
            return StationCard(
                id: "radio_\(artist.id)",
                artistId: artist.id,
                artistName: artist.name,
                title: "\(artist.name) Radio",
                subtitle: subtitle,
                centerImage: artist.image,
                leftImage: leftImg,
                rightImage: rightImg,
                bgColorHex: Self.radioPastels[idx % Self.radioPastels.count],
                region: region
            )
        }

        // Arab Trending
        let arabArtists = Array(resolvedArtists.filter { arabSet.contains($0.name.lowercased()) }.prefix(8))
        let arabBuckets: [[Track]] = await withTaskGroup(of: (Int, [Track]).self) { group in
            for (idx, artist) in arabArtists.enumerated() {
                group.addTask { (idx, await self.getArtistTopTracks(artistId: artist.id, limit: 3)) }
            }
            var out: [(Int, [Track])] = []
            for await pair in group { out.append(pair) }
            return out.sorted { $0.0 < $1.0 }.map(\.1)
        }
        let arabTrending = roundRobinTracks(arabBuckets, maxPerBucket: 3)

        // Recommended Today
        var recSeen = Set<String>()
        var recArtists: [Artist] = []
        for (_, rels) in relatedLists.prefix(4) {
            for r in rels.prefix(2) where recSeen.insert(r.id).inserted {
                recArtists.append(r)
                if recArtists.count >= 6 { break }
            }
            if recArtists.count >= 6 { break }
        }
        let recBuckets: [[Track]] = await withTaskGroup(of: (Int, [Track]).self) { group in
            for (idx, artist) in recArtists.enumerated() {
                group.addTask { (idx, await self.getArtistTopTracks(artistId: artist.id, limit: 3)) }
            }
            var out: [(Int, [Track])] = []
            for await pair in group { out.append(pair) }
            return out.sorted { $0.0 < $1.0 }.map(\.1)
        }
        let recommendedToday = roundRobinTracks(recBuckets, maxPerBucket: 3)

        // Global / Pop / Rap charts
        let c0 = await chart0
        let cPop = await chartPop
        let cRap = await chartRap
        let globalChartTracks = parseTrackArray((c0?["tracks"] as? [String: Any])?["data"] as? [[String: Any]])
        let popChartTracks = parseTrackArray((cPop?["tracks"] as? [String: Any])?["data"] as? [[String: Any]])
        let rapChartTracks = parseTrackArray((cRap?["tracks"] as? [String: Any])?["data"] as? [[String: Any]])
        let globalTracks = roundRobinTracks([globalChartTracks, popChartTracks, rapChartTracks], maxPerBucket: 16)

        let chartArtists = parseArtistArray((c0?["artists"] as? [String: Any])?["data"] as? [[String: Any]])
        var favIds = Set<String>()
        let favList = Array((resolvedArtists + chartArtists).filter { favIds.insert($0.id).inserted }.prefix(16))

        let globalAlbums = parseAlbumArray((c0?["albums"] as? [String: Any])?["data"] as? [[String: Any]])

        var madeForYou: [ShowcaseCard] = []
        if topMixes.indices.contains(0) {
            let m = topMixes[0]
            madeForYou.append(ShowcaseCard(id: m.id, kind: "mix", artistId: m.artistId, kicker: "MADE FOR YOU", title: m.title, subtitle: m.subtitle, image: m.image, accentColorHex: m.accentColorHex, region: m.region))
        }
        if stations.indices.contains(1) {
            let s = stations[1]
            madeForYou.append(ShowcaseCard(id: s.id, kind: "radio", artistId: s.artistId, kicker: "MORE LIKE \(s.artistName.uppercased())", title: s.title, subtitle: s.subtitle, image: s.centerImage, accentColorHex: s.bgColorHex, region: s.region))
        }
        if topMixes.indices.contains(2) {
            let m = topMixes[2]
            madeForYou.append(ShowcaseCard(id: m.id, kind: "mix", artistId: m.artistId, kicker: "ARAB SPOTLIGHT", title: m.title, subtitle: m.subtitle, image: m.image, accentColorHex: m.accentColorHex, region: "arab"))
        }
        if stations.indices.contains(4) {
            let s = stations[4]
            madeForYou.append(ShowcaseCard(id: s.id, kind: "radio", artistId: s.artistId, kicker: "GLOBAL RADIO", title: s.title, subtitle: s.subtitle, image: s.centerImage, accentColorHex: s.bgColorHex, region: "global"))
        }

        return HomeFeed(
            topMixes: topMixes,
            stations: stations,
            favoriteArtists: favList,
            arabTrending: arabTrending,
            recommendedToday: recommendedToday,
            madeForYou: madeForYou,
            globalTracks: globalTracks,
            globalAlbums: globalAlbums
        )
    }

    func searchCatalog(query: String) async -> SearchResponse {
        let clean = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, let encoded = encode(clean) else {
            return SearchResponse(source: "deezer")
        }

        async let tracksObj = fetchJSON(path: "/search/track?q=\(encoded)&limit=20", ttlSeconds: 600)
        async let artistsObj = fetchJSON(path: "/search/artist?q=\(encoded)&limit=10", ttlSeconds: 600)
        async let albumsObj = fetchJSON(path: "/search/album?q=\(encoded)&limit=10", ttlSeconds: 600)

        let tracks = parseTrackArray((await tracksObj)?["data"] as? [[String: Any]])
        let artists = parseArtistArray((await artistsObj)?["data"] as? [[String: Any]])
        let albums = parseAlbumArray((await albumsObj)?["data"] as? [[String: Any]])

        let topResult: TopSearchResult?
        if let firstArtist = artists.first,
           (firstArtist.name.caseInsensitiveCompare(clean) == .orderedSame ||
            firstArtist.name.lowercased().hasPrefix(clean.lowercased())) {
            topResult = .artist(firstArtist)
        } else if let firstTrack = tracks.first {
            topResult = .track(firstTrack)
        } else if let firstArtist = artists.first {
            topResult = .artist(firstArtist)
        } else {
            topResult = nil
        }

        return SearchResponse(
            source: "deezer",
            topResult: topResult,
            tracks: tracks,
            artists: artists,
            albums: albums
        )
    }

    func getArtistProfile(artistId: String?, artistName: String? = nil) async -> ArtistProfile? {
        var resolvedId: String? = nil
        if let id = artistId, Self.isValidDeezerId(id) {
            resolvedId = id.trimmingCharacters(in: .whitespacesAndNewlines)
        } else if let name = artistName, !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            resolvedId = await resolveArtistByName(name)?.id
        }

        guard let id = resolvedId else {
            if let name = artistName, !name.isEmpty {
                return ArtistProfile(id: "", name: name)
            }
            return nil
        }

        async let infoObj = fetchJSON(path: "/artist/\(id)", ttlSeconds: 1200)
        async let topTracks = getArtistTopTracks(artistId: id, limit: 15)
        async let albumsObj = fetchJSON(path: "/artist/\(id)/albums?limit=12", ttlSeconds: 1200)
        async let related = getRelatedArtists(artistId: id, limit: 8)

        let artist = (await infoObj).flatMap(parseArtist) ?? Artist(id: id, name: artistName ?? "Artist")
        let albums = parseAlbumArray((await albumsObj)?["data"] as? [[String: Any]], fallbackArtist: artist)

        return ArtistProfile(
            id: artist.id,
            name: artist.name,
            image: artist.image,
            fans: artist.fans,
            albumCount: artist.albumCount,
            topTracks: await topTracks,
            albums: albums,
            relatedArtists: await related
        )
    }

    func getAlbumDetails(albumId: String) async -> AlbumDetails? {
        guard Self.isValidDeezerId(albumId),
              let obj = await fetchJSON(path: "/album/\(albumId)", ttlSeconds: 1200) else {
            return nil
        }
        let artistObj = obj["artist"] as? [String: Any]
        let image = pickImage(obj, keys: ["cover_xl", "cover_big", "cover_medium", "cover"])
        let rawTracks = (obj["tracks"] as? [String: Any])?["data"] as? [[String: Any]]
        let tracks = parseTrackArray(rawTracks, parentAlbum: obj)

        return AlbumDetails(
            id: str(obj["id"]),
            title: str(obj["title"]),
            artist: str(artistObj?["name"]),
            artistId: str(artistObj?["id"]),
            image: image,
            releaseDate: str(obj["release_date"]),
            trackCount: intVal(obj["nb_tracks"]) ?? tracks.count,
            tracks: tracks
        )
    }

    func getArtistRadio(artistId: String, kind: String = "radio") async -> StationDetails? {
        guard Self.isValidDeezerId(artistId) else { return nil }
        async let infoObj = fetchJSON(path: "/artist/\(artistId)", ttlSeconds: 1200)
        async let radioObj = fetchJSON(path: "/artist/\(artistId)/radio?limit=25", ttlSeconds: 1200)
        async let topTracks = getArtistTopTracks(artistId: artistId, limit: 8)
        async let related = getRelatedArtists(artistId: artistId, limit: 6)

        let artist = (await infoObj).flatMap(parseArtist) ?? Artist(id: artistId, name: "Artist")
        let radioTracks = parseTrackArray((await radioObj)?["data"] as? [[String: Any]])
        let top = await topTracks
        let rel = await related

        var seen = Set<String>()
        var merged: [Track] = []
        for t in Array(top.prefix(4)) + radioTracks + Array(top.dropFirst(4)) {
            if seen.insert(t.id).inserted { merged.append(t) }
        }

        let title = kind == "mix" ? "\(artist.name) Mix" : "\(artist.name) Radio"
        let subtitle = rel.isEmpty
            ? "Non-stop \(artist.name) essentials"
            : "Featuring " + rel.prefix(3).map(\.name).joined(separator: ", ") + " and more"

        return StationDetails(
            id: "\(kind)_\(artistId)",
            kind: kind,
            title: title,
            artistName: artist.name,
            artistId: artist.id,
            image: artist.image,
            relatedImages: rel.map(\.image).filter { !$0.isEmpty }.prefix(4).map { $0 },
            subtitle: subtitle,
            tracks: merged
        )
    }

    private func resolveArtistByName(_ name: String) async -> Artist? {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, let encoded = encode(clean),
              let resp = await fetchJSON(path: "/search/artist?q=\(encoded)&limit=3", ttlSeconds: 3600) else {
            return nil
        }
        let artists = parseArtistArray(resp["data"] as? [[String: Any]])
        return artists.first { $0.name.caseInsensitiveCompare(clean) == .orderedSame } ?? artists.first
    }

    private func getArtistTopTracks(artistId: String, limit: Int) async -> [Track] {
        guard Self.isValidDeezerId(artistId),
              let resp = await fetchJSON(path: "/artist/\(artistId)/top?limit=\(limit)", ttlSeconds: 1800) else {
            return []
        }
        return parseTrackArray(resp["data"] as? [[String: Any]])
    }

    private func getRelatedArtists(artistId: String, limit: Int) async -> [Artist] {
        guard Self.isValidDeezerId(artistId),
              let resp = await fetchJSON(path: "/artist/\(artistId)/related?limit=\(limit)", ttlSeconds: 3600) else {
            return []
        }
        return parseArtistArray(resp["data"] as? [[String: Any]])
    }

    private func roundRobinTracks(_ buckets: [[Track]], maxPerBucket: Int) -> [Track] {
        var seen = Set<String>()
        var out: [Track] = []
        for rank in 0..<maxPerBucket {
            for bucket in buckets {
                guard bucket.indices.contains(rank) else { continue }
                let t = bucket[rank]
                if seen.insert(t.id).inserted { out.append(t) }
            }
        }
        return out
    }

    private func parseTrackArray(_ arr: [[String: Any]]?, parentAlbum: [String: Any]? = nil) -> [Track] {
        guard let arr else { return [] }
        return arr.compactMap { parseTrack($0, parentAlbum: parentAlbum) }
    }

    private func parseTrack(_ obj: [String: Any], parentAlbum: [String: Any]? = nil) -> Track? {
        let rawId = str(obj["id"])
        let title = str(obj["title"]).isEmpty ? str(obj["title_short"]) : str(obj["title"])
        guard !rawId.isEmpty, !title.isEmpty else { return nil }

        let artistObj = (obj["artist"] as? [String: Any]) ?? (parentAlbum?["artist"] as? [String: Any])
        let albumObj = (obj["album"] as? [String: Any]) ?? parentAlbum
        let durationSec = int64Val(obj["duration"]) ?? 0

        let albumImg = albumObj.map { pickImage($0, keys: ["cover_big", "cover_xl", "cover_medium", "cover"]) } ?? ""
        let artistImg = artistObj.map { pickImage($0, keys: ["picture_big", "picture_xl", "picture_medium", "picture"]) } ?? ""
        let image = albumImg.isEmpty ? artistImg : albumImg

        let artistName = str(artistObj?["name"])
        return Track(
            id: "dz_\(rawId)",
            title: title,
            artist: artistName.isEmpty ? "Unknown Artist" : artistName,
            artistId: str(artistObj?["id"]),
            artistImage: artistImg,
            album: str(albumObj?["title"]),
            albumId: str(albumObj?["id"]),
            durationMs: durationSec * 1000,
            image: image,
            previewUrl: str(obj["preview"]),
            source: "catalog"
        )
    }

    private func parseArtistArray(_ arr: [[String: Any]]?) -> [Artist] {
        guard let arr else { return [] }
        return arr.compactMap(parseArtist)
    }

    private func parseArtist(_ obj: [String: Any]) -> Artist? {
        let id = str(obj["id"])
        let name = str(obj["name"])
        guard !id.isEmpty, !name.isEmpty else { return nil }
        return Artist(
            id: id,
            name: name,
            image: pickImage(obj, keys: ["picture_xl", "picture_big", "picture_medium", "picture"]),
            fans: int64Val(obj["nb_fan"]) ?? 0,
            albumCount: int64Val(obj["nb_album"]) ?? 0
        )
    }

    private func parseAlbumArray(_ arr: [[String: Any]]?, fallbackArtist: Artist? = nil) -> [AlbumSummary] {
        guard let arr else { return [] }
        return arr.compactMap { obj in
            let id = str(obj["id"])
            let title = str(obj["title"])
            guard !id.isEmpty, !title.isEmpty else { return nil }
            let artistObj = obj["artist"] as? [String: Any]
            let aName = str(artistObj?["name"])
            let aId = str(artistObj?["id"])
            return AlbumSummary(
                id: id,
                title: title,
                artist: aName.isEmpty ? (fallbackArtist?.name ?? "") : aName,
                artistId: aId.isEmpty ? (fallbackArtist?.id ?? "") : aId,
                image: pickImage(obj, keys: ["cover_big", "cover_xl", "cover_medium", "cover"]),
                releaseDate: str(obj["release_date"]),
                trackCount: intVal(obj["nb_tracks"]) ?? 0
            )
        }
    }

    private func pickImage(_ obj: [String: Any], keys: [String]) -> String {
        for k in keys {
            let v = str(obj[k])
            if !v.isEmpty { return v }
        }
        return ""
    }

    private func encode(_ s: String) -> String? {
        s.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed)
    }

    private func str(_ val: Any?) -> String {
        if let s = val as? String { return s.trimmingCharacters(in: .whitespacesAndNewlines) }
        if let n = val as? NSNumber { return n.stringValue }
        return ""
    }

    private func intVal(_ val: Any?) -> Int? {
        if let n = val as? NSNumber { return n.intValue }
        if let s = val as? String { return Int(s) }
        return nil
    }

    private func int64Val(_ val: Any?) -> Int64? {
        if let n = val as? NSNumber { return n.int64Value }
        if let s = val as? String { return Int64(s) }
        return nil
    }
}
