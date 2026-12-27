use crate::canvas::Action;
use crate::editor::{kids, text, Editor};
use crate::interface::ChromePalette;
use eframe::egui::{self, pos2, vec2, Align2, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use serde_json::Value;

/// Both outlines follow attached children only, even when the canvas can also fold
/// detached topics. Keep the flags when folded children are absent from the layout.
#[derive(Clone, Copy)]
pub(crate) struct Branch {
    pub has_kids: bool,
    pub folded: bool,
}

impl Branch {
    pub fn read(node: &Value) -> (Self, &[Value]) {
        let attached = kids(node, "attached");
        (Self { has_kids: !attached.is_empty(), folded: node["branch"] == "folded" }, attached)
    }

    fn arrow(self) -> Option<&'static str> {
        self.has_kids.then_some(if self.folded { "▸" } else { "▾" })
    }
}

fn topic_title(title: &str) -> &str {
    if title.is_empty() { "未命名主题" } else { title }
}

fn title_action(response: &egui::Response, id: &str) -> Option<Action> {
    if !response.clicked() {
        return None;
    }
    let m = response.ctx.input(|i| i.modifiers);
    Some(if response.double_clicked() {
        Action::Edit(id.into())
    } else if m.shift {
        Action::RangeSelect(id.into())
    } else if m.command || m.ctrl {
        Action::ToggleSelect(id.into())
    } else {
        Action::Select(id.into())
    })
}

const ROW_HEIGHT: f32 = 24.;
const INSET: f32 = 5.;

pub(crate) fn floating_rect(area: Rect, navigator: Option<Rect>, rows: usize) -> Option<Rect> {
    let mut room = area.shrink(12.);
    if let Some(nav) = navigator {
        room.max.y = nav.top() - 12.;
    }
    let width = (area.width() * 0.4).clamp(112., 236.).min(room.width());
    let available = room.height().min(area.height() * 0.42) - 2. * INSET;
    let visible = (available / ROW_HEIGHT).floor().min(rows.min(13) as f32);
    (visible >= 1. && width >= 100.)
        .then(|| Rect::from_min_size(room.min, vec2(width, visible * ROW_HEIGHT + 2. * INSET)))
}

/// A borrowed view of a cached topic. Only the rows in the scroll viewport are requested.
pub(crate) struct FloatingRow<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub depth: usize,
    pub branch: Branch,
    pub selected: bool,
}

pub(crate) fn show_floating<'a>(
    ui: &mut Ui,
    id: egui::Id,
    rect: Rect,
    hovered: bool,
    rows: usize,
    row_at: impl Fn(usize) -> FloatingRow<'a>,
) -> Option<Action> {
    let colors = ChromePalette::of(ui);
    // Catch presses in the inset as well as the rows. The child never grows the canvas.
    ui.interact(rect, id, Sense::click_and_drag());
    let mut body = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect.shrink(INSET)));
    body.set_clip_rect(ui.clip_rect().intersect(rect));
    if !hovered {
        body.multiply_opacity(0.5);
    }
    body.painter().rect(
        rect, 8., colors.pill_bg, Stroke::new(1_f32, colors.pill_border), egui::StrokeKind::Inside,
    );
    body.set_clip_rect(body.clip_rect().intersect(rect.shrink(INSET)));
    body.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(&mut body, ROW_HEIGHT, rows, |ui, visible| {
            let mut action = None;
            for index in visible {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let row = row_at(index);
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let painter = ui.painter();
                if row.selected || response.hovered() {
                    painter.rect_filled(rect, 4., if row.selected { colors.tint } else { colors.hover_bg });
                }
                let color = if row.selected { colors.acc } else { colors.ink };
                let indent = (row.depth as f32 * 13.).min((rect.width() - 76.).max(0.));
                let marker = pos2(rect.left() + indent + 10., rect.center().y);
                if let Some(arrow) = row.branch.arrow() {
                    painter.text(marker, Align2::CENTER_CENTER, arrow, FontId::proportional(14.), colors.muted);
                } else if row.depth > 0 {
                    painter.circle_filled(marker, 2., colors.muted);
                }
                let x = marker.x + 10.;
                let font = FontId::proportional(if row.depth == 0 { 14. } else { 13. });
                let title = topic_title(row.title);
                // LayoutJob owns its string. Bound that copy even for pasted paragraphs.
                let preview = if title.len() > 1024 {
                    &title[..title.floor_char_boundary(1024)]
                } else {
                    title
                };
                let mut job = egui::text::LayoutJob::simple_singleline(preview.into(), font, color);
                job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - x - 10.).max(1.));
                let galley = painter.layout_job(job);
                let elided = galley.elided || preview.len() < title.len();
                painter.galley(pos2(x, marker.y - galley.size().y * 0.5), galley, color);

                if response.clicked() && row.branch.has_kids
                    && response.interact_pointer_pos().is_some_and(|p| (p.x - marker.x).abs() <= 10.)
                {
                    action = Some(Action::Toggle(row.id.into()));
                } else if let Some(clicked) = title_action(&response, row.id) {
                    action = Some(clicked);
                }
                if elided && response.hovered() {
                    response.on_hover_text(title);
                }
            }
            action
        })
        .inner
}

