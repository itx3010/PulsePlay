package com.pulseplay.android.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

@Immutable
data class PulseThemeSpec(
    val id: String,
    val name: String,
    val tagline: String,
    val isLive: Boolean,
    val bgOuter: Color,
    val bgPanel: Color,
    val bgElevated: Color,
    val bgHover: Color,
    val bgCard: Color,
    val stroke: Color,
    val strokeStrong: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val accent: Color,
    val accentHover: Color,
    val secondary: Color,
    val accentTint: Color,
    val accentFg: Color,
    val danger: Color,
    val warning: Color = Color(0xFFFFB84D),
    val heroTintAlpha: Float = 0.22f
)

object PulseThemes {
    // --- 6 Animated Live Themes (Exact tokens from PulsePlay desktop styles.css) ---
    val CosmicDrift = PulseThemeSpec(
        id = "cosmic-drift",
        name = "Cosmic Drift",
        tagline = "Drifting stars, meteors & tumbling asteroids",
        isLive = true,
        bgOuter = Color(0xFF03050D),
        bgPanel = Color(0xA3080C1A),
        bgElevated = Color(0xB8121A34),
        bgHover = Color(0xD11E2A50),
        bgCard = Color(0xB80C1226),
        stroke = Color(0x298AAAFF),
        strokeStrong = Color(0x4DA8C4FF),
        textPrimary = Color(0xFFF2F5FF),
        textSecondary = Color(0xFFA4B2D6),
        textMuted = Color(0xFF6C7BA3),
        accent = Color(0xFF8B7DFF),
        accentHover = Color(0xFFA69BFF),
        secondary = Color(0xFF38E8FF),
        accentTint = Color(0x338B7DFF),
        accentFg = Color(0xFFFFFFFF),
        danger = Color(0xFFFF5C8A),
        heroTintAlpha = 0.24f
    )

    val AuroraBorealis = PulseThemeSpec(
        id = "aurora-borealis",
        name = "Aurora Borealis",
        tagline = "Flowing arctic curtains & rising ice motes",
        isLive = true,
        bgOuter = Color(0xFF030B10),
        bgPanel = Color(0xA3061118),
        bgElevated = Color(0xBD0D212C),
        bgHover = Color(0xD6153240),
        bgCard = Color(0xB8091822),
        stroke = Color(0x294AE8C6),
        strokeStrong = Color(0x4D72F6DA),
        textPrimary = Color(0xFFEFFCF8),
        textSecondary = Color(0xFF9AC4BC),
        textMuted = Color(0xFF628C85),
        accent = Color(0xFF2EF2B8),
        accentHover = Color(0xFF62F7CB),
        secondary = Color(0xFFA855F7),
        accentTint = Color(0x2E2EF2B8),
        accentFg = Color(0xFF031510),
        danger = Color(0xFFFF5C8A),
        heroTintAlpha = 0.22f
    )

    val CyberRain = PulseThemeSpec(
        id = "cyber-rain",
        name = "Cyber Rain",
        tagline = "Neon city bokeh, lightning & rain streaks",
        isLive = true,
        bgOuter = Color(0xFF05040D),
        bgPanel = Color(0xA80B091A),
        bgElevated = Color(0xC2171232),
        bgHover = Color(0xDB241C4A),
        bgCard = Color(0xBD100D26),
        stroke = Color(0x2E00E5FF),
        strokeStrong = Color(0x57FF2A85),
        textPrimary = Color(0xFFF2F7FF),
        textSecondary = Color(0xFF9BB4D8),
        textMuted = Color(0xFF677CA0),
        accent = Color(0xFF00E5FF),
        accentHover = Color(0xFF52EEFF),
        secondary = Color(0xFFFF2A85),
        accentTint = Color(0x2E00E5FF),
        accentFg = Color(0xFF03131A),
        danger = Color(0xFFFF2A85),
        heroTintAlpha = 0.22f
    )

