use gpui::{
    div, point, prelude::*, px, quad, relative, size, Bounds, Corners, Edges, Hsla, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
};
use std::cell::Cell;
use std::rc::Rc;

pub const WAVEFORM_BAR_COUNT: usize = 72;

fn fnv1a_hash(text: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for byte in text.bytes() {
        h ^= u32::from(byte);
        h = h.wrapping_mul(16777619);
    }
    h
}

pub fn generate_heartbeat_profile(seed: &str, bar_count: usize) -> Vec<f32> {
    if bar_count == 0 {
        return Vec::new();
    }
    let key = if seed.trim().is_empty() {
        "pulseplay"
    } else {
        seed.trim()
    };
    let mut s = fnv1a_hash(key);
    let mut next_rand = || -> f32 {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        s as f32 / 4294967295.0
    };
    let mut bars = Vec::with_capacity(bar_count);
    for i in 0..bar_count {
        let cycle = i % 12;
        let base = match cycle {
            3 => 0.68 + next_rand() * 0.28,
            4 => 0.45 + next_rand() * 0.2,
            5 => 0.82 + next_rand() * 0.18,
            6 => 0.36 + next_rand() * 0.18,
            _ => 0.24 + next_rand() * 0.24,
        };
        bars.push(base.clamp(0.14, 1.0));
    }
    bars
}

pub fn ratio_from_click(position: Point<Pixels>, bounds: Bounds<Pixels>) -> f32 {
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return 0.0;
    }
    let dx = f32::from(position.x) - f32::from(bounds.left());
    (dx / width).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