struct OutlineRow {
    depth: usize,
    id: String,
    title: String,
    branch: Branch,
    has_note: bool,
    has_link: bool,
    marker_count: usize,
    labels: String,
    index_in_parent: usize,
    sibling_count: usize,
}

fn collect(node: &Value, depth: usize, idx: usize, sibs: usize, out: &mut Vec<OutlineRow>) {
    let (branch, attached) = Branch::read(node);
    let labels = node["labels"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    out.push(OutlineRow {
        depth,
        id: text(node, "id").to_owned(),
        title: topic_title(text(node, "title")).to_owned(),
        branch,
        has_note: node.pointer("/notes/plain/content").and_then(Value::as_str).is_some_and(|s| !s.is_empty()),
        has_link: !text(node, "href").is_empty(),
        marker_count: node["markers"].as_array().map_or(0, Vec::len),
        labels,
        index_in_parent: idx,
        sibling_count: sibs,
    });
    if !branch.folded {
        for (i, c) in attached.iter().enumerate() {
            collect(c, depth + 1, i, attached.len(), out);
        }
    }
}

pub fn show(ed: &mut Editor, ui: &mut Ui) {
    let mut rows = Vec::new();
    collect(&ed.sheet()["rootTopic"], 0, 0, 1, &mut rows);

    ScrollArea::vertical().show(ui, |ui| {
        let width = ui.available_width();
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space((width * 0.08).min(90.0));
            ui.vertical(|ui| {
                for row in rows {
                    let is_selected = ed.selection.iter().any(|s| s == &row.id);
                    let is_editing = ed.edit.is_some() && ed.selected == row.id;
                    ui.horizontal(|ui| {
                        ui.add_space(row.depth.min(16) as f32 * 22.0);
                        if let Some(arrow) = row.branch.arrow() {
                            if ui.small_button(arrow).clicked() {
                                ed.apply(Action::Toggle(row.id.clone()));
                            }
                        } else if row.depth > 0 {
                            let (marker, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
                            ui.painter().circle_filled(marker.center(), 2.2, ui.visuals().weak_text_color());
                        } else {
                            ui.add_space(14.0);
                        }

                        if is_editing {
                            if let Some(buf) = ed.edit.as_mut() {
                                let te = ui.add(egui::TextEdit::singleline(buf).desired_width(280.0));
                                if te.lost_focus() {
                                    let val = buf.clone();
                                    ed.apply(Action::Commit(row.id.clone(), val));
                                }
                            }
                        } else {
                            let size = match row.depth { 0 => 22.0, 1 => 16.5, _ => 14.0 };
                            let r = ui.selectable_label(is_selected, RichText::new(&row.title).size(size));
                            if let Some(action) = title_action(&r, &row.id) {
                                ed.apply(action);
                            }
                            if row.marker_count > 0 {
                                ui.label(RichText::new(format!("⚑{}", row.marker_count)).size(11.0).weak());
                            }
                            if row.has_note {
                                ui.label(RichText::new("📝").size(11.0));
                            }
                            if row.has_link {
                                ui.label(RichText::new("🔗").size(11.0));
                            }
                            if !row.labels.is_empty() {
                                ui.label(RichText::new(format!("[{}]", row.labels)).size(11.0).weak());
                            }
                            if is_selected && row.depth > 0 {
                                if row.index_in_parent > 0 && ui.small_button("↑").on_hover_text("上移").clicked() {
                                    ed.move_sibling_step(&row.id, -1);
                                }
                                if row.index_in_parent + 1 < row.sibling_count && ui.small_button("↓").on_hover_text("下移").clicked() {
                                    ed.move_sibling_step(&row.id, 1);
                                }
                                if row.depth > 1 && ui.small_button("←").on_hover_text("升级").clicked() {
                                    ed.outdent_topic(&row.id);
                                }
                                if row.index_in_parent > 0 && ui.small_button("→").on_hover_text("降级").clicked() {
                                    ed.indent_topic(&row.id);
                                }
                                if ui.small_button("+").on_hover_text("添加子主题").clicked() {
                                    ed.apply(Action::Child(row.id.clone()));
                                }
                                if ui.small_button("×").on_hover_text("删除").clicked() {
                                    ed.apply(Action::Delete(row.id.clone()));
                                }
                            } else if is_selected && row.depth == 0 {
                                if ui.small_button("+").on_hover_text("添加子主题").clicked() {
                                    ed.apply(Action::Child(row.id.clone()));
                                }
                            }
                        }
                    });
                }
            });
        });
        ui.add_space(24.0);
    });
}
