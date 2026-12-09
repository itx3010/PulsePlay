use crate::ui::theme::ThemePalette;
use gpui::{
    canvas, point, prelude::*, px, quad, size, Bounds, Corners, Edges, Hsla, IntoElement,
    PathBuilder, Window,
};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveSceneKind {
    CosmicDrift,
    AuroraBorealis,
    CyberRain,
    SakuraBreeze,
    SolarEmber,
    AbyssalBiolume,
}

pub fn scene_for_theme_id(id: &str) -> Option<LiveSceneKind> {
    match id {
        "cosmic-drift" => Some(LiveSceneKind::CosmicDrift),
        "aurora-borealis" => Some(LiveSceneKind::AuroraBorealis),
        "cyber-rain" => Some(LiveSceneKind::CyberRain),
        "sakura-breeze" => Some(LiveSceneKind::SakuraBreeze),
        "solar-ember" => Some(LiveSceneKind::SolarEmber),
        "abyssal-biolume" => Some(LiveSceneKind::AbyssalBiolume),
        _ => None,
    }
}

fn hash_unit(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

fn with_alpha(mut color: Hsla, alpha: f32) -> Hsla {
    color.a = alpha.clamp(0.0, 1.0);
    color
}

fn paint_disc(window: &mut Window, cx: f32, cy: f32, radius: f32, color: Hsla) {
    if radius <= 0.25 || color.a <= 0.002 {
        return;
    }
    let d = radius * 2.0;
    window.paint_quad(quad(
        Bounds::new(point(px(cx - radius), px(cy - radius)), size(px(d), px(d))),
        Corners::all(px(radius)),
        color,
        Edges::default(),
        Hsla::transparent_black(),
        Default::default(),
    ));
}

pub fn render_live_backdrop(
    theme: ThemePalette,
    elapsed_secs: f32,
    energy: f32,
    bass: f32,
) -> Option<impl IntoElement> {
    let scene = scene_for_theme_id(theme.id)?;
    let energy = energy.clamp(0.0, 1.0);
    let bass = bass.clamp(0.0, 1.0);

    Some(
        canvas(
            move |_bounds, _window, _cx| {},
            move |bounds, (), window, _cx| {
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                if w <= 1.0 || h <= 1.0 {
                    return;
                }
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                match scene {
                    LiveSceneKind::CosmicDrift => {
                        paint_cosmic(window, ox, oy, w, h, elapsed_secs, energy, bass, theme);
                    }
                    LiveSceneKind::AuroraBorealis => {
                        paint_aurora(window, ox, oy, w, h, elapsed_secs, energy, bass, theme);
                    }
                    LiveSceneKind::CyberRain => {
                        paint_cyber_rain(window, ox, oy, w, h, elapsed_secs, energy, bass, theme);
                    }
                    LiveSceneKind::SakuraBreeze => {
                        paint_sakura(window, ox, oy, w, h, elapsed_secs, energy, bass, theme);
                    }
                    LiveSceneKind::SolarEmber => {
                        paint_solar_ember(window, ox, oy, w, h, elapsed_secs, energy, bass, theme);
                    }
                    LiveSceneKind::AbyssalBiolume => {
                        paint_abyssal(window, ox, oy, w, h, elapsed_secs, energy, bass, theme);
                    }
                }
            },
        )
        .absolute()
        .inset_0(),
    )
}

fn paint_cosmic(
    window: &mut Window,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    t: f32,
    energy: f32,
    bass: f32,
    theme: ThemePalette,
) {
    let pulse = 1.0 + bass * 0.35;
    paint_disc(
        window,
        ox + w * 0.18 + (t * 0.14).sin() * 24.0,
        oy + h * 0.24 + (t * 0.11).cos() * 18.0,
        210.0 * pulse,
        with_alpha(theme.accent, 0.11 + bass * 0.08),
    );
    paint_disc(
        window,
        ox + w * 0.82 + (t * 0.12).cos() * 26.0,
        oy + h * 0.72 + (t * 0.09).sin() * 20.0,
        240.0 * (1.0 + energy * 0.28),
        with_alpha(theme.secondary, 0.09 + energy * 0.07),
    );

    for i in 0..84u32 {
        let depth = 0.25 + hash_unit(i * 3 + 1) * 0.75;
        let speed = 6.0 + depth * 22.0 + energy * 18.0;
        let x0 = hash_unit(i * 3 + 2) * w;
        let y0 = hash_unit(i * 3 + 3) * h;
        let x = ox + (x0 - t * speed).rem_euclid(w);
        let y = oy + (y0 + (t * 0.2 + i as f32).sin() * 4.0).rem_euclid(h);
        let twinkle = 0.45 + 0.55 * (t * (1.4 + depth * 2.4) + i as f32).sin().abs();
        let radius = 0.9 + depth * 1.8 + bass * 0.5;
        let col = if i % 7 == 0 {
            theme.secondary
        } else if i % 5 == 0 {
            theme.accent_hover
        } else {
            theme.text_primary
        };
        paint_disc(window, x, y, radius, with_alpha(col, 0.22 + twinkle * 0.58));
    }

    let meteor_cycle = (t * 0.38).fract();
    if meteor_cycle < 0.28 {
        let p = meteor_cycle / 0.28;
        let sx = ox + w * (0.15 + 0.75 * p);
        let sy = oy + h * (0.08 + 0.34 * p);
        let len = 68.0 + bass * 42.0;
        let mut pb = PathBuilder::stroke(px(1.8));
        pb.move_to(point(px(sx), px(sy)));
        pb.line_to(point(px(sx - len), px(sy - len * 0.38)));
        if let Ok(path) = pb.build() {
            window.paint_path(
                path,
                with_alpha(theme.secondary, (1.0 - p) * (0.45 + energy * 0.4)),
            );
        }
    }
}

fn paint_aurora(
    window: &mut Window,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    t: f32,
    energy: f32,
    bass: f32,
    theme: ThemePalette,
) {
    let ribbon_colors = [theme.accent, theme.secondary, theme.accent_hover];
    let steps = 28usize;

    for (r_idx, &base_col) in ribbon_colors.iter().enumerate() {
        let rf = r_idx as f32;
        let y_base = oy + h * (0.22 + rf * 0.16);
        let band_h = h * (0.12 + bass * 0.08);
        let mut pb = PathBuilder::fill();

        let amp = 26.0 + energy * 34.0;
        for s in 0..=steps {
            let frac = s as f32 / steps as f32;
            let x = ox + frac * w;
            let wave = (frac * TAU * (1.2 + rf * 0.35) + t * (0.45 + rf * 0.15)).sin() * amp
                + (frac * TAU * 2.3 - t * 0.3).cos() * 14.0;
            let pt = point(px(x), px(y_base + wave));
            if s == 0 {
                pb.move_to(pt);
            } else {
                pb.line_to(pt);
            }
        }
        for s in (0..=steps).rev() {
            let frac = s as f32 / steps as f32;
            let x = ox + frac * w;
            let wave = (frac * TAU * (1.2 + rf * 0.35) + t * (0.45 + rf * 0.15)).sin() * amp
                + (frac * TAU * 2.3 - t * 0.3).cos() * 14.0;
            pb.line_to(point(px(x), px(y_base + wave + band_h)));
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, with_alpha(base_col, 0.12 + energy * 0.12));
        }
    }

    for i in 0..52u32 {
        let x = ox + (hash_unit(i * 5 + 1) * w + t * 5.0).rem_euclid(w);
        let y = oy + (hash_unit(i * 5 + 2) * h - t * 7.0).rem_euclid(h);
        let alpha = 0.2 + 0.45 * (t * 1.8 + i as f32).sin().abs();
        paint_disc(
            window,
            x,
            y,
            1.1 + hash_unit(i * 5 + 3) * 1.6,
            with_alpha(theme.text_primary, alpha),
        );
    }
}

