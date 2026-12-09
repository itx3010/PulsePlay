import CryptoKit
import Foundation

struct ParsedSpotifyRef: Equatable {
    let kind: String // "playlist" | "album" | "track"
    let id: String
}

struct BulkTrackImportResult {
    let tracks: [Track]
    let requestedCount: Int
    let failedCount: Int
}

enum SpotifyImportError: LocalizedError {
    case message(String)
    var errorDescription: String? {
        switch self {
        case .message(let s): return s
        }
    }
}

final class SpotifyImporter: Sendable {
    private let session: URLSession

    init(session: URLSession = .shared) {
        self.session = session
    }

    private static let chromeUA =
        "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1"

    static func parseSpotifyUrl(_ input: String) -> ParsedSpotifyRef? {
        let trimmed = input.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }

        let uriPattern = #"^spotify:(playlist|album|track):([A-Za-z0-9]{10,40})$"#
        if let m = firstMatch(pattern: uriPattern, in: trimmed, options: [.caseInsensitive]), m.count >= 3 {
            return ParsedSpotifyRef(kind: m[1].lowercased(), id: m[2])
        }

        let urlPattern = #"https?://[A-Za-z0-9.-]*spotify\.com/(?:intl-[A-Za-z-]+/)?(?:embed/)?(playlist|album|track)/([A-Za-z0-9]{10,40})"#
        if let m = firstMatch(pattern: urlPattern, in: trimmed, options: [.caseInsensitive]), m.count >= 3 {
            return ParsedSpotifyRef(kind: m[1].lowercased(), id: m[2])
        }
        return nil
    }

    static func extractBulkTrackIds(_ rawText: String, maxCount: Int = 500) -> [String] {
        let pattern = #"(?:spotify:track:|https?://[A-Za-z0-9.-]*spotify\.com/(?:intl-[A-Za-z-]+/)?(?:embed/)?track/)([A-Za-z0-9]{10,40})"#
        guard let regex = try? NSRegularExpression(pattern: pattern, options: [.caseInsensitive]) else { return [] }
        let ns = rawText as NSString
        let matches = regex.matches(in: rawText, range: NSRange(location: 0, length: ns.length))
        var seen = Set<String>()
        var ids: [String] = []
        for match in matches {
            guard match.numberOfRanges >= 2 else { continue }
            let id = ns.substring(with: match.range(at: 1))
            if seen.insert(id).inserted {
                ids.append(id)
                if ids.count >= maxCount { break }
            }
        }
        return ids
    }

    static func sha256Short(_ input: String, length: Int = 12) -> String {
        let digest = SHA256.hash(data: Data(input.utf8))
        let hex = digest.map { String(format: "%02x", $0) }.joined()
        return String(hex.prefix(length))
    }

    static func parseCsvRows(_ rawContent: String) -> [[String]] {
        let content = rawContent.hasPrefix("\u{FEFF}") ? String(rawContent.dropFirst()) : rawContent
        var rows: [[String]] = []
        var currentRow: [String] = []
        var field = ""
        var inQuotes = false
        let chars = Array(content)
        var i = 0

        while i < chars.count {
            let ch = chars[i]
            if inQuotes {
                if ch == "\"" {
                    if i + 1 < chars.count && chars[i + 1] == "\"" {
                        field.append("\"")
                        i += 2
                        continue
                    } else {
                        inQuotes = false
                    }
                } else {
                    field.append(ch)
                }
            } else {
                switch ch {
                case "\"":
                    inQuotes = true
                case ",":
                    currentRow.append(field.trimmingCharacters(in: .whitespaces))
                    field = ""
                case "\r":
                    if i + 1 < chars.count && chars[i + 1] == "\n" { i += 1 }
                    currentRow.append(field.trimmingCharacters(in: .whitespaces))
                    field = ""
                    if currentRow.contains(where: { !$0.isEmpty }) { rows.append(currentRow) }
                    currentRow = []
                case "\n":
                    currentRow.append(field.trimmingCharacters(in: .whitespaces))
                    field = ""
                    if currentRow.contains(where: { !$0.isEmpty }) { rows.append(currentRow) }
                    currentRow = []
                default:
                    field.append(ch)
                }
            }
            i += 1
        }
        if !field.isEmpty || !currentRow.isEmpty {
            currentRow.append(field.trimmingCharacters(in: .whitespaces))
            if currentRow.contains(where: { !$0.isEmpty }) { rows.append(currentRow) }
        }
        return rows
    }

    func importPublicSpotifyUrl(_ rawUrl: String) async throws -> Playlist {
        if rawUrl.lowercased().contains("open.spotify.com/collection/tracks") {
            throw SpotifyImportError.message(
                "Spotify Liked Songs URLs are private. Paste copied track links into Bulk Track Links, or import an Exportify CSV / GDPR JSON file."
            )
        }
        guard let ref = Self.parseSpotifyUrl(rawUrl) else {
            throw SpotifyImportError.message("Unrecognized Spotify link. Paste a public playlist, album, or track URL or spotify: URI.")
        }
        guard let url = URL(string: "https://open.spotify.com/embed/\(ref.kind)/\(ref.id)") else {
            throw SpotifyImportError.message("Invalid Spotify embed URL.")
        }

        var req = URLRequest(url: url)
        req.timeoutInterval = 18
        req.setValue(Self.chromeUA, forHTTPHeaderField: "User-Agent")
        req.setValue("en-US,en;q=0.9", forHTTPHeaderField: "Accept-Language")

        let (data, resp) = try await session.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode),
              let html = String(data: data, encoding: .utf8) else {
            throw SpotifyImportError.message("Spotify embed request failed. Make sure the playlist is public.")
        }

        return try parseEmbedHtml(html, ref: ref)
    }

    func parseEmbedHtml(_ html: String, ref: ParsedSpotifyRef) throws -> Playlist {
        let pattern = #"<script\s+id="__NEXT_DATA__"\s+type="application/json"[^>]*>(.*?)</script>"#
        guard let match = Self.firstMatch(pattern: pattern, in: html, options: [.dotMatchesLineSeparators, .caseInsensitive]),
              match.count >= 2,
              let jsonData = match[1].data(using: .utf8),
              let root = (try? JSONSerialization.jsonObject(with: jsonData)) as? [String: Any],
              let props = root["props"] as? [String: Any],
              let pageProps = props["pageProps"] as? [String: Any],
              let state = pageProps["state"] as? [String: Any],
              let dataObj = state["data"] as? [String: Any],
              let entity = dataObj["entity"] as? [String: Any] else {
            throw SpotifyImportError.message("Could not extract track metadata from Spotify embed page.")
        }

        let coverUrl = extractCoverUrl(entity)
        let title = str(entity["name"]).ifEmpty(str(entity["title"])).ifEmpty("Spotify Import")
        let subtitle = str(entity["subtitle"]).ifEmpty("Spotify")

        let tracks: [Track]
        if ref.kind == "track" {
            let artistNames = (entity["artists"] as? [[String: Any]])?
                .compactMap { str($0["name"]).nonEmpty }
                .joined(separator: ", ")
            let albumName = str((entity["albumOfTrack"] as? [String: Any])?["name"])
            let durationMs = int64Val(entity["duration"]) ?? 0
            let uri = str(entity["uri"]).ifEmpty("spotify:track:\(ref.id)")
            let preview = str((entity["audioPreview"] as? [String: Any])?["url"])
            tracks = [
                Track(
                    id: "sp_\(ref.id)",
                    title: title,
                    artist: artistNames?.nonEmpty ?? subtitle,
                    album: albumName,
                    durationMs: durationMs,
                    image: coverUrl,
                    spotifyUri: uri,
                    previewUrl: preview,
                    source: "spotify"
                )
            ]
        } else {
            let rawList = entity["trackList"] as? [[String: Any]] ?? []
            tracks = rawList.compactMap { obj in
                let trackTitle = str(obj["title"]).ifEmpty(str(obj["name"]))
                guard !trackTitle.isEmpty else { return nil }
                let artist = str(obj["subtitle"]).ifEmpty(subtitle)
                let uri = str(obj["uri"])
                let uidFromUri = uri.contains(":") ? String(uri.split(separator: ":").last ?? "") : ""
                let uid = str(obj["uid"]).ifEmpty(uidFromUri)
                let trackId = uid.isEmpty
                    ? "trk_\(Self.sha256Short("\(artist)::\(trackTitle)::\(title)", length: 12))"
                    : "sp_\(uid)"
                let durationMs = int64Val(obj["duration"]) ?? 0
                let preview = str((obj["audioPreview"] as? [String: Any])?["url"])
                let albumName = ref.kind == "album" ? title : ""
                return Track(
                    id: trackId,
                    title: trackTitle,
                    artist: artist,
                    album: albumName,
                    durationMs: durationMs,
                    image: coverUrl,
                    spotifyUri: uri,
                    previewUrl: preview,
                    source: "spotify"
                )
            }
        }

        guard !tracks.isEmpty else {
            throw SpotifyImportError.message("No playable tracks found in this Spotify \(ref.kind).")
        }

        return Playlist(
            id: "url_\(ref.kind)_\(ref.id)",
            name: title,
            description: "Imported from public Spotify \(ref.kind)",
            owner: subtitle,
            image: coverUrl,
            origin: "spotify-url",
            tracks: tracks
        )
    }

    func importBulkTrackUrls(_ rawText: String) async throws -> BulkTrackImportResult {
        let ids = Self.extractBulkTrackIds(rawText, maxCount: 500)
        guard !ids.isEmpty else {
            throw SpotifyImportError.message("No Spotify track links or URIs found in pasted text.")
        }

        var tracks: [Track] = []
        var failed = 0
        let batchSize = 6
        var idx = 0
        while idx < ids.count {
            let slice = Array(ids[idx..<min(idx + batchSize, ids.count)])
            let batchResults: [(Int, Track?)] = await withTaskGroup(of: (Int, Track?).self) { group in
                for (offset, tid) in slice.enumerated() {
                    group.addTask {
                        let t = try? await self.importPublicSpotifyUrl("https://open.spotify.com/track/\(tid)").tracks.first
                        return (offset, t)
                    }
                }
                var out: [(Int, Track?)] = []
                for await pair in group { out.append(pair) }
                return out.sorted { $0.0 < $1.0 }
            }
            for (_, t) in batchResults {
                if let t { tracks.append(t) } else { failed += 1 }
            }
            idx += batchSize
        }

        return BulkTrackImportResult(tracks: tracks, requestedCount: ids.count, failedCount: failed)
    }

    func importExportFile(fileName: String, content: String) throws -> [Playlist] {
        let clean = content.hasPrefix("\u{FEFF}") ? String(content.dropFirst()) : content
        let trimmed = clean.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            throw SpotifyImportError.message("Selected file is empty.")
        }
        let isJson = fileName.lowercased().hasSuffix(".json") || trimmed.hasPrefix("{") || trimmed.hasPrefix("[")
        return isJson
            ? try importSpotifyGdprJson(fileName: fileName, rawJson: trimmed)
            : [try importExportifyCsv(fileName: fileName, rawContent: trimmed)]
    }

    func importExportifyCsv(fileName: String, rawContent: String) throws -> Playlist {
        let rows = Self.parseCsvRows(rawContent)
        guard rows.count >= 2 else {
            throw SpotifyImportError.message("CSV file has no track rows.")
        }

        let headers = rows[0].map { $0.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }
        func findCol(_ candidates: [String]) -> Int? {
            for cand in candidates {
                if let idx = headers.firstIndex(where: { $0 == cand || $0.contains(cand) }) {
                    return idx
                }
            }
            return nil
        }

        guard let titleIdx = findCol(["track name", "title", "song", "track"]) else {
            throw SpotifyImportError.message("CSV is missing a Track Name / Title column.")
        }
        let artistIdx = findCol(["artist name(s)", "artist name", "artists", "artist"])
        let albumIdx = findCol(["album name", "album"])
        let durationIdx = findCol(["duration (ms)", "track duration (ms)", "duration_ms", "duration"])
        let uriIdx = findCol(["track uri", "spotify uri", "uri"])
        let imageIdx = findCol(["album image url", "image url", "image"])

        let tracks: [Track] = rows.dropFirst().compactMap { row in
            guard row.indices.contains(titleIdx) else { return nil }
            let title = row[titleIdx].trimmingCharacters(in: .whitespacesAndNewlines)
            guard !title.isEmpty else { return nil }
            let artistRaw = artistIdx.flatMap { row.indices.contains($0) ? row[$0] : nil } ?? ""
            let artist = artistRaw.replacingOccurrences(of: ";", with: ", ").trimmingCharacters(in: .whitespacesAndNewlines).ifEmpty("Unknown Artist")
            let album = albumIdx.flatMap { row.indices.contains($0) ? row[$0] : nil }?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let durationMs = durationIdx.flatMap { row.indices.contains($0) ? Int64(row[$0].trimmingCharacters(in: .whitespacesAndNewlines)) : nil } ?? 0
            let uri = uriIdx.flatMap { row.indices.contains($0) ? row[$0] : nil }?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let image = imageIdx.flatMap { row.indices.contains($0) ? row[$0] : nil }?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let id = "trk_\(Self.sha256Short("\(artist)::\(title)::\(album)", length: 12))"
            return Track(id: id, title: title, artist: artist, album: album, durationMs: durationMs, image: image, spotifyUri: uri, source: "spotify")
        }

        guard !tracks.isEmpty else {
            throw SpotifyImportError.message("No valid tracks parsed from CSV.")
        }
        let cleanName = (fileName as NSString).deletingPathExtension.ifEmpty("Imported CSV Playlist")
        return Playlist(
            id: "csv_\(Self.sha256Short("\(cleanName)::\(tracks.count)::\(tracks[0].id)", length: 10))",
            name: cleanName,
            description: "Imported from Exportify CSV (\(tracks.count) tracks)",
            owner: "CSV Import",
            image: tracks.first(where: { !$0.image.isEmpty })?.image ?? "",
            origin: "spotify-csv",
            tracks: tracks
        )
    }

    func importSpotifyGdprJson(fileName: String, rawJson: String) throws -> [Playlist] {
        guard let data = rawJson.data(using: .utf8),
              let root = try? JSONSerialization.jsonObject(with: data) else {
            throw SpotifyImportError.message("Invalid JSON file.")
        }

        var out: [Playlist] = []
        if let dict = root as? [String: Any] {
            if let playlists = dict["playlists"] as? [[String: Any]] {
                for (idx, plObj) in playlists.enumerated() {
                    let name = str(plObj["name"]).ifEmpty("Spotify Playlist \(idx + 1)")
                    let items = plObj["items"] as? [[String: Any]] ?? []
                    let tracks = items.compactMap { itemObj -> Track? in
                        let trk = (itemObj["track"] as? [String: Any]) ?? itemObj
                        return parseGdprTrack(trk)
                    }
                    if !tracks.isEmpty {
                        out.append(Playlist(
                            id: "json_\(Self.sha256Short("\(name)::\(tracks.count)::\(tracks[0].id)", length: 10))",
                            name: name,
                            description: "Imported from Spotify GDPR JSON (\(tracks.count) tracks)",
                            owner: "Spotify Export",
                            origin: "spotify-json",
                            tracks: tracks
                        ))
                    }
                }
            }
            if let libTracks = dict["tracks"] as? [[String: Any]] {
                let tracks = libTracks.compactMap(parseGdprTrack)
                if !tracks.isEmpty {
                    let baseName = (fileName as NSString).deletingPathExtension.ifEmpty("Spotify Liked Songs")
                    out.append(Playlist(
                        id: "json_\(Self.sha256Short("lib::\(baseName)::\(tracks.count)", length: 10))",
                        name: baseName,
                        description: "Imported from Spotify Library JSON (\(tracks.count) tracks)",
                        owner: "Spotify Export",
                        origin: "spotify-json",
                        tracks: tracks
                    ))
                }
            }
        } else if let arr = root as? [[String: Any]] {
            let tracks = arr.compactMap(parseGdprTrack)
            if !tracks.isEmpty {
                let baseName = (fileName as NSString).deletingPathExtension.ifEmpty("Spotify JSON Import")
                out.append(Playlist(
                    id: "json_\(Self.sha256Short("arr::\(baseName)::\(tracks.count)", length: 10))",
                    name: baseName,
                    description: "Imported from JSON (\(tracks.count) tracks)",
                    owner: "JSON Import",
                    origin: "spotify-json",
                    tracks: tracks
                ))
            }
        }

        guard !out.isEmpty else {
            throw SpotifyImportError.message("No playlists or tracks found in JSON. Supported: Playlist1.json, YourLibrary.json.")
        }
        return out
    }

    private func parseGdprTrack(_ obj: [String: Any]) -> Track? {
        let title = str(obj["trackName"]).ifEmpty(str(obj["track"])).ifEmpty(str(obj["name"])).ifEmpty(str(obj["title"]))
        guard !title.isEmpty else { return nil }
        let artist = str(obj["artistName"]).ifEmpty(str(obj["artist"])).ifEmpty("Unknown Artist")
        let album = str(obj["albumName"]).ifEmpty(str(obj["album"]))
        let uri = str(obj["trackUri"]).ifEmpty(str(obj["uri"]))
        let durationMs = int64Val(obj["durationMs"]) ?? int64Val(obj["duration_ms"]) ?? 0
        return Track(
            id: "trk_\(Self.sha256Short("\(artist)::\(title)::\(album)", length: 12))",
            title: title,
            artist: artist,
            album: album,
            durationMs: durationMs,
            spotifyUri: uri,
            source: "spotify"
        )
    }

    private func extractCoverUrl(_ entity: [String: Any]) -> String {
        if let vi = entity["visualIdentity"] as? [String: Any],
           let imgs = vi["image"] as? [[String: Any]],
           let url = imgs.first?["url"] as? String, !url.isEmpty {
            return url
        }
        if let ca = entity["coverArt"] as? [String: Any],
           let srcs = ca["sources"] as? [[String: Any]],
           let url = srcs.first?["url"] as? String, !url.isEmpty {
            return url
        }
        return ""
    }

    private static func firstMatch(pattern: String, in text: String, options: NSRegularExpression.Options) -> [String]? {
        guard let regex = try? NSRegularExpression(pattern: pattern, options: options) else { return nil }
        let ns = text as NSString
        guard let m = regex.firstMatch(in: text, range: NSRange(location: 0, length: ns.length)) else { return nil }
        return (0..<m.numberOfRanges).map { idx in
            let r = m.range(at: idx)
            return r.location == NSNotFound ? "" : ns.substring(with: r)
        }
    }

    private func str(_ val: Any?) -> String {
        (val as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    }

    private func int64Val(_ val: Any?) -> Int64? {
        if let n = val as? NSNumber { return n.int64Value }
        if let s = val as? String { return Int64(s) }
        return nil
    }
}

private extension String {
    func ifEmpty(_ fallback: String) -> String { isEmpty ? fallback : self }
    var nonEmpty: String? { isEmpty ? nil : self }
}
