import SwiftUI

struct PulseThemeSpec: Identifiable, Equatable {
    let id: String
    let name: String
    let tagline: String
    let isLive: Bool
    let bgOuter: Color
    let bgPanel: Color
    let bgElevated: Color
    let bgHover: Color
    let bgCard: Color
    let stroke: Color
    let strokeStrong: Color
    let textPrimary: Color
    let textSecondary: Color
    let textMuted: Color
    let accent: Color
    let accentHover: Color
    let secondary: Color
    let accentTint: Color
    let accentFg: Color
    let danger: Color
}

enum PulseThemes {
    // --- 6 Animated Live Themes (Exact tokens from PulsePlay desktop styles.css) ---
    static let cosmicDrift = PulseThemeSpec(
        id: "cosmic-drift",
        name: "Cosmic Drift",
        tagline: "Drifting stars, meteors & tumbling asteroids",
        isLive: true,
        bgOuter: Color(hex: 0x03050D),
        bgPanel: Color(hex: 0x080C1A, alpha: 0.64),
        bgElevated: Color(hex: 0x121A34, alpha: 0.72),
        bgHover: Color(hex: 0x1E2A50, alpha: 0.82),
        bgCard: Color(hex: 0x0C1226, alpha: 0.72),
        stroke: Color(hex: 0x8AAAFF, alpha: 0.16),
        strokeStrong: Color(hex: 0xA8C4FF, alpha: 0.30),
        textPrimary: Color(hex: 0xF2F5FF),
        textSecondary: Color(hex: 0xA4B2D6),
        textMuted: Color(hex: 0x6C7BA3),
        accent: Color(hex: 0x8B7DFF),
        accentHover: Color(hex: 0xA69BFF),
        secondary: Color(hex: 0x38E8FF),
        accentTint: Color(hex: 0x8B7DFF, alpha: 0.20),
        accentFg: Color.white,
        danger: Color(hex: 0xFF5C8A)
    )

    static let auroraBorealis = PulseThemeSpec(
        id: "aurora-borealis",
        name: "Aurora Borealis",
        tagline: "Flowing arctic curtains & rising ice motes",
        isLive: true,
        bgOuter: Color(hex: 0x030B10),
        bgPanel: Color(hex: 0x061118, alpha: 0.64),
        bgElevated: Color(hex: 0x0D212C, alpha: 0.74),
        bgHover: Color(hex: 0x153240, alpha: 0.84),
        bgCard: Color(hex: 0x091822, alpha: 0.72),
        stroke: Color(hex: 0x4AE8C6, alpha: 0.16),
        strokeStrong: Color(hex: 0x72F6DA, alpha: 0.30),
        textPrimary: Color(hex: 0xEFFCF8),
        textSecondary: Color(hex: 0x9AC4BC),
        textMuted: Color(hex: 0x628C85),
        accent: Color(hex: 0x2EF2B8),
        accentHover: Color(hex: 0x62F7CB),
        secondary: Color(hex: 0xA855F7),
        accentTint: Color(hex: 0x2EF2B8, alpha: 0.18),
        accentFg: Color(hex: 0x031510),
        danger: Color(hex: 0xFF5C8A)
    )

    static let cyberRain = PulseThemeSpec(
        id: "cyber-rain",
        name: "Cyber Rain",
        tagline: "Neon city bokeh, lightning & rain streaks",
        isLive: true,
        bgOuter: Color(hex: 0x05040D),
        bgPanel: Color(hex: 0x0B091A, alpha: 0.66),
        bgElevated: Color(hex: 0x171232, alpha: 0.76),
        bgHover: Color(hex: 0x241C4A, alpha: 0.86),
        bgCard: Color(hex: 0x100D26, alpha: 0.74),
        stroke: Color(hex: 0x00E5FF, alpha: 0.18),
        strokeStrong: Color(hex: 0xFF2A85, alpha: 0.34),
        textPrimary: Color(hex: 0xF2F7FF),
        textSecondary: Color(hex: 0x9BB4D8),
        textMuted: Color(hex: 0x677CA0),
        accent: Color(hex: 0x00E5FF),
        accentHover: Color(hex: 0x52EEFF),
        secondary: Color(hex: 0xFF2A85),
        accentTint: Color(hex: 0x00E5FF, alpha: 0.18),
        accentFg: Color(hex: 0x03131A),
        danger: Color(hex: 0xFF2A85)
    )

