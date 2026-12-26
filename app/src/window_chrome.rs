//! Window controls share the existing Home and editor toolbars on Windows.
use eframe::egui::{
    pos2, vec2, Color32, Context, CursorIcon, PointerButton, Rect, ResizeDirection, Sense,
    Stroke, StrokeKind, Ui, ViewportCommand,
};

const BUTTON_WIDTH: f32 = 30.;
pub(crate) const BUTTONS_WIDTH: f32 = 3. * BUTTON_WIDTH;

fn maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// Register the drag surface before the toolbar widgets so buttons win hit tests.
/// Return the right edge still available for application controls.
pub(crate) fn title_bar(ui: &mut Ui, bar: Rect, ink: Color32, hover: Color32) -> f32 {
    let left = bar.right() - BUTTONS_WIDTH;
    let drag = Rect::from_min_max(bar.min, pos2(left, bar.bottom())).shrink2(vec2(0., 4.));
    let response = ui.interact(drag, ui.id().with("window-drag"), Sense::click_and_drag());
    let restore = maximized(ui.ctx());
    if response.double_clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!restore));
    } else if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let labels = ["最小化", if restore { "还原" } else { "最大化" }, "关闭窗口"];
    for (i, label) in labels.into_iter().enumerate() {
        let c = pos2(left + (i as f32 + 0.5) * BUTTON_WIDTH, bar.center().y);
        let rect = Rect::from_center_size(c, vec2(BUTTON_WIDTH, 30.));
        let button = ui.interact(rect, ui.id().with(("window-button", i)), Sense::click())
            .on_hover_text(label);
        if button.clicked() {
            ui.ctx().send_viewport_cmd(match i {
                0 => ViewportCommand::Minimized(true),
                1 => ViewportCommand::Maximized(!restore),
                _ => ViewportCommand::Close,
            });
        }
        let close_hover = i == 2 && button.hovered();
        let stroke = Stroke::new(1.2, if close_hover { Color32::WHITE } else { ink });
        let p = ui.painter();
        if button.hovered() {
            p.rect_filled(rect, 5., if close_hover { Color32::from_rgb(217, 70, 78) } else { hover });
        }
        let icon = Rect::from_center_size(c, vec2(10., 10.));
        match i {
            0 => { p.hline(icon.x_range(), c.y, stroke); }
            1 if restore => {
                let back = icon.shrink(1.).translate(vec2(1., -1.));
                let front = icon.shrink(1.).translate(vec2(-1., 1.));
                p.line_segment([pos2(back.left(), front.top()), back.left_top()], stroke);
                p.line_segment([back.left_top(), back.right_top()], stroke);
                p.line_segment([back.right_top(), back.right_bottom()], stroke);
                p.line_segment([back.right_bottom(), pos2(front.right(), back.bottom())], stroke);
                p.rect_stroke(front, 0., stroke, StrokeKind::Inside);
            }
            1 => { p.rect_stroke(icon, 0., stroke, StrokeKind::Inside); }
            _ => {
                p.line_segment([icon.left_top(), icon.right_bottom()], stroke);
                p.line_segment([icon.right_top(), icon.left_bottom()], stroke);
            }
        }
    }
    left
}

pub(crate) fn resize_edges(ctx: &Context) {
    use ResizeDirection::*;
    if maximized(ctx) || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let Some(pt) = ctx.pointer_hover_pos() else { return };
    let rect = ctx.screen_rect();
    if !rect.contains(pt) {
        return;
    }
    let inner = rect.shrink(4.);
    let x = (pt.x > inner.right()) as i8 - (pt.x < inner.left()) as i8;
    let y = (pt.y > inner.bottom()) as i8 - (pt.y < inner.top()) as i8;
    let (direction, cursor) = match (x, y) {
        (-1, -1) => (NorthWest, CursorIcon::ResizeNwSe),
        (1, 1) => (SouthEast, CursorIcon::ResizeNwSe),
        (1, -1) => (NorthEast, CursorIcon::ResizeNeSw),
        (-1, 1) => (SouthWest, CursorIcon::ResizeNeSw),
        (-1, 0) => (West, CursorIcon::ResizeHorizontal),
        (1, 0) => (East, CursorIcon::ResizeHorizontal),
        (0, -1) => (North, CursorIcon::ResizeVertical),
        (0, 1) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
    if !ctx.input(|i| i.pointer.any_down()) {
        ctx.set_cursor_icon(cursor);
    }
}
