import SwiftUI

// MARK: - Deterministic FNV-1a Heartbeat Waveform Generator (Unit Tested)

func generateHeartbeatWaveform(seed: String, barCount: Int = 72) -> [Double] {
    guard barCount > 0 else { return [] }
    var h: UInt32 = 0x811c9dc5
    for scalar in seed.unicodeScalars {
        h ^= scalar.value
        h = h &* 0x01000193
    }

    var out: [Double] = []
    out.reserveCapacity(barCount)
    for i in 0..<barCount {
        h ^= UInt32(i) &+ 0x9e3779b9
        h = h &* 0x01000193
        let raw = Double(h & 0xFFFF) / 65535.0
        let pos = Double(i) / Double(max(1, barCount - 1))
        let envelope = 0.55 + 0.45 * sin(pos * Double.pi)
        let pulse = (i % 6 == 0) ? 0.16 : 0.0
        let height = min(1.0, max(0.16, (0.20 + raw * 0.68) * envelope + pulse))
        out.append(height)
    }
    return out
}

func formatDurationMs(_ ms: Int64) -> String {
    let totalSec = max(0, Int(ms / 1000))
    let mins = totalSec / 60
    let secs = totalSec % 60
    return String(format: "%d:%02d", mins, secs)
}

func formatCompactNumber(_ value: Int64) -> String {
    if value >= 1_000_000 {
        return String(format: "%.1fM", Double(value) / 1_000_000.0)
    } else if value >= 1_000 {
        return String(format: "%.1fK", Double(value) / 1_000.0)
    }
    return "\(value)"
}

// MARK: - Artwork Image

struct ArtworkImage: View {
    let urlString: String
    var cornerRadius: CGFloat = 10
    var fallbackIcon: String = "music.note"
    var theme: PulseThemeSpec = PulseThemes.cosmicDrift

    var body: some View {
        Group {
            if let url = URL(string: urlString), !urlString.isEmpty {
                AsyncImage(url: url) { phase in
                    switch phase {
                    case .success(let img):
                        img.resizable().scaledToFill()
                    case .failure:
                        placeholder
                    case .empty:
                        placeholder.overlay(
                            ProgressView()
                                .scaleEffect(0.65)
                                .tint(theme.textMuted)
                        )
                    @unknown default:
                        placeholder
                    }
                }
            } else {
                placeholder
            }
        }
        .clipped()
        .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
    }