    static let sakuraBreeze = PulseThemeSpec(
        id: "sakura-breeze",
        name: "Sakura Breeze",
        tagline: "Moonlit blossoms & warm golden fireflies",
        isLive: true,
        bgOuter: Color(hex: 0x0D0710),
        bgPanel: Color(hex: 0x180D1C, alpha: 0.66),
        bgElevated: Color(hex: 0x2A1830, alpha: 0.76),
        bgHover: Color(hex: 0x3A2242, alpha: 0.86),
        bgCard: Color(hex: 0x1F1124, alpha: 0.74),
        stroke: Color(hex: 0xFFA8CC, alpha: 0.17),
        strokeStrong: Color(hex: 0xFFC4DC, alpha: 0.32),
        textPrimary: Color(hex: 0xFFF5FA),
        textSecondary: Color(hex: 0xCBB0C4),
        textMuted: Color(hex: 0x8C7086),
        accent: Color(hex: 0xFF8FB8),
        accentHover: Color(hex: 0xFFADC9),
        secondary: Color(hex: 0xFFD6A5),
        accentTint: Color(hex: 0xFF8FB8, alpha: 0.20),
        accentFg: Color(hex: 0x1D0914),
        danger: Color(hex: 0xFF5C77)
    )

    static let solarEmber = PulseThemeSpec(
        id: "solar-ember",
        name: "Solar Ember",
        tagline: "Beat-reactive furnace glow & rising embers",
        isLive: true,
        bgOuter: Color(hex: 0x0E0604),
        bgPanel: Color(hex: 0x1A0C08, alpha: 0.68),
        bgElevated: Color(hex: 0x2E160E, alpha: 0.78),
        bgHover: Color(hex: 0x422014, alpha: 0.86),
        bgCard: Color(hex: 0x22100B, alpha: 0.75),
        stroke: Color(hex: 0xFF8A4C, alpha: 0.18),
        strokeStrong: Color(hex: 0xFFB85C, alpha: 0.34),
        textPrimary: Color(hex: 0xFFF6F0),
        textSecondary: Color(hex: 0xCFB1A1),
        textMuted: Color(hex: 0x8F7264),
        accent: Color(hex: 0xFF6A2B),
        accentHover: Color(hex: 0xFF8A54),
        secondary: Color(hex: 0xFFC247),
        accentTint: Color(hex: 0xFF6A2B, alpha: 0.20),
        accentFg: Color.white,
        danger: Color(hex: 0xFF4757)
    )

    static let abyssalBiolume = PulseThemeSpec(
        id: "abyssal-biolume",
        name: "Abyssal Biolume",
        tagline: "Deep sea light shafts, jellyfish & plankton",
        isLive: true,
        bgOuter: Color(hex: 0x020812),
        bgPanel: Color(hex: 0x051020, alpha: 0.64),
        bgElevated: Color(hex: 0x0B1E38, alpha: 0.74),
        bgHover: Color(hex: 0x132E52, alpha: 0.84),
        bgCard: Color(hex: 0x08162A, alpha: 0.72),
        stroke: Color(hex: 0x44D4FF, alpha: 0.16),
        strokeStrong: Color(hex: 0x6EE4FF, alpha: 0.30),
        textPrimary: Color(hex: 0xEEF9FF),
        textSecondary: Color(hex: 0x92B8D4),
        textMuted: Color(hex: 0x587F9E),
        accent: Color(hex: 0x24D8FF),
        accentHover: Color(hex: 0x62E5FF),
        secondary: Color(hex: 0x8066FF),
        accentTint: Color(hex: 0x24D8FF, alpha: 0.18),
        accentFg: Color(hex: 0x03131E),
        danger: Color(hex: 0xFF5C8A)
    )

