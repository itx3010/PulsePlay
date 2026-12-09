import SwiftUI

struct MiniPlayerBar: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    let theme: PulseThemeSpec

    var body: some View {
        if let track = playback.currentTrack {
            let accent = playback.dynamicAccent ?? theme.accent
            let progress = playback.durationMs > 0
                ? max(0, min(1, Double(playback.positionMs) / Double(playback.durationMs)))
                : 0

            VStack(spacing: 0) {
                HStack(spacing: 12) {
                    ArtworkImage(urlString: track.image, cornerRadius: 8, theme: theme)
                        .frame(width: 44, height: 44)
                        .scaleEffect(playback.beatScale)

                    VStack(alignment: .leading, spacing: 2) {
                        Text(track.title)
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(theme.textPrimary)
                            .lineLimit(1)

                        HStack(spacing: 5) {
                            if playback.isResolving {
                                Text("Resolving audio...")
                                    .font(.system(size: 11, weight: .medium))
                                    .foregroundStyle(accent)
                            } else if let err = playback.errorMessage {
                                Text(err)
                                    .font(.system(size: 11, weight: .medium))
                                    .foregroundStyle(theme.danger)
                                    .lineLimit(1)
                            } else {
                                Text(track.artist)
                                    .font(.system(size: 12))
                                    .foregroundStyle(theme.textSecondary)
                                    .lineLimit(1)
                            }
                        }
                    }

                    Spacer(minLength: 4)

                    Button {
                        vm.toggleLike(track)
                    } label: {
                        Image(systemName: vm.isLiked(track) ? "heart.fill" : "heart")
                            .font(.system(size: 17, weight: .medium))
                            .foregroundStyle(vm.isLiked(track) ? accent : theme.textSecondary)
                            .frame(width: 34, height: 34)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Like track")

                    Button {
                        playback.togglePlayPause()
                    } label: {
                        ZStack {
                            if playback.isResolving || playback.isBuffering {
                                ProgressView()
                                    .tint(theme.textPrimary)
                            } else {
                                Image(systemName: playback.isPlaying ? "pause.fill" : "play.fill")
                                    .font(.system(size: 18, weight: .bold))
                                    .foregroundStyle(theme.textPrimary)
                            }
                        }
                        .frame(width: 36, height: 36)
                        .background(theme.bgElevated)
                        .clipShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(playback.isPlaying ? "Pause" : "Play")

                    Button {
                        playback.skipNext()
                    } label: {
                        Image(systemName: "forward.fill")
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(theme.textSecondary)
                            .frame(width: 30, height: 34)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Next track")
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 9)

                GeometryReader { geo in
                    ZStack(alignment: .leading) {
                        Rectangle().fill(theme.stroke)
                        Rectangle()
                            .fill(accent)
                            .frame(width: geo.size.width * CGFloat(progress))
                    }
                }
                .frame(height: 2.5)
            }
            .background(theme.bgPanel.opacity(0.95))
            .background(.ultraThinMaterial)
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .stroke(accent.opacity(0.32), lineWidth: 1)
            )
            .contentShape(Rectangle())
            .onTapGesture {
                vm.isNowPlayingPresented = true
            }
            .padding(.horizontal, 12)
        }
    }
}