    val SakuraBreeze = PulseThemeSpec(
        id = "sakura-breeze",
        name = "Sakura Breeze",
        tagline = "Moonlit blossoms & warm golden fireflies",
        isLive = true,
        bgOuter = Color(0xFF0D0710),
        bgPanel = Color(0xA8180D1C),
        bgElevated = Color(0xC22A1830),
        bgHover = Color(0xDB3A2242),
        bgCard = Color(0xBD1F1124),
        stroke = Color(0x2BFFA8CC),
        strokeStrong = Color(0x52FFC4DC),
        textPrimary = Color(0xFFFFF5FA),
        textSecondary = Color(0xFFCBB0C4),
        textMuted = Color(0xFF8C7086),
        accent = Color(0xFFFF8FB8),
        accentHover = Color(0xFFFFADC9),
        secondary = Color(0xFFFFD6A5),
        accentTint = Color(0x33FF8FB8),
        accentFg = Color(0xFF1D0914),
        danger = Color(0xFFFF5C77),
        heroTintAlpha = 0.22f
    )

    val SolarEmber = PulseThemeSpec(
        id = "solar-ember",
        name = "Solar Ember",
        tagline = "Beat-reactive furnace glow & rising embers",
        isLive = true,
        bgOuter = Color(0xFF0E0604),
        bgPanel = Color(0xAD1A0C08),
        bgElevated = Color(0xC72E160E),
        bgHover = Color(0xDB422014),
        bgCard = Color(0xBF22100B),
        stroke = Color(0x2EFF8A4C),
        strokeStrong = Color(0x57FFB85C),
        textPrimary = Color(0xFFFFF6F0),
        textSecondary = Color(0xFFCFB1A1),
        textMuted = Color(0xFF8F7264),
        accent = Color(0xFFFF6A2B),
        accentHover = Color(0xFFFF8A54),
        secondary = Color(0xFFFFC247),
        accentTint = Color(0x33FF6A2B),
        accentFg = Color(0xFFFFFFFF),
        danger = Color(0xFFFF4757),
        heroTintAlpha = 0.24f
    )

    val AbyssalBiolume = PulseThemeSpec(
        id = "abyssal-biolume",
        name = "Abyssal Biolume",
        tagline = "Deep sea light shafts, jellyfish & plankton",
        isLive = true,
        bgOuter = Color(0xFF020812),
        bgPanel = Color(0xA3051020),
        bgElevated = Color(0xBD0B1E38),
        bgHover = Color(0xD6132E52),
        bgCard = Color(0xB808162A),
        stroke = Color(0x2944D4FF),
        strokeStrong = Color(0x4D6EE4FF),
        textPrimary = Color(0xFFEEF9FF),
        textSecondary = Color(0xFF92B8D4),
        textMuted = Color(0xFF587F9E),
        accent = Color(0xFF24D8FF),
        accentHover = Color(0xFF62E5FF),
        secondary = Color(0xFF8066FF),
        accentTint = Color(0x2E24D8FF),
        accentFg = Color(0xFF03131E),
        danger = Color(0xFFFF5C8A),
        heroTintAlpha = 0.22f
    )

    val VelvetSynthwave = PulseThemeSpec(
        id = "velvet-synthwave",
        name = "Velvet Synthwave",
        tagline = "Retro sunset grid & horizon glow",
        isLive = true,
        bgOuter = Color(0xFF090414),
        bgPanel = Color(0xA8120922),
        bgElevated = Color(0xC220103A),
        bgHover = Color(0xDB301854),
        bgCard = Color(0xBD180C2C),
        stroke = Color(0x2EFF4FD8),
        strokeStrong = Color(0x57FFB347),
        textPrimary = Color(0xFFFDF4FF),
        textSecondary = Color(0xFFCCB0DC),
        textMuted = Color(0xFF8B6E9E),
        accent = Color(0xFFFF4FD8),
        accentHover = Color(0xFFFF80E4),
        secondary = Color(0xFFFFB347),
        accentTint = Color(0x33FF4FD8),
        accentFg = Color(0xFFFFFFFF),
        danger = Color(0xFFFF4D6D),
        heroTintAlpha = 0.24f
    )

