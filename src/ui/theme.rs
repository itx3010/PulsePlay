use gpui::{Hsla, Rgba, rgba};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub live: bool,
    pub bg_outer: Hsla,
    pub bg_panel: Hsla,
    pub bg_elevated: Hsla,
    pub bg_hover: Hsla,
    pub bg_card: Hsla,
    pub stroke: Hsla,
    pub stroke_strong: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub secondary: Hsla,
    pub accent_tint: Hsla,
    pub accent_fg: Hsla,
    pub danger: Hsla,
}

fn c(hex_rgba: u32) -> Hsla {
    Rgba::from(rgba(hex_rgba)).into()
}

pub fn all_themes() -> Vec<ThemePalette> {
    vec![
        ThemePalette {
            id: "cosmic-drift",
            name: "Cosmic Drift",
            subtitle: "Stars & asteroids",
            live: true,
            bg_outer: c(0x03050dff),
            bg_panel: c(0x080c1af0),
            bg_elevated: c(0x121a34f2),
            bg_hover: c(0x1e2a50f5),
            bg_card: c(0x0c1226f0),
            stroke: c(0x8aaaff29),
            stroke_strong: c(0xa8c4ff4d),
            text_primary: c(0xf2f5ffff),
            text_secondary: c(0xa4b2d6ff),
            text_muted: c(0x6c7ba3ff),
            accent: c(0x8b7dffff),
            accent_hover: c(0xa69bffff),
            secondary: c(0x38e8ffff),
            accent_tint: c(0x8b7dff33),
            accent_fg: c(0xffffffff),
            danger: c(0xff5c8aff),
        },
        ThemePalette {
            id: "aurora-borealis",
            name: "Aurora Borealis",
            subtitle: "Northern lights",
            live: true,
            bg_outer: c(0x030b10ff),
            bg_panel: c(0x061118f0),
            bg_elevated: c(0x0d212cf2),
            bg_hover: c(0x153240f5),
            bg_card: c(0x091822f0),
            stroke: c(0x4ae8c629),
            stroke_strong: c(0x72f6da4d),
            text_primary: c(0xeffcf8ff),
            text_secondary: c(0x9ac4bcff),
            text_muted: c(0x628c85ff),
            accent: c(0x2ef2b8ff),
            accent_hover: c(0x62f7cbff),
            secondary: c(0xa855f7ff),
            accent_tint: c(0x2ef2b82e),
            accent_fg: c(0x031510ff),
            danger: c(0xff5c8aff),
        },
        ThemePalette {
            id: "cyber-rain",
            name: "Cyber Rain",
            subtitle: "Neon rain & bokeh",
            live: true,
            bg_outer: c(0x05040dff),
            bg_panel: c(0x0b091af0),
            bg_elevated: c(0x171232f2),
            bg_hover: c(0x241c4af5),
            bg_card: c(0x100d26f0),
            stroke: c(0x00e5ff2e),
            stroke_strong: c(0xff2a8557),
            text_primary: c(0xf2f7ffff),
            text_secondary: c(0x9bb4d8ff),
            text_muted: c(0x677ca0ff),
            accent: c(0x00e5ffff),
            accent_hover: c(0x52eeffff),
            secondary: c(0xff2a85ff),
            accent_tint: c(0x00e5ff2e),
            accent_fg: c(0x03131aff),
            danger: c(0xff2a85ff),
        },
        ThemePalette {
            id: "sakura-breeze",
            name: "Sakura Breeze",
            subtitle: "Petals & fireflies",
            live: true,
            bg_outer: c(0x0d0710ff),
            bg_panel: c(0x180d1cf0),
            bg_elevated: c(0x2a1830f2),
            bg_hover: c(0x3a2242f5),
            bg_card: c(0x1f1124f0),
            stroke: c(0xffa8cc2b),
            stroke_strong: c(0xffc4dc52),
            text_primary: c(0xfff5faff),
            text_secondary: c(0xcbb0c4ff),
            text_muted: c(0x8c7086ff),
            accent: c(0xff8fb8ff),
            accent_hover: c(0xffadc9ff),
            secondary: c(0xffd6a5ff),
            accent_tint: c(0xff8fb833),
            accent_fg: c(0x1d0914ff),
            danger: c(0xff5c77ff),
        },
        ThemePalette {
            id: "solar-ember",
            name: "Solar Ember",
            subtitle: "Rising fire sparks",
            live: true,
            bg_outer: c(0x0e0604ff),
            bg_panel: c(0x1a0c08f0),
            bg_elevated: c(0x2e160ef2),
            bg_hover: c(0x422014f5),
            bg_card: c(0x22100bf0),
            stroke: c(0xff8a4c2e),
            stroke_strong: c(0xffb85c57),
            text_primary: c(0xfff6f0ff),
            text_secondary: c(0xcfb1a1ff),
            text_muted: c(0x8f7264ff),
            accent: c(0xff6a2bff),
            accent_hover: c(0xff8a54ff),
            secondary: c(0xffc247ff),
            accent_tint: c(0xff6a2b33),
            accent_fg: c(0xffffffff),
            danger: c(0xff4757ff),
        },
        ThemePalette {
            id: "abyssal-biolume",
            name: "Abyssal Biolume",
            subtitle: "Deep sea jellyfish",
            live: true,
            bg_outer: c(0x020812ff),
            bg_panel: c(0x051020f0),
            bg_elevated: c(0x0b1e38f2),
            bg_hover: c(0x132e52f5),
            bg_card: c(0x08162af0),
            stroke: c(0x44d4ff29),
            stroke_strong: c(0x6ee4ff4d),
            text_primary: c(0xeef9ffff),
            text_secondary: c(0x92b8d4ff),
            text_muted: c(0x587f9eff),
            accent: c(0x24d8ffff),
            accent_hover: c(0x62e5ffff),
            secondary: c(0x8066ffff),
            accent_tint: c(0x24d8ff2e),
            accent_fg: c(0x03131eff),
            danger: c(0xff5c8aff),
        },
        ThemePalette {
            id: "pulse-coral",
            name: "Pulse Coral",
            subtitle: "Signature PulsePlay dark",
            live: false,
            bg_outer: c(0x090a0fff),
            bg_panel: c(0x10121aff),
            bg_elevated: c(0x181c27ff),
            bg_hover: c(0x222737ff),
            bg_card: c(0x141722ff),
            stroke: c(0x222736ff),
            stroke_strong: c(0x32394fff),
            text_primary: c(0xf6f7fbff),
            text_secondary: c(0xa2a8bcff),
            text_muted: c(0x6f768cff),
            accent: c(0xff3d68ff),
            accent_hover: c(0xff5c80ff),
            secondary: c(0x22f0c4ff),
            accent_tint: c(0xff3d6829),
            accent_fg: c(0xffffffff),
            danger: c(0xff4d6dff),
        },
        ThemePalette {
            id: "acid-lime",
            name: "Acid Lime",
            subtitle: "High-voltage neon lime",
            live: false,
            bg_outer: c(0x080a09ff),
            bg_panel: c(0x101412ff),
            bg_elevated: c(0x18201cff),
            bg_hover: c(0x212c27ff),
            bg_card: c(0x131916ff),
            stroke: c(0x222e28ff),
            stroke_strong: c(0x34473dff),
            text_primary: c(0xf4f8f5ff),
            text_secondary: c(0x9fb0a6ff),
            text_muted: c(0x6c7d73ff),
            accent: c(0xc6ff2eff),
            accent_hover: c(0xd8ff66ff),
            secondary: c(0x22f0c4ff),
            accent_tint: c(0xc6ff2e26),
            accent_fg: c(0x090c08ff),
            danger: c(0xff5566ff),
        },
        ThemePalette {
            id: "hot-magenta",
            name: "Hot Magenta",
            subtitle: "Electric violet & pink",
            live: false,
            bg_outer: c(0x0b080eff),
            bg_panel: c(0x130f18ff),
            bg_elevated: c(0x1e1726ff),
            bg_hover: c(0x2a2035ff),
            bg_card: c(0x17121eff),
            stroke: c(0x2b2136ff),
            stroke_strong: c(0x413252ff),
            text_primary: c(0xfbf6ffff),
            text_secondary: c(0xb4a3c4ff),
            text_muted: c(0x7c6b8eff),
            accent: c(0xff2e93ff),
            accent_hover: c(0xff58a8ff),
            secondary: c(0x22f0c4ff),
            accent_tint: c(0xff2e932b),
            accent_fg: c(0xffffffff),
            danger: c(0xff4d6dff),
        },
        ThemePalette {
            id: "obsidian-emerald",
            name: "Spotify Dark",
            subtitle: "Obsidian & emerald green",
            live: false,
            bg_outer: c(0x090a0cff),
            bg_panel: c(0x121316ff),
            bg_elevated: c(0x1e2024ff),
            bg_hover: c(0x292c32ff),
            bg_card: c(0x17181cff),
            stroke: c(0x262930ff),
            stroke_strong: c(0x393d47ff),
            text_primary: c(0xffffffff),
            text_secondary: c(0xb3b7c0ff),
            text_muted: c(0x787d88ff),
            accent: c(0x1ed760ff),
            accent_hover: c(0x3be477ff),
            secondary: c(0x22f0c4ff),
            accent_tint: c(0x1ed76029),
            accent_fg: c(0x041008ff),
            danger: c(0xf3727fff),
        },
        ThemePalette {
            id: "midnight-neon",
            name: "Midnight Mint",
            subtitle: "Deep slate & bright mint",
            live: false,
            bg_outer: c(0x060a10ff),
            bg_panel: c(0x0d131fff),
            bg_elevated: c(0x151f31ff),
            bg_hover: c(0x1e2c44ff),
            bg_card: c(0x111827ff),
            stroke: c(0x1e2c44ff),
            stroke_strong: c(0x2d4266ff),
            text_primary: c(0xeef6ffff),
            text_secondary: c(0x93accfff),
            text_muted: c(0x607798ff),
            accent: c(0x22f0c4ff),
            accent_hover: c(0x5ff7d6ff),
            secondary: c(0xff3d68ff),
            accent_tint: c(0x22f0c426),
            accent_fg: c(0x041310ff),
            danger: c(0xfb7185ff),
        },
        ThemePalette {
            id: "catppuccin-mocha",
            name: "Catppuccin Rose",
            subtitle: "Mocha & flamingo rose",
            live: false,
            bg_outer: c(0x11111bff),
            bg_panel: c(0x181825ff),
            bg_elevated: c(0x242537ff),
            bg_hover: c(0x313244ff),
            bg_card: c(0x1e1e2eff),
            stroke: c(0x313244ff),
            stroke_strong: c(0x45475aff),
            text_primary: c(0xcdd6f4ff),
            text_secondary: c(0xa6adc8ff),
            text_muted: c(0x7f849cff),
            accent: c(0xf38ba8ff),
            accent_hover: c(0xf7a6bdff),
            secondary: c(0x94e2d5ff),
            accent_tint: c(0xf38ba829),
            accent_fg: c(0x11111bff),
            danger: c(0xf38ba8ff),
        },
    ]
}