    static let velvetSynthwave = PulseThemeSpec(
        id: "velvet-synthwave",
        name: "Velvet Synthwave",
        tagline: "Retro sunset grid & horizon glow",
        isLive: true,
        bgOuter: Color(hex: 0x090414),
        bgPanel: Color(hex: 0x120922, alpha: 0.66),
        bgElevated: Color(hex: 0x20103A, alpha: 0.76),
        bgHover: Color(hex: 0x301854, alpha: 0.86),
        bgCard: Color(hex: 0x180C2C, alpha: 0.74),
        stroke: Color(hex: 0xFF4FD8, alpha: 0.18),
        strokeStrong: Color(hex: 0xFFB347, alpha: 0.34),
        textPrimary: Color(hex: 0xFDF4FF),
        textSecondary: Color(hex: 0xCCB0DC),
        textMuted: Color(hex: 0x8B6E9E),
        accent: Color(hex: 0xFF4FD8),
        accentHover: Color(hex: 0xFF80E4),
        secondary: Color(hex: 0xFFB347),
        accentTint: Color(hex: 0xFF4FD8, alpha: 0.20),
        accentFg: Color.white,
        danger: Color(hex: 0xFF4D6D)
    )

    static let emeraldMatrix = PulseThemeSpec(
        id: "emerald-matrix",
        name: "Emerald Matrix",
        tagline: "Digital rain & cyber pulses",
        isLive: true,
        bgOuter: Color(hex: 0x020B06),
        bgPanel: Color(hex: 0x04140C, alpha: 0.66),
        bgElevated: Color(hex: 0x0A2416, alpha: 0.76),
        bgHover: Color(hex: 0x103622, alpha: 0.86),
        bgCard: Color(hex: 0x071A10, alpha: 0.74),
        stroke: Color(hex: 0x00F59B, alpha: 0.18),
        strokeStrong: Color(hex: 0x38F2FF, alpha: 0.32),
        textPrimary: Color(hex: 0xECFFF6),
        textSecondary: Color(hex: 0x98CCB5),
        textMuted: Color(hex: 0x5C917B),
        accent: Color(hex: 0x00F59B),
        accentHover: Color(hex: 0x52FFC0),
        secondary: Color(hex: 0x38F2FF),
        accentTint: Color(hex: 0x00F59B, alpha: 0.18),
        accentFg: Color(hex: 0x02140C),
        danger: Color(hex: 0xFF5566)
    )

    static let crimsonEclipse = PulseThemeSpec(
        id: "crimson-eclipse",
        name: "Crimson Eclipse",
        tagline: "Solar corona & orbiting embers",
        isLive: true,
        bgOuter: Color(hex: 0x0D0306),
        bgPanel: Color(hex: 0x18070D, alpha: 0.68),
        bgElevated: Color(hex: 0x2C0E18, alpha: 0.78),
        bgHover: Color(hex: 0x401422, alpha: 0.86),
        bgCard: Color(hex: 0x200A12, alpha: 0.75),
        stroke: Color(hex: 0xFF2E4C, alpha: 0.20),
        strokeStrong: Color(hex: 0xFF944D, alpha: 0.34),
        textPrimary: Color(hex: 0xFFF3F5),
        textSecondary: Color(hex: 0xD4A8B1),
        textMuted: Color(hex: 0x926771),
        accent: Color(hex: 0xFF2E4C),
        accentHover: Color(hex: 0xFF5C74),
        secondary: Color(hex: 0xFF944D),
        accentTint: Color(hex: 0xFF2E4C, alpha: 0.20),
        accentFg: Color.white,
        danger: Color(hex: 0xFF4D6D)
    )

    static let glacialPrism = PulseThemeSpec(
        id: "glacial-prism",
        name: "Glacial Prism",
        tagline: "Refracting ice shards & frost",
        isLive: true,
        bgOuter: Color(hex: 0x030912),
        bgPanel: Color(hex: 0x081322, alpha: 0.64),
        bgElevated: Color(hex: 0x10233C, alpha: 0.74),
        bgHover: Color(hex: 0x193456, alpha: 0.84),
        bgCard: Color(hex: 0x0B1A2E, alpha: 0.72),
        stroke: Color(hex: 0x6EE7FF, alpha: 0.18),
        strokeStrong: Color(hex: 0xC4B5FD, alpha: 0.32),
        textPrimary: Color(hex: 0xF2FAFF),
        textSecondary: Color(hex: 0xA2C4DC),
        textMuted: Color(hex: 0x6788A3),
        accent: Color(hex: 0x6EE7FF),
        accentHover: Color(hex: 0xA5F3FF),
        secondary: Color(hex: 0xC4B5FD),
        accentTint: Color(hex: 0x6EE7FF, alpha: 0.18),
        accentFg: Color(hex: 0x04131C),
        danger: Color(hex: 0xFF5C8A)
    )

