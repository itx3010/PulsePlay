import AVFoundation
import Combine
import Foundation
import MediaPlayer
import SwiftUI
import UIKit

@MainActor
final class PlaybackManager: ObservableObject {
    @Published var currentTrack: Track? = nil
    @Published var queue: [Track] = []
    @Published var currentIndex: Int = -1
    @Published var isPlaying: Bool = false {
        didSet {
            syncBeatLoop()
        }
    }
    @Published var isBuffering: Bool = false
    @Published var isResolving: Bool = false
    @Published var positionMs: Int64 = 0
    @Published var durationMs: Int64 = 0
    @Published var shuffleEnabled: Bool = false
    @Published var repeatMode: RepeatMode = .off
    @Published var errorMessage: String? = nil
    @Published var bitrateKbps: Int = 0
    @Published var dynamicAccent: Color? = nil

    // Beat-reactive telemetry
    @Published var beatEnergy: Double = 0
    @Published var beatScale: Double = 1.0
    @Published var beatHitCount: Int = 0
    @Published var spectrum: [Double] = Array(repeating: 0, count: 48)

    private let audioResolver: YouTubeAudioResolver
    private let store: PulseStore
    private let player = AVPlayer()

    private var timeObserver: Any?
    private var endObserver: NSObjectProtocol?
    private var itemFailedObserver: NSObjectProtocol?
    private var itemStatusObservation: NSKeyValueObservation?
    private var interruptionObserver: NSObjectProtocol?
    private var routeObserver: NSObjectProtocol?
    private var resolveTask: Task<Void, Never>?
    private var artworkTask: Task<Void, Never>?
    private var currentArtwork: MPMediaItemArtwork?
    private var beatTimer: Timer?
    private var beatPhase: Double = 0
    private var trackSeed: UInt32 = 0x811c9dc5
    private var lastBeatHitTime: Date = .distantPast
    private var isPlayingPreviewFallback: Bool = false
    private var currentResolvedVideoId: String? = nil

    var isBeatTimerActive: Bool {
        beatTimer != nil
    }

    init(audioResolver: YouTubeAudioResolver, store: PulseStore) {
        self.audioResolver = audioResolver
        self.store = store
        configureAudioSession()
        configureRemoteCommands()
        configureObservers()
    }

    deinit {
        beatTimer?.invalidate()
        itemStatusObservation?.invalidate()
        resolveTask?.cancel()
        artworkTask?.cancel()
        if let timeObserver { player.removeTimeObserver(timeObserver) }
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        if let itemFailedObserver { NotificationCenter.default.removeObserver(itemFailedObserver) }
        if let interruptionObserver { NotificationCenter.default.removeObserver(interruptionObserver) }
        if let routeObserver { NotificationCenter.default.removeObserver(routeObserver) }
    }

