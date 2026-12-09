use gpui::{
    div, prelude::*, px, relative, Bounds, Hsla, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
};
use std::cell::Cell;
use std::rc::Rc;

pub fn ratio_from_click(position: Point<Pixels>, bounds: Bounds<Pixels>) -> f32 {
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return 0.0;
    }
    let dx = f32::from(position.x) - f32::from(bounds.left());
    (dx / width).clamp(0.0, 1.0)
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
}
