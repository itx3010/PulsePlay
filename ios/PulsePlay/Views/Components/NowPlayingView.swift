import SwiftUI

struct NowPlayingView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager
    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    @State private var showVisualizer: Bool = false
    @State private var showQueue: Bool = false
    @State private var ringPulse: Bool = false

    var body: some View {
        let theme = vm.currentTheme
        let accent = playback.dynamicAccent ?? theme.accent

        ZStack {
            LiveThemeBackdrop(
                theme: theme,
                beatEnergy: playback.beatEnergy,
                motionEnabled: store.settings.liveMotionEnabled && !reduceMotion,
                dynamicAccent: playback.dynamicAccent
            )

            Color.black.opacity(0.36).ignoresSafeArea()

            VStack(spacing: 16) {
                topBar(theme: theme, accent: accent)

                if let track = playback.currentTrack {
                    Spacer(minLength: 4)

                    if showVisualizer {
                        visualizerStage(track: track, theme: theme, accent: accent)
                    } else {
                        artworkStage(track: track, theme: theme, accent: accent)
                    }

                    Spacer(minLength: 4)

                    metadataRow(track: track, theme: theme, accent: accent)

                    scrubberSection(track: track, theme: theme, accent: accent)

                    transportControls(theme: theme, accent: accent)

                    bottomUtilityBar(track: track, theme: theme, accent: accent)
                } else {
                    Spacer()
                    PulseEmptyState(
                        icon: "music.note",
                        title: "Nothing Playing",
                        message: "Pick a track from Home, Search, or your Library to start listening.",
                        theme: theme
                    )
                    Spacer()
                }
            }
            .padding(.horizontal, 22)
            .padding(.top, 12)
            .padding(.bottom, 22)
        }
        .sheet(isPresented: $showQueue) {
            queueSheet(theme: theme, accent: accent)
                .presentationDetents([.medium, .large])
                .presentationDragIndicator(.visible)
        }
        .onChange(of: playback.beatHitCount) { _ in
            guard store.settings.liveMotionEnabled && !reduceMotion else { return }
            ringPulse = false
            withAnimation(.easeOut(duration: 0.42)) {
                ringPulse = true
            }
        }
    }

    private func topBar(theme: PulseThemeSpec, accent: Color) -> some View {
        HStack {
            Button {
                dismiss()
            } label: {
                Image(systemName: "chevron.down")
                    .font(.system(size: 18, weight: .bold))
                    .foregroundStyle(theme.textPrimary)
                    .frame(width: 38, height: 38)
                    .background(theme.bgElevated)
                    .clipShape(Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Close Now Playing")

            Spacer()

            VStack(spacing: 2) {
                Text("NOW PLAYING")
                    .font(.system(size: 10, weight: .bold))
                    .tracking(1.4)
                    .foregroundStyle(theme.textMuted)
                if playback.bitrateKbps > 0 {
                    Text("\(playback.bitrateKbps) kbps AAC")
                        .font(.system(size: 11, weight: .semibold).monospacedDigit())
                        .foregroundStyle(accent)
                }
            }

            Spacer()

            Button {
                withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
                    showVisualizer.toggle()
                }
            } label: {
                Image(systemName: showVisualizer ? "square.stack.fill" : "waveform.path.ecg")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(showVisualizer ? theme.accentFg : theme.textPrimary)
                    .frame(width: 38, height: 38)
                    .background(showVisualizer ? accent : theme.bgElevated)
                    .clipShape(Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(showVisualizer ? "Show album art" : "Show live spectrum visualizer")
        }
    }

    private func artworkStage(track: Track, theme: PulseThemeSpec, accent: Color) -> some View {
        ZStack {
            if store.settings.liveMotionEnabled && !reduceMotion && playback.isPlaying {
                Circle()
                    .stroke(accent.opacity(ringPulse ? 0.0 : 0.45), lineWidth: 2.5)
                    .frame(width: 268, height: 268)
                    .scaleEffect(ringPulse ? 1.24 : 0.96)

                Circle()
                    .fill(accent.opacity(0.16 + playback.beatEnergy * 0.18))
                    .frame(width: 280, height: 280)
                    .blur(radius: 42)
            }

            ArtworkImage(urlString: track.image, cornerRadius: 22, theme: theme)
                .frame(width: 284, height: 284)
                .overlay(
                    RoundedRectangle(cornerRadius: 22, style: .continuous)
                        .stroke(accent.opacity(0.35), lineWidth: 1)
                )
                .shadow(color: accent.opacity(0.24), radius: 24, y: 12)
                .scaleEffect(store.settings.liveMotionEnabled && !reduceMotion ? playback.beatScale : 1.0)
                .animation(.easeOut(duration: 0.12), value: playback.beatScale)
        }
        .frame(height: 300)
    }

    private func visualizerStage(track: Track, theme: PulseThemeSpec, accent: Color) -> some View {
        VStack(spacing: 16) {
            HStack(spacing: 12) {
                ArtworkImage(urlString: track.image, cornerRadius: 12, theme: theme)
                    .frame(width: 58, height: 58)
                VStack(alignment: .leading, spacing: 3) {
                    Text("LIVE PULSE SPECTRUM")
                        .font(.system(size: 10, weight: .bold))
                        .tracking(1.2)
                        .foregroundStyle(accent)
                    Text("48-Band Reactive Engine")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(theme.textSecondary)
                }
                Spacer()
            }

            PulseSpectrumVisualizer(
                bands: playback.spectrum,
                accent: accent,
                secondary: theme.secondary
            )
            .frame(height: 186)
        }
        .padding(18)
        .frame(height: 300)
        .background(theme.bgPanel)
        .clipShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 22, style: .continuous)
                .stroke(accent.opacity(0.28), lineWidth: 1)
        )
    }

    private func metadataRow(track: Track, theme: PulseThemeSpec, accent: Color) -> some View {
        HStack(alignment: .center, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text(track.title)
                    .font(.system(size: 22, weight: .bold))
                    .tracking(-0.3)
                    .foregroundStyle(theme.textPrimary)
                    .lineLimit(1)

                Button {
                    dismiss()
                    vm.navigate(.artist(id: track.artistId, name: track.artist))
                } label: {
                    HStack(spacing: 4) {
                        Text(track.artist)
                            .font(.system(size: 15, weight: .medium))
                            .foregroundStyle(theme.textSecondary)
                            .lineLimit(1)
                        Image(systemName: "chevron.right")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(theme.textMuted)
                    }
                }
                .buttonStyle(.plain)

                if let err = playback.errorMessage {
                    Text(err)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(theme.danger)
                        .lineLimit(2)
                }
            }

            Spacer(minLength: 8)

            Button {
                vm.toggleLike(track)
            } label: {
                Image(systemName: vm.isLiked(track) ? "heart.fill" : "heart")
                    .font(.system(size: 22, weight: .semibold))
                    .foregroundStyle(vm.isLiked(track) ? accent : theme.textSecondary)
                    .frame(width: 44, height: 44)
                    .background(theme.bgElevated)
                    .clipShape(Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(vm.isLiked(track) ? "Remove from Liked Songs" : "Add to Liked Songs")
        }
    }

    private func scrubberSection(track: Track, theme: PulseThemeSpec, accent: Color) -> some View {
        let total = max(playback.durationMs, track.durationMs)
        let frac = total > 0 ? Double(playback.positionMs) / Double(total) : 0

        return VStack(spacing: 6) {
            HeartbeatWaveformScrubber(
                seed: track.id,
                progress: frac,
                beatEnergy: playback.beatEnergy,
                accent: accent,
                trackColor: theme.strokeStrong
            ) { newFraction in
                let targetMs = Int64(newFraction * Double(max(total, 1)))
                playback.seekTo(ms: targetMs)
            }

            HStack {
                Text(formatDurationMs(playback.positionMs))
                    .font(.system(size: 12, weight: .medium).monospacedDigit())
                    .foregroundStyle(theme.textSecondary)
                Spacer()
                Text(formatDurationMs(total))
                    .font(.system(size: 12, weight: .medium).monospacedDigit())
                    .foregroundStyle(theme.textSecondary)
            }
        }
    }

    private func transportControls(theme: PulseThemeSpec, accent: Color) -> some View {
        HStack(spacing: 0) {
            Button {
                playback.toggleShuffle()
            } label: {
                Image(systemName: "shuffle")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundStyle(playback.shuffleEnabled ? accent : theme.textMuted)
                    .frame(width: 44, height: 44)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Shuffle")

            Spacer()

            Button {
                playback.skipPrevious()
            } label: {
                Image(systemName: "backward.end.fill")
                    .font(.system(size: 26, weight: .bold))
                    .foregroundStyle(theme.textPrimary)
                    .frame(width: 52, height: 52)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Previous track")

            Spacer()

            Button {
                playback.togglePlayPause()
            } label: {
                ZStack {
                    Circle()
                        .fill(accent)
                        .frame(width: 68, height: 68)
                        .shadow(color: accent.opacity(0.42), radius: 16, y: 6)
                    if playback.isResolving || playback.isBuffering {
                        ProgressView()
                            .tint(theme.accentFg)
                    } else {
                        Image(systemName: playback.isPlaying ? "pause.fill" : "play.fill")
                            .font(.system(size: 26, weight: .bold))
                            .foregroundStyle(theme.accentFg)
                            .offset(x: playback.isPlaying ? 0 : 2)
                    }
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel(playback.isPlaying ? "Pause" : "Play")

            Spacer()

            Button {
                playback.skipNext()
            } label: {
                Image(systemName: "forward.end.fill")
                    .font(.system(size: 26, weight: .bold))
                    .foregroundStyle(theme.textPrimary)
                    .frame(width: 52, height: 52)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Next track")

            Spacer()

            Button {
                playback.cycleRepeatMode()
            } label: {
                Image(systemName: playback.repeatMode == .one ? "repeat.1" : "repeat")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundStyle(playback.repeatMode == .off ? theme.textMuted : accent)
                    .frame(width: 44, height: 44)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Repeat mode")
        }
    }

    private func bottomUtilityBar(track: Track, theme: PulseThemeSpec, accent: Color) -> some View {
        HStack {
            Button {
                dismiss()
                vm.navigate(.artist(id: track.artistId, name: track.artist))
            } label: {
                Label("Artist", systemImage: "person.wave.2")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(theme.textSecondary)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(theme.bgElevated)
                    .clipShape(Capsule())
            }
            .buttonStyle(.plain)

            Spacer()

            Button {
                showQueue = true
            } label: {
                Label("Queue (\(playback.queue.count))", systemImage: "list.bullet")
                    .font(.system(size: 13, weight: .semibold).monospacedDigit())
                    .foregroundStyle(theme.textPrimary)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .background(theme.bgElevated)
                    .clipShape(Capsule())
                    .overlay(Capsule().stroke(theme.stroke, lineWidth: 1))
            }
            .buttonStyle(.plain)
        }
    }

    private func queueSheet(theme: PulseThemeSpec, accent: Color) -> some View {
        NavigationStack {
            ZStack {
                theme.bgOuter.ignoresSafeArea()
                if playback.queue.isEmpty {
                    PulseEmptyState(
                        icon: "list.bullet",
                        title: "Queue is Empty",
                        message: "Play a mix, album, or playlist to fill your queue.",
                        theme: theme
                    )
                } else {
                    ScrollView {
                        LazyVStack(spacing: 4) {
                            ForEach(Array(playback.queue.enumerated()), id: \.offset) { idx, item in
                                TrackRow(
                                    track: item,
                                    indexNumber: idx + 1,
                                    isCurrent: idx == playback.currentIndex,
                                    isPlaying: playback.isPlaying && idx == playback.currentIndex,
                                    isLiked: vm.isLiked(item),
                                    theme: theme,
                                    onTap: {
                                        playback.playFromQueue(index: idx)
                                    },
                                    onToggleLike: { vm.toggleLike(item) },
                                    onAddToQueue: { vm.addToQueue(item) }
                                )
                            }
                        }
                        .padding(14)
                    }
                }
            }
            .navigationTitle("Up Next")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { showQueue = false }
                        .foregroundStyle(accent)
                }
            }
        }
    }
}