    static let goldenMirage = PulseThemeSpec(
        id: "golden-mirage",
        name: "Golden Mirage",
        tagline: "Desert dunes & shimmering heat",
        isLive: true,
        bgOuter: Color(hex: 0x0E0904),
        bgPanel: Color(hex: 0x1A1108, alpha: 0.68),
        bgElevated: Color(hex: 0x2E1E0E, alpha: 0.78),
        bgHover: Color(hex: 0x422C14, alpha: 0.86),
        bgCard: Color(hex: 0x22160A, alpha: 0.75),
        stroke: Color(hex: 0xF5B942, alpha: 0.18),
        strokeStrong: Color(hex: 0xFF7B54, alpha: 0.34),
        textPrimary: Color(hex: 0xFFF9EE),
        textSecondary: Color(hex: 0xD4BF9D),
        textMuted: Color(hex: 0x937F5F),
        accent: Color(hex: 0xF5B942),
        accentHover: Color(hex: 0xFFD16B),
        secondary: Color(hex: 0xFF7B54),
        accentTint: Color(hex: 0xF5B942, alpha: 0.20),
        accentFg: Color(hex: 0x180F04),
        danger: Color(hex: 0xFF5C6C)
    )

    static let pulseCoral = PulseThemeSpec(
        id: "pulse-coral",
        name: "Pulse Coral",
        tagline: "Signature obsidian & electric coral",
        isLive: false,
        bgOuter: Color(hex: 0x090A0F),
        bgPanel: Color(hex: 0x10121A),
        bgElevated: Color(hex: 0x181C27),
        bgHover: Color(hex: 0x222737),
        bgCard: Color(hex: 0x141722),
        stroke: Color(hex: 0x222736),
        strokeStrong: Color(hex: 0x32394F),
        textPrimary: Color(hex: 0xF6F7FB),
        textSecondary: Color(hex: 0xA2A8BC),
        textMuted: Color(hex: 0x6F768C),
        accent: Color(hex: 0xFF3D68),
        accentHover: Color(hex: 0xFF5C80),
        secondary: Color(hex: 0x22F0C4),
        accentTint: Color(hex: 0xFF3D68, alpha: 0.16),
        accentFg: Color.white,
        danger: Color(hex: 0xFF4D6D)
    )

    static let acidLime = PulseThemeSpec(
        id: "acid-lime",
        name: "Acid Lime",
        tagline: "Carbon dark & razor lime",
        isLive: false,
        bgOuter: Color(hex: 0x080A09),
        bgPanel: Color(hex: 0x101412),
        bgElevated: Color(hex: 0x18201C),
        bgHover: Color(hex: 0x212C27),
        bgCard: Color(hex: 0x131916),
        stroke: Color(hex: 0x222E28),
        strokeStrong: Color(hex: 0x34473D),
        textPrimary: Color(hex: 0xF4F8F5),
        textSecondary: Color(hex: 0x9FB0A6),
        textMuted: Color(hex: 0x6C7D73),
        accent: Color(hex: 0xC6FF2E),
        accentHover: Color(hex: 0xD8FF66),
        secondary: Color(hex: 0x22F0C4),
        accentTint: Color(hex: 0xC6FF2E, alpha: 0.15),
        accentFg: Color(hex: 0x090C08),
        danger: Color(hex: 0xFF5566)
    )

    static let hotMagenta = PulseThemeSpec(
        id: "hot-magenta",
        name: "Hot Magenta",
        tagline: "Velvet plum & neon magenta",
        isLive: false,
        bgOuter: Color(hex: 0x0B080E),
        bgPanel: Color(hex: 0x130F18),
        bgElevated: Color(hex: 0x1E1726),
        bgHover: Color(hex: 0x2A2035),
        bgCard: Color(hex: 0x17121E),
        stroke: Color(hex: 0x2B2136),
        strokeStrong: Color(hex: 0x413252),
        textPrimary: Color(hex: 0xFBF6FF),
        textSecondary: Color(hex: 0xB4A3C4),
        textMuted: Color(hex: 0x7C6B8E),
        accent: Color(hex: 0xFF2E93),
        accentHover: Color(hex: 0xFF58A8),
        secondary: Color(hex: 0x22F0C4),
        accentTint: Color(hex: 0xFF2E93, alpha: 0.17),
        accentFg: Color.white,
        danger: Color(hex: 0xFF4D6D)
    )