fn paint_cyber_rain(
    window: &mut Window,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    t: f32,
    energy: f32,
    bass: f32,
    theme: ThemePalette,
) {
    for i in 0..12u32 {
        let bx = ox + hash_unit(i * 7 + 1) * w;
        let by = oy + hash_unit(i * 7 + 2) * h;
        let br = (42.0 + hash_unit(i * 7 + 3) * 78.0) * (1.0 + bass * 0.25);
        let col = if i % 2 == 0 {
            theme.accent
        } else {
            theme.secondary
        };
        paint_disc(window, bx, by, br, with_alpha(col, 0.06 + bass * 0.06));
    }

    let drop_speed = 240.0 + energy * 220.0;
    for i in 0..56u32 {
        let x0 = hash_unit(i * 4 + 1) * (w + 160.0);
        let y0 = hash_unit(i * 4 + 2) * h;
        let depth = 0.4 + hash_unit(i * 4 + 3) * 0.6;
        let y = oy + (y0 + t * drop_speed * depth).rem_euclid(h + 60.0) - 30.0;
        let x = ox + (x0 - (y - oy) * 0.22).rem_euclid(w + 80.0) - 40.0;
        let len = 18.0 + depth * 28.0 + bass * 16.0;
        let mut pb = PathBuilder::stroke(px(1.0 + depth * 0.8));
        pb.move_to(point(px(x), px(y)));
        pb.line_to(point(px(x - len * 0.22), px(y + len)));
        if let Ok(path) = pb.build() {
            let col = if i % 3 == 0 {
                theme.secondary
            } else {
                theme.accent
            };
            window.paint_path(path, with_alpha(col, 0.18 + depth * 0.34));
        }
    }
}