    val EmeraldMatrix = PulseThemeSpec(
        id = "emerald-matrix",
        name = "Emerald Matrix",
        tagline = "Digital rain & cyber pulses",
        isLive = true,
        bgOuter = Color(0xFF020B06),
        bgPanel = Color(0xA804140C),
        bgElevated = Color(0xC20A2416),
        bgHover = Color(0xDB103622),
        bgCard = Color(0xBD071A10),
        stroke = Color(0x2E00F59B),
        strokeStrong = Color(0x5238F2FF),
        textPrimary = Color(0xFFECFFF6),
        textSecondary = Color(0xFF98CCB5),
        textMuted = Color(0xFF5C917B),
        accent = Color(0xFF00F59B),
        accentHover = Color(0xFF52FFC0),
        secondary = Color(0xFF38F2FF),
        accentTint = Color(0x2E00F59B),
        accentFg = Color(0xFF02140C),
        danger = Color(0xFFFF5566),
        heroTintAlpha = 0.22f
    )

    val CrimsonEclipse = PulseThemeSpec(
        id = "crimson-eclipse",
        name = "Crimson Eclipse",
        tagline = "Solar corona & orbiting embers",
        isLive = true,
        bgOuter = Color(0xFF0D0306),
        bgPanel = Color(0xAD18070D),
        bgElevated = Color(0xC72C0E18),
        bgHover = Color(0xDB401422),
        bgCard = Color(0xBF200A12),
        stroke = Color(0x33FF2E4C),
        strokeStrong = Color(0x57FF944D),
        textPrimary = Color(0xFFFFF3F5),
        textSecondary = Color(0xFFD4A8B1),
        textMuted = Color(0xFF926771),
        accent = Color(0xFFFF2E4C),
        accentHover = Color(0xFFFF5C74),
        secondary = Color(0xFFFF944D),
        accentTint = Color(0x33FF2E4C),
        accentFg = Color(0xFFFFFFFF),
        danger = Color(0xFFFF4D6D),
        heroTintAlpha = 0.24f
    )

    val GlacialPrism = PulseThemeSpec(
        id = "glacial-prism",
        name = "Glacial Prism",
        tagline = "Refracting ice shards & frost",
        isLive = true,
        bgOuter = Color(0xFF030912),
        bgPanel = Color(0xA3081322),
        bgElevated = Color(0xBD10233C),
        bgHover = Color(0xD6193456),
        bgCard = Color(0xB80B1A2E),
        stroke = Color(0x2E6EE7FF),
        strokeStrong = Color(0x52C4B5FD),
        textPrimary = Color(0xFFF2FAFF),
        textSecondary = Color(0xFFA2C4DC),
        textMuted = Color(0xFF6788A3),
        accent = Color(0xFF6EE7FF),
        accentHover = Color(0xFFA5F3FF),
        secondary = Color(0xFFC4B5FD),
        accentTint = Color(0x2E6EE7FF),
        accentFg = Color(0xFF04131C),
        danger = Color(0xFFFF5C8A),
        heroTintAlpha = 0.22f
    )

    val GoldenMirage = PulseThemeSpec(
        id = "golden-mirage",
        name = "Golden Mirage",
        tagline = "Desert dunes & shimmering heat",
        isLive = true,
        bgOuter = Color(0xFF0E0904),
        bgPanel = Color(0xAD1A1108),
        bgElevated = Color(0xC72E1E0E),
        bgHover = Color(0xDB422C14),
        bgCard = Color(0xBF22160A),
        stroke = Color(0x2EF5B942),
        strokeStrong = Color(0x57FF7B54),
        textPrimary = Color(0xFFFFF9EE),
        textSecondary = Color(0xFFD4BF9D),
        textMuted = Color(0xFF937F5F),
        accent = Color(0xFFF5B942),
        accentHover = Color(0xFFFFD16B),
        secondary = Color(0xFFFF7B54),
        accentTint = Color(0x33F5B942),
        accentFg = Color(0xFF180F04),
        danger = Color(0xFFFF5C6C),
        heroTintAlpha = 0.24f
    )