    static let spotifyDark = PulseThemeSpec(
        id: "obsidian-emerald",
        name: "Spotify Dark",
        tagline: "Graphite slate & emerald green",
        isLive: false,
        bgOuter: Color(hex: 0x090A0C),
        bgPanel: Color(hex: 0x121316),
        bgElevated: Color(hex: 0x1E2024),
        bgHover: Color(hex: 0x292C32),
        bgCard: Color(hex: 0x17181C),
        stroke: Color(hex: 0x262930),
        strokeStrong: Color(hex: 0x393D47),
        textPrimary: Color.white,
        textSecondary: Color(hex: 0xB3B7C0),
        textMuted: Color(hex: 0x787D88),
        accent: Color(hex: 0x1ED760),
        accentHover: Color(hex: 0x3BE477),
        secondary: Color(hex: 0x22F0C4),
        accentTint: Color(hex: 0x1ED760, alpha: 0.16),
        accentFg: Color(hex: 0x041008),
        danger: Color(hex: 0xF3727F)
    )

    static let midnightMint = PulseThemeSpec(
        id: "midnight-neon",
        name: "Midnight Mint",
        tagline: "Deep navy & glacial mint",
        isLive: false,
        bgOuter: Color(hex: 0x060A10),
        bgPanel: Color(hex: 0x0D131F),
        bgElevated: Color(hex: 0x151F31),
        bgHover: Color(hex: 0x1E2C44),
        bgCard: Color(hex: 0x111827),
        stroke: Color(hex: 0x1E2C44),
        strokeStrong: Color(hex: 0x2D4266),
        textPrimary: Color(hex: 0xEEF6FF),
        textSecondary: Color(hex: 0x93ACCF),
        textMuted: Color(hex: 0x607798),
        accent: Color(hex: 0x22F0C4),
        accentHover: Color(hex: 0x5FF7D6),
        secondary: Color(hex: 0xFF3D68),
        accentTint: Color(hex: 0x22F0C4, alpha: 0.15),
        accentFg: Color(hex: 0x041310),
        danger: Color(hex: 0xFB7185)
    )

    static let catppuccinRose = PulseThemeSpec(
        id: "catppuccin-mocha",
        name: "Catppuccin Rose",
        tagline: "Mocha twilight & soft flamingo",
        isLive: false,
        bgOuter: Color(hex: 0x11111B),
        bgPanel: Color(hex: 0x181825),
        bgElevated: Color(hex: 0x242537),
        bgHover: Color(hex: 0x313244),
        bgCard: Color(hex: 0x1E1E2E),
        stroke: Color(hex: 0x313244),
        strokeStrong: Color(hex: 0x45475A),
        textPrimary: Color(hex: 0xCDD6F4),
        textSecondary: Color(hex: 0xA6ADC8),
        textMuted: Color(hex: 0x7F849C),
        accent: Color(hex: 0xF38BA8),
        accentHover: Color(hex: 0xF7A6BD),
        secondary: Color(hex: 0x94E2D5),
        accentTint: Color(hex: 0xF38BA8, alpha: 0.16),
        accentFg: Color(hex: 0x11111B),
        danger: Color(hex: 0xF38BA8)
    )

    static let liveThemes: [PulseThemeSpec] = [
        cosmicDrift, auroraBorealis, cyberRain, sakuraBreeze, solarEmber, abyssalBiolume,
        velvetSynthwave, emeraldMatrix, crimsonEclipse, glacialPrism, goldenMirage
    ]

    static let staticThemes: [PulseThemeSpec] = [
        pulseCoral, acidLime, hotMagenta, spotifyDark, midnightMint, catppuccinRose
    ]

    static let allThemes: [PulseThemeSpec] = liveThemes + staticThemes

    static func byId(_ id: String) -> PulseThemeSpec {
        allThemes.first { $0.id == id } ?? cosmicDrift
    }
}

extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }

    init(hexString: String, fallback: Color = Color(hex: 0x8B7DFF)) {
        let clean = hexString.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "#", with: "")
        if clean.count == 6, let val = UInt32(clean, radix: 16) {
            self.init(hex: val)
        } else {
            self = fallback
        }
    }
}
