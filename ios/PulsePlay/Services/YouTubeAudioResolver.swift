import Foundation

enum YouTubeResolveError: LocalizedError {
    case message(String)
    var errorDescription: String? {
        switch self {
        case .message(let s): return s
        }
    }
}

/// Standalone on-device YouTube audio resolver using direct InnerTube Search & Player APIs
/// (IOS + ANDROID_VR + TVHTML5 fallback clients) with TTL stream cache, persistent yt-map,
/// smart candidate scoring, inflight deduplication, and queue prefetching. No PC or yt-dlp needed.
actor YouTubeAudioResolver {
    private let store: PulseStore
    private let session: URLSession

    private var ytMap: [String: String] = [:]
    private var streamCache: [String: ResolvedAudioStream] = [:]
    private var inflight: [String: Task<ResolvedAudioStream, Error>] = [:]

    private let maxYtMap = 2000
    private let maxStreamCache = 500

    init(store: PulseStore, session: URLSession = .shared) {
        self.store = store
        self.session = session
        let snapshot = store.readAudioCache()
        self.ytMap = snapshot.ytMap
        let nowMs = Int64(Date().timeIntervalSince1970 * 1000)
        self.streamCache = snapshot.streamCache.filter { $0.value.expiresAtMs > nowMs }
    }

    // MARK: - Pure Static Helpers (Unit Tested)

    nonisolated static func normalizeKey(_ input: String) -> String {
        let strippedParens = input.replacingOccurrences(
            of: #"(\([^)]*\)|\[[^\]]*\])"#,
            with: " ",
            options: .regularExpression
        )
        let folded = strippedParens.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: .current)
        let alnum = folded.replacingOccurrences(
            of: #"[^\p{L}\p{N}]+"#,
            with: " ",
            options: .regularExpression
        )
        return alnum.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    nonisolated static func makeLookupKey(artist: String, title: String) -> String {
        var primary = artist
        for sep in [",", "&", "feat.", "ft."] {
            if let r = primary.range(of: sep, options: .caseInsensitive) {
                primary = String(primary[..<r.lowerBound])
            }
        }
        return "\(normalizeKey(primary))::\(normalizeKey(title))"
    }

    nonisolated static func extractVideoId(_ urlOrId: String) -> String? {
        let trimmed = urlOrId.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.range(of: #"^[A-Za-z0-9_-]{11}$"#, options: .regularExpression) != nil {
            return trimmed
        }
        guard let regex = try? NSRegularExpression(pattern: #"(?:v=|youtu\.be/|shorts/|embed/)([A-Za-z0-9_-]{11})"#) else {
            return nil
        }
        let ns = trimmed as NSString
        guard let match = regex.firstMatch(in: trimmed, range: NSRange(location: 0, length: ns.length)),
              match.numberOfRanges >= 2 else { return nil }
        return ns.substring(with: match.range(at: 1))
    }

    nonisolated static func parseStreamExpiryMs(_ streamUrl: String, nowMs: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) -> Int64 {
        let safetyMarginMs: Int64 = 5 * 60 * 1000
        let defaultTtlMs: Int64 = 3 * 60 * 60 * 1000
        if let regex = try? NSRegularExpression(pattern: #"[?&]expire=(\d{9,12})"#) {
            let ns = streamUrl as NSString
            if let m = regex.firstMatch(in: streamUrl, range: NSRange(location: 0, length: ns.length)),
               m.numberOfRanges >= 2,
               let sec = Int64(ns.substring(with: m.range(at: 1))),
               sec * 1000 > nowMs + safetyMarginMs {
                return sec * 1000 - safetyMarginMs
            }
        }
        return nowMs + defaultTtlMs
    }

    nonisolated static func parseDurationLabelSeconds(_ label: String) -> Int64 {
        let parts = label.trimmingCharacters(in: .whitespacesAndNewlines)
            .split(separator: ":")
            .compactMap { Int64($0) }
        switch parts.count {
        case 2: return parts[0] * 60 + parts[1]
        case 3: return parts[0] * 3600 + parts[1] * 60 + parts[2]
        default: return 0
        }
    }

    nonisolated static func scoreCandidate(
        candidateTitle: String,
        candidateUploader: String,
        candidateDurationSec: Int64,
        targetArtist: String,
        targetTitle: String,
        targetDurationMs: Int64
    ) -> Int {
        let normCand = normalizeKey(candidateTitle)
        let normUploader = normalizeKey(candidateUploader)
        let normTitle = normalizeKey(targetTitle)
        let primaryArtist = targetArtist.split(separator: ",").first.map(String.init) ?? targetArtist
        let normArtist = normalizeKey(primaryArtist)

        var score = 0
        if !normTitle.isEmpty && normCand.contains(normTitle) { score += 35 }
        if !normArtist.isEmpty && (normCand.contains(normArtist) || normUploader.contains(normArtist)) { score += 25 }
        if candidateUploader.localizedCaseInsensitiveContains(" - Topic") { score += 18 }
        if candidateTitle.localizedCaseInsensitiveContains("official audio") {
            score += 14
        } else if candidateTitle.localizedCaseInsensitiveContains("audio") {
            score += 6
        }

        let lowerTitle = candidateTitle.lowercased()
        if lowerTitle.contains("shorts") || (candidateDurationSec > 0 && candidateDurationSec < 45 && targetDurationMs > 60_000) {
            score -= 40
        }
        if !targetTitle.localizedCaseInsensitiveContains("live") && lowerTitle.contains("live") { score -= 8 }
        if !targetTitle.localizedCaseInsensitiveContains("cover") && lowerTitle.contains("cover") { score -= 18 }
        if !targetTitle.localizedCaseInsensitiveContains("karaoke") && lowerTitle.contains("karaoke") { score -= 30 }
        if !targetTitle.localizedCaseInsensitiveContains("slowed") && lowerTitle.contains("slowed") { score -= 22 }
        if !targetTitle.localizedCaseInsensitiveContains("sped up") && lowerTitle.contains("sped up") { score -= 22 }

        if targetDurationMs > 0 && candidateDurationSec > 0 {
            let diff = abs(candidateDurationSec - (targetDurationMs / 1000))
            if diff <= 4 { score += 25 }
            else if diff <= 12 { score += 14 }
            else if diff <= 25 { score += 4 }
            else if diff > 90 { score -= 25 }
        }
        return score
    }

    // MARK: - Cache Management

    func cacheStats() -> (Int, Int) {
        (ytMap.count, streamCache.count)
    }

    func clearCaches() {
        ytMap.removeAll()
        streamCache.removeAll()
        persistCache()
    }

    func invalidateCachedStream(for track: Track, videoId: String? = nil) {
        var didChange = false
        let lookupKey = !track.youtubeId.isEmpty
            ? "yt::\(track.youtubeId)"
            : Self.makeLookupKey(artist: track.artist, title: track.title)

        if streamCache.removeValue(forKey: lookupKey) != nil {
            didChange = true
        }
        if let videoId, !videoId.isEmpty {
            if streamCache.removeValue(forKey: "yt::\(videoId)") != nil {
                didChange = true
            }
            let matchingKeys = streamCache.filter { $0.value.videoId == videoId }.map(\.key)
            for key in matchingKeys {
                streamCache.removeValue(forKey: key)
                didChange = true
            }
        }
        if didChange {
            persistCache()
        }
    }

    private func persistCache() {
        let nowMs = Int64(Date().timeIntervalSince1970 * 1000)
        let live = streamCache.filter { $0.value.expiresAtMs > nowMs }
        store.writeAudioCache(AudioCacheSnapshot(ytMap: ytMap, streamCache: live))
    }

    // MARK: - Resolution & Prefetching

    func resolveTrack(_ track: Track) async throws -> ResolvedAudioStream {
        let lookupKey = !track.youtubeId.isEmpty
            ? "yt::\(track.youtubeId)"
            : Self.makeLookupKey(artist: track.artist, title: track.title)

        let nowMs = Int64(Date().timeIntervalSince1970 * 1000)
        if let cached = streamCache[lookupKey], cached.expiresAtMs > nowMs {
            return cached
        }
        streamCache.removeValue(forKey: lookupKey)

        if let existingTask = inflight[lookupKey] {
            return try await existingTask.value
        }

        let task = Task<ResolvedAudioStream, Error> {
            let videoId = try await self.resolveVideoId(for: track, lookupKey: lookupKey)
            return try await self.extractAudioStream(videoId: videoId)
        }
        inflight[lookupKey] = task

        do {
            let stream = try await task.value
            inflight.removeValue(forKey: lookupKey)
            streamCache[lookupKey] = stream
            if streamCache.count > maxStreamCache {
                let stale = streamCache.sorted { $0.value.expiresAtMs < $1.value.expiresAtMs }.prefix(50).map(\.key)
                stale.forEach { streamCache.removeValue(forKey: $0) }
            }
            persistCache()
            return stream
        } catch {
            inflight.removeValue(forKey: lookupKey)
            throw error
        }
    }

    func prefetchTracks(_ tracks: [Track], maxCount: Int = 2) {
        let batch = Array(tracks.prefix(maxCount))
        guard !batch.isEmpty else { return }
        Task {
            for track in batch {
                _ = try? await self.resolveTrack(track)
            }
        }
    }

    // MARK: - InnerTube Search (also used as Catalog Search fallback)

    private struct VideoCandidate {
        let videoId: String
        let title: String
        let uploader: String
        let durationSec: Int64
        let thumbnailUrl: String
    }

    func searchTracks(query: String, limit: Int = 12) async -> [Track] {
        let clean = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return [] }
        let candidates = (try? await innerTubeSearch(query: clean, limit: limit)) ?? []
        return candidates.map { c in
            Track(
                id: "yt_\(c.videoId)",
                title: c.title,
                artist: c.uploader.replacingOccurrences(of: " - Topic", with: "").isEmpty ? "YouTube" : c.uploader.replacingOccurrences(of: " - Topic", with: ""),
                durationMs: c.durationSec * 1000,
                image: c.thumbnailUrl,
                youtubeId: c.videoId,
                source: "youtube"
            )
        }
    }

    private func resolveVideoId(for track: Track, lookupKey: String) async throws -> String {
        if let direct = Self.extractVideoId(track.youtubeId) { return direct }
        if let mapped = ytMap[lookupKey], Self.extractVideoId(mapped) != nil { return mapped }

        let query = "\(track.artist) - \(track.title) audio".trimmingCharacters(in: .whitespacesAndNewlines)
        let candidates = try await innerTubeSearch(query: query, limit: 6)
        guard !candidates.isEmpty else {
            throw YouTubeResolveError.message("No matching YouTube audio found for \"\(track.title)\".")
        }

        let best = candidates.max { a, b in
            Self.scoreCandidate(
                candidateTitle: a.title, candidateUploader: a.uploader, candidateDurationSec: a.durationSec,
                targetArtist: track.artist, targetTitle: track.title, targetDurationMs: track.durationMs
            ) < Self.scoreCandidate(
                candidateTitle: b.title, candidateUploader: b.uploader, candidateDurationSec: b.durationSec,
                targetArtist: track.artist, targetTitle: track.title, targetDurationMs: track.durationMs
            )
        } ?? candidates[0]

        ytMap[lookupKey] = best.videoId
        if ytMap.count > maxYtMap {
            for k in Array(ytMap.keys.prefix(200)) { ytMap.removeValue(forKey: k) }
        }
        return best.videoId
    }

    private func innerTubeSearch(query: String, limit: Int) async throws -> [VideoCandidate] {
        guard let url = URL(string: "https://www.youtube.com/youtubei/v1/search?prettyPrint=false") else {
            return []
        }
        let body: [String: Any] = [
            "context": [
                "client": [
                    "clientName": "WEB",
                    "clientVersion": "2.20250101.00.00",
                    "hl": "en",
                    "gl": "US"
                ]
            ],
            "query": query
        ]
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = 10
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36", forHTTPHeaderField: "User-Agent")
        req.httpBody = try JSONSerialization.data(withJSONObject: body)

        let (data, resp) = try await session.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode),
              let root = try? JSONSerialization.jsonObject(with: data) else {
            return []
        }

        var found: [VideoCandidate] = []
        var seen = Set<String>()
        collectVideoRenderers(from: root, into: &found, seen: &seen, limit: limit)
        return found
    }

    private func collectVideoRenderers(from node: Any, into out: inout [VideoCandidate], seen: inout Set<String>, limit: Int) {
        if out.count >= limit { return }
        if let dict = node as? [String: Any] {
            if let vr = dict["videoRenderer"] as? [String: Any],
               let vid = vr["videoId"] as? String,
               Self.extractVideoId(vid) != nil,
               seen.insert(vid).inserted {
                let title = extractText(vr["title"])
                let uploader = extractText(vr["ownerText"])
                let lengthLabel = extractText(vr["lengthText"])
                let durSec = Self.parseDurationLabelSeconds(lengthLabel)
                let thumb = ((vr["thumbnail"] as? [String: Any])?["thumbnails"] as? [[String: Any]])?.last?["url"] as? String
                    ?? "https://i.ytimg.com/vi/\(vid)/hqdefault.jpg"
                if !title.isEmpty {
                    out.append(VideoCandidate(videoId: vid, title: title, uploader: uploader, durationSec: durSec, thumbnailUrl: thumb))
                }
                return
            }
            for (_, v) in dict {
                collectVideoRenderers(from: v, into: &out, seen: &seen, limit: limit)
                if out.count >= limit { return }
            }
        } else if let arr = node as? [Any] {
            for item in arr {
                collectVideoRenderers(from: item, into: &out, seen: &seen, limit: limit)
                if out.count >= limit { return }
            }
        }
    }

    private func extractText(_ node: Any?) -> String {
        guard let dict = node as? [String: Any] else { return "" }
        if let simple = dict["simpleText"] as? String { return simple }
        if let runs = dict["runs"] as? [[String: Any]] {
            return runs.compactMap { $0["text"] as? String }.joined()
        }
        return ""
    }

    // MARK: - Multi-Client Direct Audio Extraction (AVPlayer-Native M4A / HLS)

    private struct ClientProfile {
        let name: String
        let version: String
        let userAgent: String
        let extraClientFields: [String: Any]
    }

    private func extractAudioStream(videoId: String) async throws -> ResolvedAudioStream {
        let profiles: [ClientProfile] = [
            ClientProfile(
                name: "IOS",
                version: "19.45.4",
                userAgent: "com.google.ios.youtube/19.45.4 (iPhone16,2; U; CPU iOS 18_1_0 like Mac OS X)",
                extraClientFields: [
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iPhone",
                    "osVersion": "18.1.0.22B83",
                    "hl": "en",
                    "gl": "US"
                ]
            ),
            ClientProfile(
                name: "ANDROID_VR",
                version: "1.60.19",
                userAgent: "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
                extraClientFields: [
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "osName": "Android",
                    "osVersion": "12L",
                    "androidSdkVersion": 32,
                    "hl": "en",
                    "gl": "US"
                ]
            ),
            ClientProfile(
                name: "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
                version: "2.0",
                userAgent: "Mozilla/5.0 (SMART-TV; Linux; Tizen 6.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/94.0.4606.31 TV Safari/537.36",
                extraClientFields: ["hl": "en", "gl": "US"]
            )
        ]

        var lastError: String = "No direct audio stream available"
        for profile in profiles {
            if let resolved = try? await queryInnerTubePlayer(videoId: videoId, profile: profile) {
                return resolved
            } else {
                lastError = "InnerTube \(profile.name) returned no direct audio stream"
            }
        }
        throw YouTubeResolveError.message("\(lastError) for video \(videoId).")
    }

    private func queryInnerTubePlayer(videoId: String, profile: ClientProfile) async throws -> ResolvedAudioStream? {
        guard let url = URL(string: "https://www.youtube.com/youtubei/v1/player?prettyPrint=false") else { return nil }
        var clientObj: [String: Any] = [
            "clientName": profile.name,
            "clientVersion": profile.version
        ]
        for (k, v) in profile.extraClientFields { clientObj[k] = v }

        var context: [String: Any] = ["client": clientObj]
        if profile.name == "TVHTML5_SIMPLY_EMBEDDED_PLAYER" {
            context["thirdParty"] = ["embedUrl": "https://www.youtube.com/"]
        }

        let payload: [String: Any] = [
            "videoId": videoId,
            "context": context,
            "contentCheckOk": true,
            "racyCheckOk": true
        ]

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = 12
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(profile.userAgent, forHTTPHeaderField: "User-Agent")
        req.httpBody = try JSONSerialization.data(withJSONObject: payload)

        let (data, resp) = try await session.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode),
              let root = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let streamingData = root["streamingData"] as? [String: Any] else {
            return nil
        }

        let details = root["videoDetails"] as? [String: Any]
        let title = details?["title"] as? String ?? ""
        let durationSec = Int64(details?["lengthSeconds"] as? String ?? "") ?? 0

        // Prefer native iOS AVPlayer-compatible audio/mp4 (AAC M4A) adaptive streams with highest bitrate
        let adaptive = streamingData["adaptiveFormats"] as? [[String: Any]] ?? []
        let mp4Audio = adaptive.compactMap { fmt -> (url: String, bitrate: Int, mime: String)? in
            guard let url = fmt["url"] as? String, !url.isEmpty,
                  let mime = fmt["mimeType"] as? String,
                  mime.lowercased().hasPrefix("audio/mp4") else { return nil }
            let bitrate = (fmt["averageBitrate"] as? Int) ?? (fmt["bitrate"] as? Int) ?? 128_000
            return (url, bitrate, mime)
        }.max { $0.bitrate < $1.bitrate }

        if let best = mp4Audio {
            return ResolvedAudioStream(
                videoId: videoId,
                streamUrl: best.url,
                mimeType: "audio/mp4",
                bitrateKbps: max(64, best.bitrate / 1000),
                durationSec: durationSec,
                title: title,
                expiresAtMs: Self.parseStreamExpiryMs(best.url)
            )
        }

        // iOS AVPlayer also natively decodes YouTube HLS manifests seamlessly
        if let hls = streamingData["hlsManifestUrl"] as? String, !hls.isEmpty {
            return ResolvedAudioStream(
                videoId: videoId,
                streamUrl: hls,
                mimeType: "application/x-mpegURL",
                bitrateKbps: 128,
                durationSec: durationSec,
                title: title,
                expiresAtMs: Self.parseStreamExpiryMs(hls)
            )
        }

        // Fallback to combined mp4 format if adaptive audio-only wasn't present
        let formats = streamingData["formats"] as? [[String: Any]] ?? []
        if let fallback = formats.first(where: { ($0["url"] as? String)?.isEmpty == false }),
           let streamUrl = fallback["url"] as? String {
            return ResolvedAudioStream(
                videoId: videoId,
                streamUrl: streamUrl,
                mimeType: "video/mp4",
                bitrateKbps: 128,
                durationSec: durationSec,
                title: title,
                expiresAtMs: Self.parseStreamExpiryMs(streamUrl)
            )
        }

        return nil
    }
}