    val PulseCoral = PulseThemeSpec(
        id = "pulse-coral",
        name = "Pulse Coral",
        tagline = "Signature obsidian & electric coral",
        isLive = false,
        bgOuter = Color(0xFF090A0F),
        bgPanel = Color(0xFF10121A),
        bgElevated = Color(0xFF181C27),
        bgHover = Color(0xFF222737),
        bgCard = Color(0xFF141722),
        stroke = Color(0xFF222736),
        strokeStrong = Color(0xFF32394F),
        textPrimary = Color(0xFFF6F7FB),
        textSecondary = Color(0xFFA2A8BC),
        textMuted = Color(0xFF6F768C),
        accent = Color(0xFFFF3D68),
        accentHover = Color(0xFFFF5C80),
        secondary = Color(0xFF22F0C4),
        accentTint = Color(0x29FF3D68),
        accentFg = Color(0xFFFFFFFF),
        danger = Color(0xFFFF4D6D),
        heroTintAlpha = 0.22f
    )

    val AcidLime = PulseThemeSpec(
        id = "acid-lime",
        name = "Acid Lime",
        tagline = "Carbon dark & razor lime",
        isLive = false,
        bgOuter = Color(0xFF080A09),
        bgPanel = Color(0xFF101412),
        bgElevated = Color(0xFF18201C),
        bgHover = Color(0xFF212C27),
        bgCard = Color(0xFF131916),
        stroke = Color(0xFF222E28),
        strokeStrong = Color(0xFF34473D),
        textPrimary = Color(0xFFF4F8F5),
        textSecondary = Color(0xFF9FB0A6),
        textMuted = Color(0xFF6C7D73),
        accent = Color(0xFFC6FF2E),
        accentHover = Color(0xFFD8FF66),
        secondary = Color(0xFF22F0C4),
        accentTint = Color(0x26C6FF2E),
        accentFg = Color(0xFF090C08),
        danger = Color(0xFFFF5566),
        heroTintAlpha = 0.18f
    )

    val HotMagenta = PulseThemeSpec(
        id = "hot-magenta",
        name = "Hot Magenta",
        tagline = "Velvet plum & neon magenta",
        isLive = false,
        bgOuter = Color(0xFF0B080E),
        bgPanel = Color(0xFF130F18),
        bgElevated = Color(0xFF1E1726),
        bgHover = Color(0xFF2A2035),
        bgCard = Color(0xFF17121E),
        stroke = Color(0xFF2B2136),
        strokeStrong = Color(0xFF413252),
        textPrimary = Color(0xFFFBF6FF),
        textSecondary = Color(0xFFB4A3C4),
        textMuted = Color(0xFF7C6B8E),
        accent = Color(0xFFFF2E93),
        accentHover = Color(0xFFFF58A8),
        secondary = Color(0xFF22F0C4),
        accentTint = Color(0x2BFF2E93),
        accentFg = Color(0xFFFFFFFF),
        danger = Color(0xFFFF4D6D),
        heroTintAlpha = 0.22f
    )

    val SpotifyDark = PulseThemeSpec(
        id = "obsidian-emerald",
        name = "Spotify Dark",
        tagline = "Graphite slate & emerald green",
        isLive = false,
        bgOuter = Color(0xFF090A0C),
        bgPanel = Color(0xFF121316),
        bgElevated = Color(0xFF1E2024),
        bgHover = Color(0xFF292C32),
        bgCard = Color(0xFF17181C),
        stroke = Color(0xFF262930),
        strokeStrong = Color(0xFF393D47),
        textPrimary = Color(0xFFFFFFFF),
        textSecondary = Color(0xFFB3B7C0),
        textMuted = Color(0xFF787D88),
        accent = Color(0xFF1ED760),
        accentHover = Color(0xFF3BE477),
        secondary = Color(0xFF22F0C4),
        accentTint = Color(0x291ED760),
        accentFg = Color(0xFF041008),
        danger = Color(0xFFF3727F),
        heroTintAlpha = 0.18f
    )