    private func configureAudioSession() {
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .default, options: [])
        try? session.setActive(true)
    }

    private func configureObservers() {
        let interval = CMTime(seconds: 0.25, preferredTimescale: 600)
        timeObserver = player.addPeriodicTimeObserver(forInterval: interval, queue: .main) { [weak self] time in
            Task { @MainActor [weak self] in
                guard let self else { return }
                let sec = time.seconds
                if sec.isFinite && sec >= 0 {
                    self.positionMs = Int64(sec * 1000)
                }
                if let durSec = self.player.currentItem?.duration.seconds, durSec.isFinite && durSec > 0 {
                    self.durationMs = Int64(durSec * 1000)
                }
                let playingNow = self.player.timeControlStatus == .playing
                let waitingNow = self.player.timeControlStatus == .waitingToPlayAtSpecifiedRate
                self.isPlaying = playingNow
                self.isBuffering = waitingNow
                self.updateNowPlayingPlaybackInfo()
            }
        }

        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            Task { @MainActor [weak self] in
                guard let self,
                      let endedItem = notification.object as? AVPlayerItem,
                      endedItem == self.player.currentItem else { return }
                self.handleTrackEnded()
            }
        }

        itemFailedObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemFailedToPlayToEndTime,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            let err = notification.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? NSError
            let message = err?.localizedDescription ?? "Stream failed to play to end."
            Task { @MainActor [weak self] in
                guard let self,
                      let failedItem = notification.object as? AVPlayerItem,
                      failedItem === self.player.currentItem else { return }
                self.handlePlaybackFailure(errorDescription: message)
            }
        }

        interruptionObserver = NotificationCenter.default.addObserver(
            forName: AVAudioSession.interruptionNotification,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            guard let info = notification.userInfo,
                  let typeRaw = info[AVAudioSessionInterruptionTypeKey] as? UInt,
                  let type = AVAudioSession.InterruptionType(rawValue: typeRaw) else { return }
            Task { @MainActor [weak self] in
                guard let self else { return }
                if type == .began {
                    self.player.pause()
                    self.isPlaying = false
                } else if type == .ended {
                    let optsRaw = info[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
                    if AVAudioSession.InterruptionOptions(rawValue: optsRaw).contains(.shouldResume) {
                        self.player.play()
                        self.isPlaying = true
                    }
                }
            }
        }

        routeObserver = NotificationCenter.default.addObserver(
            forName: AVAudioSession.routeChangeNotification,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            guard let info = notification.userInfo,
                  let reasonRaw = info[AVAudioSessionRouteChangeReasonKey] as? UInt,
                  let reason = AVAudioSession.RouteChangeReason(rawValue: reasonRaw),
                  reason == .oldDeviceUnavailable else { return }
            Task { @MainActor [weak self] in
                self?.player.pause()
                self?.isPlaying = false
            }
        }
    }

    private func configureRemoteCommands() {
        let rc = MPRemoteCommandCenter.shared()
        rc.playCommand.isEnabled = true
        rc.playCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in self?.play() }
            return .success
        }
        rc.pauseCommand.isEnabled = true
        rc.pauseCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in self?.pause() }
            return .success
        }
        rc.togglePlayPauseCommand.isEnabled = true
        rc.togglePlayPauseCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in self?.togglePlayPause() }
            return .success
        }
        rc.nextTrackCommand.isEnabled = true
        rc.nextTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in self?.skipNext() }
            return .success
        }
        rc.previousTrackCommand.isEnabled = true
        rc.previousTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in self?.skipPrevious() }
            return .success
        }
        rc.changePlaybackPositionCommand.isEnabled = true
        rc.changePlaybackPositionCommand.addTarget { [weak self] event in
            guard let posEvent = event as? MPChangePlaybackPositionCommandEvent,
                  posEvent.positionTime.isFinite,
                  posEvent.positionTime >= 0 else { return .commandFailed }
            Task { @MainActor [weak self] in
                self?.seekTo(ms: Int64(posEvent.positionTime * 1000))
            }
            return .success
        }
    }

    // MARK: - Queue & Transport Controls

    func playTrackList(_ tracks: [Track], startIndex: Int = 0, shuffle: Bool = false) {
        guard !tracks.isEmpty else { return }
        let safeIdx = max(0, min(startIndex, tracks.count - 1))
        queue = tracks
        currentIndex = safeIdx
        shuffleEnabled = shuffle
        errorMessage = nil
        loadAndPlay(index: safeIdx)
    }

    func addToQueue(_ track: Track) {
        guard !queue.contains(where: { $0.id == track.id }) else { return }
        queue.append(track)
    }

    func playFromQueue(index: Int) {
        guard queue.indices.contains(index) else { return }
        loadAndPlay(index: index)
    }

    func play() {
        if player.currentItem == nil, currentIndex >= 0 {
            loadAndPlay(index: currentIndex)
            return
        }
        try? AVAudioSession.sharedInstance().setActive(true)
        player.play()
        isPlaying = true
        updateNowPlayingPlaybackInfo()
    }

    func pause() {
        player.pause()
        isPlaying = false
        updateNowPlayingPlaybackInfo()
    }

    func togglePlayPause() {
        if isPlaying { pause() } else { play() }
    }

    func seekTo(ms: Int64) {
        guard durationMs > 0 else { return }
        let clamped = max(0, min(ms, durationMs))
        let seconds = Double(clamped) / 1000.0
        guard seconds.isFinite else { return }
        let target = CMTime(seconds: seconds, preferredTimescale: 600)
        player.seek(to: target, toleranceBefore: .zero, toleranceAfter: .zero)
        positionMs = clamped
        updateNowPlayingPlaybackInfo()
    }

    func skipNext() {
        guard !queue.isEmpty else { return }
        guard let nextIdx = computeNextIndex(manual: true) else { return }
        loadAndPlay(index: nextIdx)
    }

    func skipPrevious() {
        guard !queue.isEmpty else { return }
        if positionMs > 3500 {
            seekTo(ms: 0)
            return
        }
        let prev = currentIndex > 0 ? currentIndex - 1 : queue.count - 1
        loadAndPlay(index: prev)
    }

    func toggleShuffle() {
        shuffleEnabled.toggle()
    }

    func cycleRepeatMode() {
        switch repeatMode {
        case .off: repeatMode = .all
        case .all: repeatMode = .one
        case .one: repeatMode = .off
        }
    }

    private func handleTrackEnded() {
        if repeatMode == .one {
            seekTo(ms: 0)
            play()
            return
        }
        if let next = computeNextIndex(manual: false) {
            loadAndPlay(index: next)
        } else {
            isPlaying = false
            updateNowPlayingPlaybackInfo()
        }
    }

    private func computeNextIndex(manual: Bool) -> Int? {
        guard !queue.isEmpty else { return nil }
        if queue.count == 1 {
            return (repeatMode != .off || manual) ? 0 : nil
        }
        if shuffleEnabled {
            var pick = Int.random(in: 0..<queue.count)
            if pick == currentIndex { pick = (pick + 1) % queue.count }
            return pick
        }
        let next = currentIndex + 1
        if next < queue.count { return next }
        return (repeatMode == .all || manual) ? 0 : nil
    }

    private func loadAndPlay(index: Int) {
        guard queue.indices.contains(index) else { return }
        let track = queue[index]

        resolveTask?.cancel()
        currentTrack = track
        currentIndex = index
        isResolving = true
        isBuffering = true
        positionMs = 0
        durationMs = track.durationMs
        errorMessage = nil
        isPlayingPreviewFallback = false
        currentResolvedVideoId = nil
        trackSeed = fnv1a(track.id)

        loadArtworkAndAccent(for: track)
        updateNowPlayingMetadata(track: track)

        resolveTask = Task { [weak self] in
            guard let self else { return }
            do {
                let resolved = try await self.audioResolver.resolveTrack(track)
                guard !Task.isCancelled else { return }
                let durMs = resolved.durationSec > 0 ? resolved.durationSec * 1000 : track.durationMs
                self.startAVPlayer(
                    urlString: resolved.streamUrl,
                    bitrate: resolved.bitrateKbps,
                    durationMs: durMs,
                    track: track,
                    isPreviewFallback: false,
                    resolvedVideoId: resolved.videoId
                )
            } catch {
                guard !Task.isCancelled else { return }
                if Self.canFallbackToPreview(track: track, isAlreadyPlayingPreview: false) {
                    self.startAVPlayer(
                        urlString: track.previewUrl,
                        bitrate: 128,
                        durationMs: 30_000,
                        track: track,
                        isPreviewFallback: true,
                        resolvedVideoId: nil
                    )
                } else {
                    self.isResolving = false
                    self.isBuffering = false
                    self.isPlaying = false
                    self.errorMessage = error.localizedDescription
                }
            }
        }
    }

    nonisolated static func canFallbackToPreview(track: Track, isAlreadyPlayingPreview: Bool) -> Bool {
        !isAlreadyPlayingPreview && !track.previewUrl.isEmpty && URL(string: track.previewUrl) != nil
    }

    private func startAVPlayer(
        urlString: String,
        bitrate: Int,
        durationMs: Int64,
        track: Track,
        isPreviewFallback: Bool,
        resolvedVideoId: String?
    ) {
        guard let url = URL(string: urlString) else {
            isResolving = false
            isBuffering = false
            isPlaying = false
            errorMessage = "Invalid audio stream URL."
            return
        }
        try? AVAudioSession.sharedInstance().setActive(true)
        itemStatusObservation?.invalidate()
        itemStatusObservation = nil

        isPlayingPreviewFallback = isPreviewFallback
        currentResolvedVideoId = resolvedVideoId

        let asset = AVURLAsset(url: url)
        let item = AVPlayerItem(asset: asset)
        itemStatusObservation = item.observe(\.status, options: [.new]) { [weak self] observedItem, _ in
            guard observedItem.status == .failed else { return }
            let message = observedItem.error?.localizedDescription ?? "Playback failed for this stream."
            Task { @MainActor [weak self] in
                guard let self, self.player.currentItem === observedItem else { return }
                self.handlePlaybackFailure(errorDescription: message)
            }
        }

        player.replaceCurrentItem(with: item)
        player.play()

        self.isResolving = false
        self.bitrateKbps = bitrate
        self.durationMs = durationMs
        self.isPlaying = true
        self.store.recordPlayedTrack(track)
        self.updateNowPlayingMetadata(track: track)

        var upcoming: [Track] = []
        if currentIndex + 1 < queue.count { upcoming.append(queue[currentIndex + 1]) }
        if currentIndex + 2 < queue.count { upcoming.append(queue[currentIndex + 2]) }
        Task { await self.audioResolver.prefetchTracks(upcoming, maxCount: 2) }
    }

    private func handlePlaybackFailure(errorDescription: String) {
        itemStatusObservation?.invalidate()
        itemStatusObservation = nil

        guard let track = currentTrack else {
            player.pause()
            player.replaceCurrentItem(with: nil)
            isPlaying = false
            isBuffering = false
            isResolving = false
            errorMessage = errorDescription
            updateNowPlayingPlaybackInfo()
            return
        }

        let wasPreview = isPlayingPreviewFallback
        let failedVideoId = currentResolvedVideoId
        Task { await self.audioResolver.invalidateCachedStream(for: track, videoId: failedVideoId) }

        if Self.canFallbackToPreview(track: track, isAlreadyPlayingPreview: wasPreview) {
            startAVPlayer(
                urlString: track.previewUrl,
                bitrate: 128,
                durationMs: 30_000,
                track: track,
                isPreviewFallback: true,
                resolvedVideoId: nil
            )
            return
        }

        player.pause()
        player.replaceCurrentItem(with: nil)
        isPlaying = false
        isBuffering = false
        isResolving = false
        errorMessage = errorDescription
        updateNowPlayingPlaybackInfo()
    }

    // MARK: - Lock Screen / Control Center Now Playing

    private func updateNowPlayingMetadata(track: Track) {
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: track.title,
            MPMediaItemPropertyArtist: track.artist,
            MPMediaItemPropertyAlbumTitle: track.album,
            MPMediaItemPropertyPlaybackDuration: Double(max(durationMs, track.durationMs)) / 1000.0,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(positionMs) / 1000.0,
            MPNowPlayingInfoPropertyPlaybackRate: isPlaying ? 1.0 : 0.0
        ]
        if let artwork = currentArtwork {
            info[MPMediaItemPropertyArtwork] = artwork
        }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    private func updateNowPlayingPlaybackInfo() {
        guard var info = MPNowPlayingInfoCenter.default().nowPlayingInfo else { return }
        info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = Double(positionMs) / 1000.0
        info[MPMediaItemPropertyPlaybackDuration] = Double(durationMs) / 1000.0
        info[MPNowPlayingInfoPropertyPlaybackRate] = isPlaying ? 1.0 : 0.0
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    private func loadArtworkAndAccent(for track: Track) {
        artworkTask?.cancel()
        currentArtwork = nil
        guard let url = URL(string: track.image), !track.image.isEmpty else {
            dynamicAccent = nil
            return
        }
        artworkTask = Task { [weak self] in
            guard let (data, _) = try? await URLSession.shared.data(from: url),
                  let uiImage = UIImage(data: data) else { return }
            let accent = Self.extractAdaptiveAccent(from: uiImage)
            let artwork = MPMediaItemArtwork(boundsSize: uiImage.size) { _ in uiImage }
            await MainActor.run { [weak self] in
                guard let self, self.currentTrack?.id == track.id else { return }
                self.dynamicAccent = accent
                self.currentArtwork = artwork
                self.updateNowPlayingMetadata(track: track)
            }
        }
    }

    private static func extractAdaptiveAccent(from image: UIImage) -> Color? {
        guard let cg = image.cgImage else { return nil }
        let size = 24
        var pixels = [UInt8](repeating: 0, count: size * size * 4)
        let space = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: &pixels, width: size, height: size, bitsPerComponent: 8,
            bytesPerRow: size * 4, space: space,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return nil }
        ctx.draw(cg, in: CGRect(x: 0, y: 0, width: size, height: size))

        var bestScore = -1.0
        var bestColor: Color? = nil
        for i in stride(from: 0, to: pixels.count, by: 4) {
            if pixels[i + 3] < 180 { continue }
            let rf = Double(pixels[i]) / 255.0
            let gf = Double(pixels[i + 1]) / 255.0
            let bf = Double(pixels[i + 2]) / 255.0
            let maxC = max(rf, max(gf, bf))
            let minC = min(rf, min(gf, bf))
            let lum = (maxC + minC) * 0.5
            if lum < 0.24 || lum > 0.85 { continue }
            let sat = maxC == minC ? 0.0 : (maxC - minC) / (1.0 - abs(2.0 * lum - 1.0))
            if sat < 0.28 { continue }
            let score = sat * 1.6 + (1.0 - abs(lum - 0.56))
            if score > bestScore {
                bestScore = score
                bestColor = Color(red: rf, green: gf, blue: bf)
            }
        }
        return bestColor
    }

    // MARK: - Smooth 30fps Beat & 48-Band Spectrum Engine

    private func syncBeatLoop() {
        if isPlaying {
            startBeatLoop()
        } else {
            stopBeatLoop()
        }
    }

    private func startBeatLoop() {
        guard beatTimer == nil else { return }
        beatTimer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.stepBeatTelemetry()
            }
        }
    }

    private func stopBeatLoop() {
        beatTimer?.invalidate()
        beatTimer = nil
        if beatEnergy != 0 { beatEnergy = 0 }
        if beatScale != 1.0 { beatScale = 1.0 }
        if spectrum.contains(where: { $0 != 0 }) {
            spectrum = Array(repeating: 0, count: 48)
        }
    }

    private func stepBeatTelemetry() {
        if !isPlaying {
            if beatEnergy > 0.004 {
                beatEnergy *= 0.84
                if beatEnergy < 0.004 { beatEnergy = 0 }
                beatScale = 1.0 + beatEnergy * 0.032
                spectrum = spectrum.map { v in
                    let n = v * 0.80
                    return n < 0.004 ? 0 : n
                }
            }
            return
        }

        // Tempo-locked multi-harmonic envelope seeded by track ID
        let bpm = 96.0 + Double(trackSeed % 36)
        let beatsPerSec = bpm / 60.0
        beatPhase += (1.0 / 30.0) * beatsPerSec * 2.0 * Double.pi

        let kick = pow(max(0.0, sin(beatPhase)), 4.0)
        let sub = 0.5 + 0.5 * sin(beatPhase * 0.5 + Double(trackSeed & 0xF))
        let targetBass = min(1.0, 0.22 + kick * 0.58 + sub * 0.20)
        let prevEnergy = beatEnergy
        beatEnergy = beatEnergy * 0.72 + targetBass * 0.28
        beatScale = 1.0 + beatEnergy * 0.032

        let now = Date()
        if targetBass > 0.62 && (targetBass - prevEnergy) > 0.075 && now.timeIntervalSince(lastBeatHitTime) >= 0.26 {
            lastBeatHitTime = now
            beatHitCount += 1
        }

        var nextBands = [Double](repeating: 0, count: 48)
        for i in 0..<48 {
            let frac = Double(i) / 48.0
            let bassWeight = max(0.2, 1.0 - frac * 0.72)
            let wave = 0.5 + 0.5 * sin(beatPhase * (1.0 + Double(i % 5) * 0.35) + Double(i) * 0.42 + Double(trackSeed % 17))
            let raw = (0.14 + beatEnergy * 0.55 * bassWeight + wave * 0.34 * (0.4 + beatEnergy * 0.6))
            nextBands[i] = min(1.0, max(0.06, spectrum[i] * 0.58 + raw * 0.42))
        }
        spectrum = nextBands
    }

    private func fnv1a(_ text: String) -> UInt32 {
        var hash: UInt32 = 0x811c9dc5
        for scalar in text.unicodeScalars {
            hash ^= scalar.value
            hash = hash &* 0x01000193
        }
        return hash
    }
}
