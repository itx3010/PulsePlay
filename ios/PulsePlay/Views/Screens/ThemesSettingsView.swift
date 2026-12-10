import SwiftUI

struct ThemesSettingsView: View {
    @EnvironmentObject private var vm: PulseViewModel
    @EnvironmentObject private var store: PulseStore
    @EnvironmentObject private var playback: PlaybackManager

    private let columns = [
        GridItem(.flexible(), spacing: 12),
        GridItem(.flexible(), spacing: 12)
    ]

    var body: some View {
        let theme = vm.currentTheme

        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 24) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("Themes & Settings")
                        .font(.system(size: 26, weight: .bold))
                        .tracking(-0.5)
                        .foregroundStyle(theme.textPrimary)
                    Text("11 live beat-reactive scenes & 6 studio dark themes")
                        .font(.system(size: 13))
                        .foregroundStyle(theme.textSecondary)
                }

                // Motion toggle card
                HStack(spacing: 14) {
                    Image(systemName: "sparkles")
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(theme.accent)
                        .frame(width: 38, height: 38)
                        .background(theme.accentTint)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))

                    VStack(alignment: .leading, spacing: 2) {
                        Text("Live Canvas Motion")
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(theme.textPrimary)
                        Text("Pauses automatically when backgrounded or on static themes")
                            .font(.system(size: 12))
                            .foregroundStyle(theme.textSecondary)
                    }

                    Spacer()

                    Toggle("", isOn: Binding(
                        get: { store.settings.liveMotionEnabled },
                        set: { store.setLiveMotionEnabled($0) }
                    ))
                    .labelsHidden()
                    .tint(theme.accent)
                }
                .padding(14)
                .background(theme.bgPanel)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .stroke(theme.stroke, lineWidth: 1)
                )

                // 6 Animated Live Themes
                VStack(alignment: .leading, spacing: 12) {
                    PulseSectionHeader(title: "Live Animated Themes", subtitle: "GPU-accelerated beat-reactive backdrops", theme: theme)
                    LazyVGrid(columns: columns, spacing: 12) {
                        ForEach(PulseThemes.liveThemes) { spec in
                            themeCard(spec: spec, isSelected: store.settings.themeId == spec.id, activeTheme: theme)
                        }
                    }
                }

                // 6 Static Themes
                VStack(alignment: .leading, spacing: 12) {
                    PulseSectionHeader(title: "Static Dark Themes", subtitle: "Zero canvas overhead with adaptive album glow", theme: theme)
                    LazyVGrid(columns: columns, spacing: 12) {
                        ForEach(PulseThemes.staticThemes) { spec in
                            themeCard(spec: spec, isSelected: store.settings.themeId == spec.id, activeTheme: theme)
                        }
                    }
                }

                // Standalone Audio Engine & Cache Info
                VStack(alignment: .leading, spacing: 12) {
                    PulseSectionHeader(title: "Audio Engine & Cache", theme: theme)

                    VStack(spacing: 12) {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Matched YouTube Videos")
                                    .font(.system(size: 14, weight: .medium))
                                    .foregroundStyle(theme.textPrimary)
                                Text("Persistent artist/title resolution map")
                                    .font(.system(size: 12))
                                    .foregroundStyle(theme.textMuted)
                            }
                            Spacer()
                            Text("\(vm.cacheStats.mappedVideos)")
                                .font(.system(size: 15, weight: .bold).monospacedDigit())
                                .foregroundStyle(theme.accent)
                        }

                        Divider().overlay(theme.stroke)

                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Active Stream URLs")
                                    .font(.system(size: 14, weight: .medium))
                                    .foregroundStyle(theme.textPrimary)
                                Text("TTL-cached direct AAC / HLS audio")
                                    .font(.system(size: 12))
                                    .foregroundStyle(theme.textMuted)
                            }
                            Spacer()
                            Text("\(vm.cacheStats.liveStreams)")
                                .font(.system(size: 15, weight: .bold).monospacedDigit())
                                .foregroundStyle(theme.secondary)
                        }

                        Divider().overlay(theme.stroke)

                        HStack {
                            Text("PulsePlay iOS v1.0.0 · 100% On-Device")
                                .font(.system(size: 12))
                                .foregroundStyle(theme.textMuted)
                            Spacer()
                            Button {
                                Task { await vm.clearAudioCache() }
                            } label: {
                                Text("Clear Cache")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(theme.danger)
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 7)
                                    .background(theme.danger.opacity(0.14))
                                    .clipShape(Capsule())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(14)
                    .background(theme.bgPanel)
                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .stroke(theme.stroke, lineWidth: 1)
                    )
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, playback.currentTrack != nil ? 156 : 96)
        }
        .task {
            await vm.refreshCacheStats()
        }
    }

    private func themeCard(spec: PulseThemeSpec, isSelected: Bool, activeTheme: PulseThemeSpec) -> some View {
        Button {
            withAnimation(.easeInOut(duration: 0.2)) {
                store.setTheme(spec.id)
            }
            vm.showToast("Theme set to \(spec.name)")
        } label: {
            VStack(alignment: .leading, spacing: 8) {
                ZStack(alignment: .topTrailing) {
                    LinearGradient(
                        colors: [spec.bgOuter, spec.bgElevated, spec.accent.opacity(0.45)],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                    .frame(height: 62)
                    .overlay(
                        HStack(spacing: 6) {
                            Circle().fill(spec.accent).frame(width: 14, height: 14)
                            Circle().fill(spec.secondary).frame(width: 14, height: 14)
                            Spacer()
                        }
                        .padding(10),
                        alignment: .bottomLeading
                    )

                    if spec.isLive {
                        Text("LIVE")
                            .font(.system(size: 9, weight: .bold))
                            .tracking(0.8)
                            .foregroundStyle(spec.accentFg)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 3)
                            .background(spec.accent)
                            .clipShape(Capsule())
                            .padding(8)
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))

                HStack {
                    Text(spec.name)
                        .font(.system(size: 14, weight: .bold))
                        .foregroundStyle(activeTheme.textPrimary)
                        .lineLimit(1)
                    Spacer()
                    if isSelected {
                        Image(systemName: "checkmark.circle.fill")
                            .font(.system(size: 15))
                            .foregroundStyle(spec.accent)
                    }
                }

                Text(spec.tagline)
                    .font(.system(size: 11))
                    .foregroundStyle(activeTheme.textSecondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            .padding(10)
            .background(activeTheme.bgCard)
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .stroke(isSelected ? spec.accent : activeTheme.stroke, lineWidth: isSelected ? 2 : 1)
            )
        }
        .buttonStyle(.plain)
    }
}