pub fn waveform_slider(
    id: &'static str,
    ratio: f32,
    profile: Rc<Vec<f32>>,
    energy: f32,
    played_color: Hsla,
    head_color: Hsla,
    unplayed_color: Hsla,
    bounds_slot: Rc<Cell<Bounds<Pixels>>>,
    dragging_slot: Rc<Cell<bool>>,
    on_change: impl Fn(f32, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let clamped = ratio.clamp(0.0, 1.0);
    let energy = energy.clamp(0.0, 1.0);
    let slot_for_paint = Rc::clone(&bounds_slot);
    let slot_for_down = Rc::clone(&bounds_slot);
    let slot_for_move = bounds_slot;
    let drag_for_down = Rc::clone(&dragging_slot);
    let drag_for_move = Rc::clone(&dragging_slot);
    let drag_for_up = Rc::clone(&dragging_slot);
    let drag_for_up_out = dragging_slot;
    let on_change = Rc::new(on_change);
    let on_change_move = Rc::clone(&on_change);

    div()
        .id(id)
        .relative()
        .w_full()
        .h(px(24.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, window, cx| {
            drag_for_down.set(true);
            let bounds = slot_for_down.get();
            if f32::from(bounds.size.width) > 0.0 {
                let next = ratio_from_click(event.position, bounds);
                on_change(next, window, cx);
            }
        })
        .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
            if !drag_for_move.get() {
                return;
            }
            if event.pressed_button != Some(MouseButton::Left) {
                drag_for_move.set(false);
                return;
            }
            let bounds = slot_for_move.get();
            if f32::from(bounds.size.width) > 0.0 {
                let next = ratio_from_click(event.position, bounds);
                on_change_move(next, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_event: &MouseUpEvent, _window, _cx| {
            drag_for_up.set(false);
        })
        .on_mouse_up_out(MouseButton::Left, move |_event: &MouseUpEvent, _window, _cx| {
            drag_for_up_out.set(false);
        })
        .child(
            gpui::canvas(
                move |bounds, _window, _cx| {
                    slot_for_paint.set(bounds);
                },
                move |bounds, (), window, _cx| {
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    let n = profile.len();
                    if w <= 4.0 || h <= 4.0 || n == 0 {
                        return;
                    }
                    let ox = f32::from(bounds.origin.x);
                    let oy = f32::from(bounds.origin.y);
                    let step = w / n as f32;
                    let bar_w = (step * 0.56).clamp(2.0, 5.0);
                    let head_idx = ((clamped * n as f32).floor() as usize).min(n.saturating_sub(1));
                    let radius = (bar_w * 0.5).min(2.5);

                    for (i, &base_amp) in profile.iter().enumerate() {
                        let dist = i.abs_diff(head_idx);
                        let live_boost = if dist <= 3 {
                            energy * (1.0 - dist as f32 / 4.0) * 0.55
                        } else {
                            0.0
                        };
                        let amp = (base_amp + live_boost).clamp(0.14, 1.0);
                        let bar_h = (amp * (h - 4.0)).max(3.0);
                        let x = ox + i as f32 * step + (step - bar_w) * 0.5;
                        let y = oy + (h - bar_h) * 0.5;

                        let col = if clamped > 0.0 && i < head_idx {
                            Hsla {
                                a: 0.92,
                                ..played_color
                            }
                        } else if clamped > 0.0 && i == head_idx {
                            Hsla {
                                a: 1.0,
                                ..head_color
                            }
                        } else {
                            Hsla {
                                a: 0.48,
                                ..unplayed_color
                            }
                        };

                        window.paint_quad(quad(
                            Bounds::new(point(px(x), px(y)), size(px(bar_w), px(bar_h))),
                            Corners::all(px(radius)),
                            col,
                            Edges::default(),
                            Hsla::transparent_black(),
                            Default::default(),
                        ));
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}

pub fn horizontal_slider(
    id: &'static str,
    ratio: f32,
    track_bg: Hsla,
    fill_bg: Hsla,
    knob_bg: Hsla,
    bounds_slot: Rc<Cell<Bounds<Pixels>>>,
    dragging_slot: Rc<Cell<bool>>,
    on_change: impl Fn(f32, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let clamped = ratio.clamp(0.0, 1.0);
    let slot_for_paint = Rc::clone(&bounds_slot);
    let slot_for_down = Rc::clone(&bounds_slot);
    let slot_for_move = bounds_slot;
    let drag_for_down = Rc::clone(&dragging_slot);
    let drag_for_move = Rc::clone(&dragging_slot);
    let drag_for_up = Rc::clone(&dragging_slot);
    let drag_for_up_out = dragging_slot;
    let on_change = Rc::new(on_change);
    let on_change_move = Rc::clone(&on_change);

    div()
        .id(id)
        .relative()
        .w_full()
        .h(px(20.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, window, cx| {
            drag_for_down.set(true);
            let bounds = slot_for_down.get();
            if f32::from(bounds.size.width) > 0.0 {
                let next = ratio_from_click(event.position, bounds);
                on_change(next, window, cx);
            }
        })
        .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
            if !drag_for_move.get() {
                return;
            }
            if event.pressed_button != Some(MouseButton::Left) {
                drag_for_move.set(false);
                return;
            }
            let bounds = slot_for_move.get();
            if f32::from(bounds.size.width) > 0.0 {
                let next = ratio_from_click(event.position, bounds);
                on_change_move(next, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_event: &MouseUpEvent, _window, _cx| {
            drag_for_up.set(false);
        })
        .on_mouse_up_out(MouseButton::Left, move |_event: &MouseUpEvent, _window, _cx| {
            drag_for_up_out.set(false);
        })
        .child(
            gpui::canvas(
                move |bounds, _window, _cx| {
                    slot_for_paint.set(bounds);
                },
                move |_bounds, (), _window, _cx| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .w_full()
                .h(px(5.0))
                .rounded_full()
                .bg(track_bg)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(clamped))
                        .rounded_full()
                        .bg(fill_bg),
                ),
        )
        .child(
            div()
                .absolute()
                .left(relative(clamped))
                .ml(px(-5.0))
                .w(px(10.0))
                .h(px(10.0))
                .rounded_full()
                .bg(knob_bg),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn test_ratio_from_click_clamps_within_bounds() {
        let bounds = Bounds::new(point(px(100.0), px(10.0)), size(px(200.0), px(20.0)));
        assert_eq!(ratio_from_click(point(px(100.0), px(15.0)), bounds), 0.0);
        assert_eq!(ratio_from_click(point(px(200.0), px(15.0)), bounds), 0.5);
        assert_eq!(ratio_from_click(point(px(300.0), px(15.0)), bounds), 1.0);
        assert_eq!(ratio_from_click(point(px(50.0), px(15.0)), bounds), 0.0);
        assert_eq!(ratio_from_click(point(px(450.0), px(15.0)), bounds), 1.0);
    }

    #[test]
    fn test_ratio_from_click_zero_width_returns_zero() {
        let bounds = Bounds::new(point(px(10.0), px(10.0)), size(px(0.0), px(20.0)));
        assert_eq!(ratio_from_click(point(px(50.0), px(15.0)), bounds), 0.0);
    }

    #[test]
    fn test_generate_heartbeat_profile_is_deterministic_and_bounded() {
        let a = generate_heartbeat_profile("dz-12345", WAVEFORM_BAR_COUNT);
        let b = generate_heartbeat_profile("dz-12345", WAVEFORM_BAR_COUNT);
        let c = generate_heartbeat_profile("dz-99999", WAVEFORM_BAR_COUNT);
        assert_eq!(a.len(), WAVEFORM_BAR_COUNT);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.iter().all(|v| (0.14..=1.0).contains(v)));
        assert!(a[5] > 0.8);
        assert!(generate_heartbeat_profile("x", 0).is_empty());
    }
}