fn paint_sakura(
    window: &mut Window,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    t: f32,
    energy: f32,
    bass: f32,
    theme: ThemePalette,
) {
    paint_disc(
        window,
        ox + w * 0.84,
        oy + h * 0.16,
        145.0 * (1.0 + bass * 0.16),
        with_alpha(theme.accent, 0.12 + bass * 0.06),
    );

    for i in 0..42u32 {
        let depth = 0.35 + hash_unit(i * 5 + 1) * 0.65;
        let vx = 22.0 + depth * 28.0 + energy * 24.0;
        let vy = 18.0 + depth * 26.0;
        let x = ox
            + (hash_unit(i * 5 + 2) * w + t * vx + (t * 1.4 + i as f32).sin() * 24.0)
                .rem_euclid(w);
        let y = oy + (hash_unit(i * 5 + 3) * h + t * vy).rem_euclid(h);
        let rx = 3.5 + depth * 4.5;
        let ry = rx * 0.55;
        let angle = t * (0.8 + depth) + i as f32;
        let ca = angle.cos();
        let sa = angle.sin();
        let mut pb = PathBuilder::fill();
        pb.move_to(point(px(x + rx * ca), px(y + rx * sa)));
        pb.line_to(point(px(x - ry * sa), px(y + ry * ca)));
        pb.line_to(point(px(x - rx * ca), px(y - rx * sa)));
        pb.line_to(point(px(x + ry * sa), px(y - ry * ca)));
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, with_alpha(theme.accent, 0.24 + depth * 0.42));
        }
    }

    for i in 0..22u32 {
        let x = ox + (hash_unit(i * 6 + 4) * w + (t * 0.6 + i as f32).sin() * 30.0).rem_euclid(w);
        let y = oy + (hash_unit(i * 6 + 5) * h + (t * 0.5 + i as f32).cos() * 22.0).rem_euclid(h);
        let glow = 0.3 + 0.7 * (t * 2.2 + i as f32).sin().abs();
        paint_disc(
            window,
            x,
            y,
            2.2 + bass * 1.8,
            with_alpha(theme.secondary, glow * 0.65),
        );
    }
}

fn paint_solar_ember(
    window: &mut Window,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    t: f32,
    energy: f32,
    bass: f32,
    theme: ThemePalette,
) {
    paint_disc(
        window,
        ox + w * 0.5,
        oy + h * 1.04,
        w * 0.42 * (1.0 + bass * 0.22),
        with_alpha(theme.accent, 0.14 + bass * 0.1),
    );
    paint_disc(
        window,
        ox + w * 0.25,
        oy + h * 0.96,
        190.0 * (1.0 + energy * 0.2),
        with_alpha(theme.secondary, 0.1 + energy * 0.08),
    );

    for i in 0..64u32 {
        let depth = 0.3 + hash_unit(i * 5 + 1) * 0.7;
        let rise = 24.0 + depth * 56.0 + energy * 50.0;
        let y_rel = (hash_unit(i * 5 + 2) * h - t * rise).rem_euclid(h);
        let sway = (t * (1.2 + depth) + i as f32).sin() * (14.0 + depth * 18.0);
        let x = ox + (hash_unit(i * 5 + 3) * w + sway).rem_euclid(w);
        let y = oy + y_rel;
        let life = 1.0 - (y_rel / h);
        let r = (1.4 + depth * 2.8 + bass * 1.2) * (0.45 + 0.55 * (1.0 - life));
        let col = if i % 3 == 0 {
            theme.secondary
        } else {
            theme.accent
        };
        paint_disc(window, x, y, r, with_alpha(col, (1.0 - life * 0.75) * 0.72));
    }
}