    val MidnightMint = PulseThemeSpec(
        id = "midnight-neon",
        name = "Midnight Mint",
        tagline = "Deep navy & glacial mint",
        isLive = false,
        bgOuter = Color(0xFF060A10),
        bgPanel = Color(0xFF0D131F),
        bgElevated = Color(0xFF151F31),
        bgHover = Color(0xFF1E2C44),
        bgCard = Color(0xFF111827),
        stroke = Color(0xFF1E2C44),
        strokeStrong = Color(0xFF2D4266),
        textPrimary = Color(0xFFEEF6FF),
        textSecondary = Color(0xFF93ACCF),
        textMuted = Color(0xFF607798),
        accent = Color(0xFF22F0C4),
        accentHover = Color(0xFF5FF7D6),
        secondary = Color(0xFFFF3D68),
        accentTint = Color(0x2622F0C4),
        accentFg = Color(0xFF041310),
        danger = Color(0xFFFB7185),
        heroTintAlpha = 0.18f
    )

    val CatppuccinRose = PulseThemeSpec(
        id = "catppuccin-mocha",
        name = "Catppuccin Rose",
        tagline = "Mocha twilight & soft flamingo",
        isLive = false,
        bgOuter = Color(0xFF11111B),
        bgPanel = Color(0xFF181825),
        bgElevated = Color(0xFF242537),
        bgHover = Color(0xFF313244),
        bgCard = Color(0xFF1E1E2E),
        stroke = Color(0xFF313244),
        strokeStrong = Color(0xFF45475A),
        textPrimary = Color(0xFFCDD6F4),
        textSecondary = Color(0xFFA6ADC8),
        textMuted = Color(0xFF7F849C),
        accent = Color(0xFFF38BA8),
        accentHover = Color(0xFFF7A6BD),
        secondary = Color(0xFF94E2D5),
        accentTint = Color(0x29F38BA8),
        accentFg = Color(0xFF11111B),
        danger = Color(0xFFF38BA8),
        heroTintAlpha = 0.18f
    )

    val liveThemes: List<PulseThemeSpec> = listOf(
        CosmicDrift, AuroraBorealis, CyberRain, SakuraBreeze, SolarEmber, AbyssalBiolume,
        VelvetSynthwave, EmeraldMatrix, CrimsonEclipse, GlacialPrism, GoldenMirage
    )

    val staticThemes: List<PulseThemeSpec> = listOf(
        PulseCoral, AcidLime, HotMagenta, SpotifyDark, MidnightMint, CatppuccinRose
    )

    val allThemes: List<PulseThemeSpec> = liveThemes + staticThemes

    fun byId(id: String): PulseThemeSpec =
        allThemes.firstOrNull { it.id == id } ?: CosmicDrift
}

val LocalPulseTheme = staticCompositionLocalOf { PulseThemes.CosmicDrift }

private val PulseTypography = Typography(
    headlineLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 26.sp,
        lineHeight = 30.sp,
        letterSpacing = (-0.6).sp
    ),
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 21.sp,
        lineHeight = 25.sp,
        letterSpacing = (-0.4).sp
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 18.sp,
        lineHeight = 22.sp,
        letterSpacing = (-0.25).sp
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.sp,
        lineHeight = 20.sp
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 19.sp
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 16.sp
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.3.sp
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 11.sp,
        lineHeight = 14.sp,
        letterSpacing = 0.6.sp
    )
)

@Composable
fun PulsePlayTheme(
    spec: PulseThemeSpec,
    content: @Composable () -> Unit
) {
    val colorScheme = darkColorScheme(
        primary = spec.accent,
        onPrimary = spec.accentFg,
        secondary = spec.secondary,
        background = spec.bgOuter,
        onBackground = spec.textPrimary,
        surface = spec.bgPanel,
        onSurface = spec.textPrimary,
        surfaceVariant = spec.bgCard,
        onSurfaceVariant = spec.textSecondary,
        outline = spec.stroke,
        error = spec.danger
    )

    CompositionLocalProvider(LocalPulseTheme provides spec) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = PulseTypography,
            content = content
        )
    }
}

fun parseHexColor(hex: String, fallback: Color = Color(0xFF8B7DFF)): Color {
    return runCatching {
        val clean = hex.trim().removePrefix("#")
        val value = clean.toLong(16)
        when (clean.length) {
            6 -> Color((0xFF000000L or value).toInt())
            8 -> Color(value.toInt())
            else -> fallback
        }
    }.getOrDefault(fallback)
}