    private var placeholder: some View {
        ZStack {
            LinearGradient(
                colors: [theme.bgElevated, theme.bgCard],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            Image(systemName: fallbackIcon)
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(theme.textMuted)
        }
    }
}

// MARK: - Section Header

struct PulseSectionHeader: View {
    let title: String
    var subtitle: String? = nil
    var actionTitle: String? = nil
    var theme: PulseThemeSpec
    var action: (() -> Void)? = nil

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.system(size: 19, weight: .bold))
                    .tracking(-0.3)
                    .foregroundStyle(theme.textPrimary)
                if let subtitle, !subtitle.isEmpty {
                    Text(subtitle)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(theme.textMuted)
                }
            }
            Spacer(minLength: 8)
            if let actionTitle, let action {
                Button(action: action) {
                    Text(actionTitle)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(theme.accent)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

// MARK: - Filter Chip (Quiet Default, Emphasized Selected)

struct PulseFilterChip: View {
    let title: String
    let isSelected: Bool
    let theme: PulseThemeSpec
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.system(size: 13, weight: isSelected ? .semibold : .medium))
                .foregroundStyle(isSelected ? theme.accentFg : theme.textSecondary)
                .padding(.horizontal, 14)
                .padding(.vertical, 7)
                .background(isSelected ? theme.accent : theme.bgElevated)
                .clipShape(Capsule())
                .overlay(
                    Capsule()
                        .stroke(isSelected ? Color.clear : theme.stroke, lineWidth: 1)
                )
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Track Row (Tabular Duration, Active State, Like & Queue Actions)

struct TrackRow: View {
    let track: Track
    var indexNumber: Int? = nil
    let isCurrent: Bool
    let isPlaying: Bool
    let isLiked: Bool
    let theme: PulseThemeSpec
    let onTap: () -> Void
    let onToggleLike: () -> Void
    let onAddToQueue: () -> Void
    var onOpenArtist: (() -> Void)? = nil

    var body: some View {
        HStack(spacing: 12) {
            if let indexNumber {
                Text("\(indexNumber)")
                    .font(.system(size: 13, weight: .semibold).monospacedDigit())
                    .foregroundStyle(isCurrent ? theme.accent : theme.textMuted)
                    .frame(width: 24, alignment: .trailing)
            }

            ZStack {
                ArtworkImage(urlString: track.image, cornerRadius: 8, theme: theme)
                    .frame(width: 48, height: 48)
                if isCurrent {
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(Color.black.opacity(0.45))
                        .frame(width: 48, height: 48)
                    Image(systemName: isPlaying ? "waveform" : "pause.fill")
                        .font(.system(size: 15, weight: .bold))
                        .foregroundStyle(theme.accent)
                }
            }

            VStack(alignment: .leading, spacing: 3) {
                Text(track.title)
                    .font(.system(size: 15, weight: isCurrent ? .bold : .semibold))
                    .foregroundStyle(isCurrent ? theme.accent : theme.textPrimary)
                    .lineLimit(1)

                HStack(spacing: 5) {
                    if track.source == "youtube" {
                        Text("YT")
                            .font(.system(size: 9, weight: .bold))
                            .foregroundStyle(theme.secondary)
                            .padding(.horizontal, 5)
                            .padding(.vertical, 1)
                            .background(theme.secondary.opacity(0.14))
                            .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                    }
                    Text(track.artist)
                        .font(.system(size: 13, weight: .regular))
                        .foregroundStyle(theme.textSecondary)
                        .lineLimit(1)
                }
            }

            Spacer(minLength: 6)

            if track.durationMs > 0 {
                Text(formatDurationMs(track.durationMs))
                    .font(.system(size: 12, weight: .medium).monospacedDigit())
                    .foregroundStyle(theme.textMuted)
            }

            Button(action: onToggleLike) {
                Image(systemName: isLiked ? "heart.fill" : "heart")
                    .font(.system(size: 16, weight: .medium))
                    .foregroundStyle(isLiked ? theme.accent : theme.textMuted)
                    .frame(width: 32, height: 32)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isLiked ? "Unlike \(track.title)" : "Like \(track.title)")

            Menu {
                Button(action: onTap) {
                    Label("Play Now", systemImage: "play.fill")
                }
                Button(action: onAddToQueue) {
                    Label("Add to Queue", systemImage: "text.badge.plus")
                }
                Button(action: onToggleLike) {
                    Label(isLiked ? "Remove from Liked" : "Add to Liked Songs", systemImage: isLiked ? "heart.slash" : "heart")
                }
                if let onOpenArtist {
                    Button(action: onOpenArtist) {
                        Label("Go to Artist", systemImage: "person.wave.2")
                    }
                }
            } label: {
                Image(systemName: "ellipsis")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(theme.textMuted)
                    .frame(width: 28, height: 32)
            }
            .accessibilityLabel("More options for \(track.title)")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(isCurrent ? theme.accentTint : Color.clear)
        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture(perform: onTap)
    }
}

// MARK: - Mix Card

struct MixCardItem: View {
    let mix: MixCard
    let theme: PulseThemeSpec
    let onTap: () -> Void

    var body: some View {
        let stripe = Color(hexString: mix.accentColorHex, fallback: theme.accent)
        Button(action: onTap) {
            VStack(alignment: .leading, spacing: 8) {
                ZStack(alignment: .bottomLeading) {
                    ArtworkImage(urlString: mix.image, cornerRadius: 12, fallbackIcon: "sparkles", theme: theme)
                        .frame(width: 148, height: 148)

                    LinearGradient(
                        colors: [.clear, Color.black.opacity(0.76)],
                        startPoint: .center,
                        endPoint: .bottom
                    )
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))

                    VStack(alignment: .leading, spacing: 4) {
                        Text(mix.title)
                            .font(.system(size: 13, weight: .bold))
                            .foregroundStyle(Color.white)
                            .lineLimit(1)
                        Rectangle()
                            .fill(stripe)
                            .frame(height: 3)
                            .clipShape(Capsule())
                    }
                    .padding(10)
                }
                .frame(width: 148, height: 148)
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .stroke(theme.stroke, lineWidth: 1)
                )

                Text(mix.subtitle)
                    .font(.system(size: 12, weight: .regular))
                    .foregroundStyle(theme.textSecondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
                    .frame(width: 148, alignment: .leading)
            }
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Tri-Avatar Artist Radio Station Card

struct TriAvatarStationCard: View {
    let station: StationCard
    let theme: PulseThemeSpec
    let onTap: () -> Void

    var body: some View {
        let tint = Color(hexString: station.bgColorHex, fallback: theme.secondary)
        Button(action: onTap) {
            VStack(alignment: .leading, spacing: 8) {
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(
                            LinearGradient(
                                colors: [tint.opacity(0.32), theme.bgCard],
                                startPoint: .topLeading,
                                endPoint: .bottomTrailing
                            )
                        )

                    HStack(spacing: -18) {
                        ArtworkImage(urlString: station.leftImage, cornerRadius: 24, fallbackIcon: "person.fill", theme: theme)
                            .frame(width: 48, height: 48)
                            .clipShape(Circle())
                            .overlay(Circle().stroke(theme.bgOuter.opacity(0.8), lineWidth: 2))

                        ArtworkImage(urlString: station.centerImage, cornerRadius: 34, fallbackIcon: "dot.radiowaves.left.and.right", theme: theme)
                            .frame(width: 68, height: 68)
                            .clipShape(Circle())
                            .overlay(Circle().stroke(tint, lineWidth: 2.5))
                            .zIndex(2)

                        ArtworkImage(urlString: station.rightImage, cornerRadius: 24, fallbackIcon: "person.fill", theme: theme)
                            .frame(width: 48, height: 48)
                            .clipShape(Circle())
                            .overlay(Circle().stroke(theme.bgOuter.opacity(0.8), lineWidth: 2))
                    }
                    .offset(y: -6)

                    VStack {
                        HStack {
                            Label("RADIO", systemImage: "dot.radiowaves.left.and.right")
                                .font(.system(size: 9, weight: .bold))
                                .tracking(0.8)
                                .foregroundStyle(Color.white)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                                .background(Color.black.opacity(0.45))
                                .clipShape(Capsule())
                            Spacer()
                        }
                        Spacer()
                    }
                    .padding(10)
                }
                .frame(width: 164, height: 132)
                .overlay(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .stroke(theme.stroke, lineWidth: 1)
                )

                VStack(alignment: .leading, spacing: 2) {
                    Text(station.title)
                        .font(.system(size: 14, weight: .bold))
                        .foregroundStyle(theme.textPrimary)
                        .lineLimit(1)
                    Text(station.subtitle)
                        .font(.system(size: 12))
                        .foregroundStyle(theme.textSecondary)
                        .lineLimit(1)
                }
                .frame(width: 164, alignment: .leading)
            }
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Showcase Banner Card

struct ShowcaseBannerCard: View {
    let card: ShowcaseCard
    let theme: PulseThemeSpec
    let onTap: () -> Void

    var body: some View {
        let tint = Color(hexString: card.accentColorHex, fallback: theme.accent)
        Button(action: onTap) {
            HStack(spacing: 14) {
                ArtworkImage(urlString: card.image, cornerRadius: 12, fallbackIcon: "sparkles", theme: theme)
                    .frame(width: 78, height: 78)

                VStack(alignment: .leading, spacing: 4) {
                    Text(card.kicker)
                        .font(.system(size: 10, weight: .bold))
                        .tracking(1.0)
                        .foregroundStyle(tint)
                        .lineLimit(1)
                    Text(card.title)
                        .font(.system(size: 16, weight: .bold))
                        .foregroundStyle(theme.textPrimary)
                        .lineLimit(1)
                    Text(card.subtitle)
                        .font(.system(size: 12))
                        .foregroundStyle(theme.textSecondary)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                }
                Spacer(minLength: 0)
                Image(systemName: "play.circle.fill")
                    .font(.system(size: 32))
                    .foregroundStyle(tint)
            }
            .padding(12)
            .frame(width: 286)
            .background(
                LinearGradient(
                    colors: [tint.opacity(0.16), theme.bgCard],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
            )
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .stroke(theme.stroke, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Artist Avatar Card

struct ArtistAvatarCard: View {
    let artist: Artist
    let theme: PulseThemeSpec
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            VStack(spacing: 8) {
                ArtworkImage(urlString: artist.image, cornerRadius: 44, fallbackIcon: "person.fill", theme: theme)
                    .frame(width: 88, height: 88)
                    .clipShape(Circle())
                    .overlay(Circle().stroke(theme.strokeStrong, lineWidth: 1))

                Text(artist.name)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(theme.textPrimary)
                    .lineLimit(1)
                    .frame(width: 92)
            }
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Album Square Card

struct AlbumSquareCard: View {
    let album: AlbumSummary
    let theme: PulseThemeSpec
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            VStack(alignment: .leading, spacing: 7) {
                ArtworkImage(urlString: album.image, cornerRadius: 12, fallbackIcon: "opticaldisc", theme: theme)
                    .frame(width: 138, height: 138)
                    .overlay(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )

                Text(album.title)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(theme.textPrimary)
                    .lineLimit(1)

                Text(album.artist.isEmpty ? album.releaseDate : album.artist)
                    .font(.system(size: 12))
                    .foregroundStyle(theme.textSecondary)
                    .lineLimit(1)
            }
            .frame(width: 138, alignment: .leading)
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Heartbeat Waveform Scrubber (72 Bars + Tap/Drag Seek)

struct HeartbeatWaveformScrubber: View {
    let seed: String
    let progress: Double
    let beatEnergy: Double
    let accent: Color
    let trackColor: Color
    let onSeek: (Double) -> Void

    @State private var dragFraction: Double? = nil

    private var bars: [Double] {
        generateHeartbeatWaveform(seed: seed, barCount: 72)
    }

    var body: some View {
        let effectiveProgress = dragFraction ?? max(0, min(1, progress))
        GeometryReader { geo in
            Canvas { ctx, size in
                let count = bars.count
                guard count > 0, size.width > 0 else { return }
                let slotW = size.width / CGFloat(count)
                let barW = max(2.0, slotW * 0.56)
                let midY = size.height * 0.5
                let activeIndex = Int(effectiveProgress * Double(count))

                for i in 0..<count {
                    let base = bars[i]
                    let isPlayed = i <= activeIndex
                    let nearHead = abs(i - activeIndex) <= 3
                    let boost = isPlayed ? (1.0 + beatEnergy * (nearHead ? 0.30 : 0.12)) : 1.0
                    let h = max(4.0, min(size.height, CGFloat(base * boost) * size.height * 0.90))
                    let x = CGFloat(i) * slotW + (slotW - barW) * 0.5
                    let rect = CGRect(x: x, y: midY - h * 0.5, width: barW, height: h)
                    let path = Path(roundedRect: rect, cornerRadius: barW * 0.5)
                    ctx.fill(path, with: .color(isPlayed ? accent : trackColor))
                }
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { value in
                        let frac = max(0.0, min(1.0, Double(value.location.x / max(1, geo.size.width))))
                        dragFraction = frac
                    }
                    .onEnded { value in
                        let frac = max(0.0, min(1.0, Double(value.location.x / max(1, geo.size.width))))
                        dragFraction = nil
                        onSeek(frac)
                    }
            )
        }
        .frame(height: 46)
    }
}

// MARK: - 48-Bar Live Pulse Spectrum Visualizer

struct PulseSpectrumVisualizer: View {
    let bands: [Double]
    let accent: Color
    let secondary: Color

    var body: some View {
        Canvas { ctx, size in
            let count = bands.count
            guard count > 0, size.width > 0 else { return }
            let slotW = size.width / CGFloat(count)
            let barW = max(2.5, slotW * 0.62)

            for i in 0..<count {
                let amp = max(0.05, min(1.0, bands[i]))
                let h = CGFloat(amp) * size.height * 0.92
                let x = CGFloat(i) * slotW + (slotW - barW) * 0.5
                let rect = CGRect(x: x, y: size.height - h, width: barW, height: h)
                let path = Path(roundedRect: rect, cornerRadius: barW * 0.5)
                ctx.fill(
                    path,
                    with: .linearGradient(
                        Gradient(colors: [secondary, accent]),
                        startPoint: CGPoint(x: x, y: size.height - h),
                        endPoint: CGPoint(x: x, y: size.height)
                    )
                )
            }
        }
    }
}

// MARK: - Empty State View

struct PulseEmptyState: View {
    let icon: String
    let title: String
    let message: String
    var actionTitle: String? = nil
    let theme: PulseThemeSpec
    var action: (() -> Void)? = nil

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: icon)
                .font(.system(size: 32, weight: .semibold))
                .foregroundStyle(theme.accent)
                .padding(14)
                .background(theme.accentTint)
                .clipShape(Circle())

            Text(title)
                .font(.system(size: 17, weight: .bold))
                .foregroundStyle(theme.textPrimary)

            Text(message)
                .font(.system(size: 13))
                .foregroundStyle(theme.textSecondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 280)

            if let actionTitle, let action {
                Button(action: action) {
                    Text(actionTitle)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(theme.accentFg)
                        .padding(.horizontal, 18)
                        .padding(.vertical, 9)
                        .background(theme.accent)
                        .clipShape(Capsule())
                }
                .buttonStyle(.plain)
                .padding(.top, 4)
            }
        }
        .padding(.vertical, 28)
        .frame(maxWidth: .infinity)
    }
}