fn paint_abyssal(
    window: &mut Window,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    t: f32,
    energy: f32,
    bass: f32,
    theme: ThemePalette,
) {
    for i in 0..4u32 {
        let fi = i as f32;
        let top_x = ox + w * (0.14 + fi * 0.24) + (t * 0.22 + fi).sin() * 28.0;
        let bot_x = top_x + 90.0 + (t * 0.18 + fi).cos() * 34.0;
        let half = 48.0 + bass * 22.0;
        let mut pb = PathBuilder::fill();
        pb.move_to(point(px(top_x - half * 0.45), px(oy)));
        pb.line_to(point(px(top_x + half * 0.45), px(oy)));
        pb.line_to(point(px(bot_x + half), px(oy + h)));
        pb.line_to(point(px(bot_x - half), px(oy + h)));
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, with_alpha(theme.accent, 0.055 + energy * 0.045));
        }
    }

    for i in 0..5u32 {
        let fi = i as f32;
        let jx = ox + (hash_unit(i * 9 + 1) * w + (t * 0.25 + fi).sin() * 35.0).rem_euclid(w);
        let jy = oy + (hash_unit(i * 9 + 2) * h - t * (9.0 + fi * 2.0)).rem_euclid(h);
        let bell = (18.0 + fi * 5.0) * (1.0 + (t * 2.0 + fi).sin() * 0.1 + bass * 0.22);
        paint_disc(
            window,
            jx,
            jy,
            bell,
            with_alpha(theme.secondary, 0.16 + bass * 0.12),
        );
        let mut pb = PathBuilder::stroke(px(1.2));
        pb.move_to(point(px(jx - bell * 0.35), px(jy + bell * 0.6)));
        pb.line_to(point(
            px(jx - bell * 0.2 + (t * 2.4 + fi).sin() * 8.0),
            px(jy + bell * 2.1),
        ));
        pb.move_to(point(px(jx + bell * 0.35), px(jy + bell * 0.6)));
        pb.line_to(point(
            px(jx + bell * 0.2 + (t * 2.4 + fi + 1.0).sin() * 8.0),
            px(jy + bell * 2.1),
        ));
        if let Ok(path) = pb.build() {
            window.paint_path(path, with_alpha(theme.accent, 0.25 + energy * 0.2));
        }
    }

    for i in 0..46u32 {
        let x = ox + (hash_unit(i * 4 + 1) * w + (t * 0.4 + i as f32).sin() * 18.0).rem_euclid(w);
        let y = oy + (hash_unit(i * 4 + 2) * h - t * 11.0).rem_euclid(h);
        let pulse = 0.25 + 0.75 * (t * 1.9 + i as f32).sin().abs();
        let col = if i % 2 == 0 {
            theme.accent
        } else {
            theme.secondary
        };
        paint_disc(window, x, y, 1.5 + bass * 1.2, with_alpha(col, pulse * 0.55));
    }
}

pub fn interpolate_visualizer_bars(
    bands: &[f32; 8],
    elapsed_secs: f32,
    is_playing: bool,
    bar_count: usize,
) -> Vec<f32> {
    if bar_count == 0 {
        return Vec::new();
    }
    let last_band = (bands.len() - 1) as f32;
    (0..bar_count)
        .map(|i| {
            let norm = if bar_count > 1 {
                i as f32 / (bar_count - 1) as f32
            } else {
                0.5
            };
            let dist_from_center = (norm * 2.0 - 1.0).abs();
            let band_pos = dist_from_center * last_band;
            let lo = (band_pos.floor() as usize).min(bands.len() - 1);
            let hi = (lo + 1).min(bands.len() - 1);
            let frac = band_pos - lo as f32;
            let sampled = (bands[lo] * (1.0 - frac) + bands[hi] * frac).clamp(0.0, 1.0);
            let ripple =
                ((elapsed_secs * 3.4 + i as f32 * 0.42).sin() * 0.5 + 0.5) * if is_playing { 0.14 } else { 0.08 };
            let envelope = 0.35 + 0.65 * (norm * std::f32::consts::PI).sin();
            if is_playing {
                (sampled * 0.86 + ripple * envelope).clamp(0.06, 1.0)
            } else {
                (0.06 + ripple * envelope).clamp(0.05, 0.24)
            }
        })
        .collect()
}

pub fn render_pulse_ambient_glow(
    theme: ThemePalette,
    elapsed_secs: f32,
    energy: f32,
    bass: f32,
) -> impl IntoElement {
    let energy = energy.clamp(0.0, 1.0);
    let bass = bass.clamp(0.0, 1.0);

    canvas(
        move |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 1.0 || h <= 1.0 {
                return;
            }
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let base = w.min(h);

            paint_disc(
                window,
                ox + w * 0.28 + (elapsed_secs * 0.28).sin() * 34.0,
                oy + h * 0.46 + (elapsed_secs * 0.21).cos() * 24.0,
                base * (0.34 + bass * 0.14),
                with_alpha(theme.accent, 0.14 + bass * 0.12),
            );
            paint_disc(
                window,
                ox + w * 0.72 + (elapsed_secs * 0.23).cos() * 30.0,
                oy + h * 0.52 + (elapsed_secs * 0.19).sin() * 26.0,
                base * (0.32 + energy * 0.12),
                with_alpha(theme.secondary, 0.11 + energy * 0.1),
            );
            paint_disc(
                window,
                ox + w * 0.5,
                oy + h * 0.5,
                base * (0.2 + bass * 0.08),
                with_alpha(theme.accent_hover, 0.06 + bass * 0.07),
            );
        },
    )
    .absolute()
    .inset_0()
}