pub fn theme_by_id(id: &str) -> ThemePalette {
    let themes = all_themes();
    themes
        .iter()
        .copied()
        .find(|t| t.id == id)
        .unwrap_or_else(|| {
            themes
                .iter()
                .copied()
                .find(|t| t.id == "pulse-coral")
                .unwrap_or(themes[0])
        })
}

pub fn hex_color_or(raw: &str, fallback: Hsla) -> Hsla {
    let clean = raw.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let Ok(rgb) = u32::from_str_radix(clean, 16) {
            return c((rgb << 8) | 0xff);
        }
    }
    fallback
}

impl ThemePalette {
    pub fn with_dynamic_accent(mut self, accent: Hsla) -> Self {
        let vivid = Hsla {
            a: 1.0,
            ..accent
        };
        self.accent = vivid;
        self.accent_hover = Hsla {
            l: (vivid.l + 0.08).min(0.88),
            a: 1.0,
            ..vivid
        };
        self.accent_tint = Hsla {
            a: 0.22,
            ..vivid
        };
        self.accent_fg = if vivid.l > 0.62 {
            c(0x06080dff)
        } else {
            c(0xffffffff)
        };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_twelve_themes_registered_with_six_live_and_six_static() {
        let themes = all_themes();
        assert_eq!(themes.len(), 12);
        assert_eq!(themes.iter().filter(|t| t.live).count(), 6);
        assert_eq!(themes.iter().filter(|t| !t.live).count(), 6);
        assert_eq!(theme_by_id("unknown-theme").id, "pulse-coral");
        assert_eq!(theme_by_id("cyber-rain").name, "Cyber Rain");
    }

    #[test]
    fn test_with_dynamic_accent_preserves_surface_and_updates_tint() {
        let base = theme_by_id("pulse-coral");
        let teal = c(0x14d8c8ff);
        let adapted = base.with_dynamic_accent(teal);
        assert_eq!(adapted.bg_panel, base.bg_panel);
        assert_eq!(adapted.text_primary, base.text_primary);
        assert_eq!(adapted.accent.h, teal.h);
        assert!((adapted.accent_tint.a - 0.22).abs() < 0.01);
        assert!(adapted.accent_hover.l >= adapted.accent.l);
    }
}