pub fn render_pulse_visualizer(
    theme: ThemePalette,
    bands: [f32; 8],
    energy: f32,
    bass: f32,
    elapsed_secs: f32,
    is_playing: bool,
) -> impl IntoElement {
    let energy = energy.clamp(0.0, 1.0);
    let bass = bass.clamp(0.0, 1.0);

    canvas(
        move |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 4.0 || h <= 4.0 {
                return;
            }
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let bar_count = 32usize;
            let levels = interpolate_visualizer_bars(&bands, elapsed_secs, is_playing, bar_count);
            let gap = 5.0;
            let bar_w = ((w - gap * (bar_count as f32 - 1.0)) / bar_count as f32).max(3.0);
            let baseline_y = oy + h * 0.74;
            let max_up = h * 0.66;
            let max_down = h * 0.2;

            let mut baseline_pb = PathBuilder::stroke(px(1.0));
            baseline_pb.move_to(point(px(ox), px(baseline_y)));
            baseline_pb.line_to(point(px(ox + w), px(baseline_y)));
            if let Ok(path) = baseline_pb.build() {
                window.paint_path(path, with_alpha(theme.stroke_strong, 0.55));
            }

            for (i, level) in levels.iter().enumerate() {
                let x = ox + i as f32 * (bar_w + gap);
                let up_h = (4.0 + level * max_up).clamp(4.0, max_up);
                let down_h = (2.0 + level * max_down).clamp(2.0, max_down);
                let radius = (bar_w * 0.5).min(4.0);

                let t = i as f32 / (bar_count - 1) as f32;
                let base_col = if (t - 0.5).abs() < 0.24 {
                    theme.accent
                } else if i % 2 == 0 {
                    theme.accent_hover
                } else {
                    theme.secondary
                };
                let bar_alpha = 0.58 + level * 0.42;

                window.paint_quad(quad(
                    Bounds::new(
                        point(px(x), px(baseline_y - up_h)),
                        size(px(bar_w), px(up_h)),
                    ),
                    Corners::all(px(radius)),
                    with_alpha(base_col, bar_alpha),
                    Edges::default(),
                    Hsla::transparent_black(),
                    Default::default(),
                ));

                window.paint_quad(quad(
                    Bounds::new(
                        point(px(x), px(baseline_y + 2.0)),
                        size(px(bar_w), px(down_h)),
                    ),
                    Corners::all(px(radius)),
                    with_alpha(base_col, (0.16 + energy * 0.16 + bass * 0.1).min(0.42)),
                    Edges::default(),
                    Hsla::transparent_black(),
                    Default::default(),
                ));
            }
        },
    )
    .w_full()
    .h_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::all_themes;

    #[test]
    fn test_every_live_theme_maps_to_a_gpu_scene_and_static_themes_do_not() {
        for theme in all_themes() {
            if theme.live {
                assert!(
                    scene_for_theme_id(theme.id).is_some(),
                    "missing live scene for {}",
                    theme.id
                );
            } else {
                assert!(
                    scene_for_theme_id(theme.id).is_none(),
                    "unexpected live scene for static theme {}",
                    theme.id
                );
            }
        }
    }

    #[test]
    fn test_hash_unit_stays_in_unit_interval() {
        for seed in 0..1000u32 {
            let v = hash_unit(seed);
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn test_interpolate_visualizer_bars_respects_count_and_bounds() {
        let bands = [1.0, 0.9, 0.8, 0.6, 0.5, 0.4, 0.2, 0.1];
        let playing = interpolate_visualizer_bars(&bands, 1.5, true, 32);
        assert_eq!(playing.len(), 32);
        assert!(playing.iter().all(|v| (0.06..=1.0).contains(v)));
        assert!(playing[15] > playing[0]);

        let idle = interpolate_visualizer_bars(&bands, 1.5, false, 32);
        assert_eq!(idle.len(), 32);
        assert!(idle.iter().all(|v| (0.05..=0.24).contains(v)));
        assert!(interpolate_visualizer_bars(&bands, 0.0, true, 0).is_empty());
    }
}
