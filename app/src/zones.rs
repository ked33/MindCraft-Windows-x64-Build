//! Sheet-level zones: drawing, floating-branch wrapping, layout bounds, and workbook serialization.
use super::{document, text, Editor};
use eframe::egui::{self, pos2, vec2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, Ui};
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Default)]
pub(super) enum Tool {
    #[default]
    Idle,
    Requested,
    Draw(Option<Pos2>),
    Resize {
        id: String,
        origin: Pos2,
        size: egui::Vec2,
    },
    Edit {
        id: String,
        title: String,
    },
}

struct Floating {
    id: String,
    body: Rect,
    branch: Rect,
}
#[derive(Default)]
struct FrameData {
    floats: Vec<Floating>,
    links: Vec<(String, String, Rect)>, // floating branch owners and visible relationship bounds
    titles: Vec<(String, Rect)>,
    handles: Vec<(String, Pos2, egui::Vec2, Rect)>,
    origin: Pos2,
    zoom: f32,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

fn zone_rect(v: &Value) -> Option<Rect> {
    fn number(v: &Value, default: f32) -> Option<f32> {
        if v.is_null() {
            return Some(default);
        }
        let n = v.as_f64()? as f32;
        n.is_finite().then_some(n)
    }
    let r = rect(
        number(&v["position"]["x"], 0.)?,
        number(&v["position"]["y"], 0.)?,
        number(&v["size"]["width"], DISPLAY_MIN)?.max(DISPLAY_MIN),
        number(&v["size"]["height"], DISPLAY_MIN)?.max(DISPLAY_MIN),
    );
    r.is_finite().then_some(r)
}

fn zones(sheet: &Value) -> &[Value] {
    sheet["zones"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}
pub(super) fn forget_member(sheet: &mut Value, id: &str) {
    for zone in sheet
        .get_mut("zones")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(items) = zone.get_mut("items").and_then(Value::as_array_mut) {
            items.retain(|v| v.as_str() != Some(id));
        }
    }
}
fn frame_id(sheet: &Value) -> Id {
    Id::new((
        "zone-frame",
        text(sheet, "id"),
        text(&sheet["rootTopic"], "id"),
    ))
}

const WRAP_MARGIN: f32 = 20.;
const DISPLAY_MIN: f32 = 20.;
const TAP_SIZE: f32 = 100.;

fn wrap_rect(frame: &FrameData, ids: &[&str]) -> Option<Rect> {
    frame.floats.iter().filter(|f| ids.contains(&f.id.as_str())).map(|f| f.branch)
        .chain(frame.links.iter().filter(|(a,b,_)| ids.contains(&a.as_str()) && ids.contains(&b.as_str())).map(|(_,_,r)| *r))
        .reduce(Rect::union).map(|r| r.expand(WRAP_MARGIN))
}

fn visible_rect(zone: &Value, frame: &FrameData) -> Option<Rect> {
    if zone["autoFitContent"] == true {
        let ids: Vec<_> = zone["items"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if let Some(r) = wrap_rect(frame, &ids) {
            return Some(r);
        }
    }
    zone_rect(zone)
}

/// Paint under connectors/topics and publish this frame's measured title hit boxes for the editor.
pub(crate) fn paint<'a>(
    p: &Painter,
    sheet: &Value,
    origin: Pos2,
    zoom: f32,
    floats: impl Iterator<Item = (&'a str, Rect, Rect)>,
    links: Vec<(String, String, Rect)>,
) {
    let mut frame = FrameData {
        origin,
        zoom,
        links,
        floats: floats
            .map(|(id, body, branch)| Floating {
                id: id.into(),
                body,
                branch,
            })
            .collect(),
        ..Default::default()
    };
    for zone in zones(sheet) {
        let Some(id) = zone["id"].as_str() else {
            continue;
        };
        let Some(world) = visible_rect(zone, &frame) else {
            continue;
        };
        let r = Rect::from_min_size(origin + world.min.to_vec2() * zoom, world.size() * zoom);
        let style = &zone["style"]["properties"];
        let theme = &sheet["theme"]["zone"]["properties"];
        let color = |key: &str, default| {
            [style, theme]
                .into_iter()
                .filter_map(|s| s[key].as_str())
                .find_map(|s| match s {
                    "none" | "transparent" => Some(Color32::TRANSPARENT),
                    _ => Color32::from_hex(s).ok(),
                })
                .unwrap_or(default)
        };
        let dark = p.ctx().style().visuals.dark_mode;
        let border = color("border-line-color", if dark { Color32::from_gray(136) } else { Color32::from_gray(90) });
        if zone["folded"] != true {
            p.rect_filled(
                r,
                4. * zoom,
                color("svg:fill", if dark { Color32::from_white_alpha(26) } else { Color32::from_white_alpha(51) }),
            );
            if style["border-line-pattern"] != "none" {
                p.rect_stroke(
                    r,
                    4. * zoom,
                    Stroke::new(zoom, border),
                    egui::StrokeKind::Middle,
                );
            }
        }
        let label = zone["title"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or("专区");
        let text_col = color("fo:color", if dark { Color32::from_rgb(236, 239, 244) } else { Color32::from_gray(38) });
        let galley = p.layout_no_wrap(
            label.into(),
            FontId::proportional(12. * zoom),
            text_col,
        );
        let size = galley.size() + vec2(10., 4.) * zoom;
        let tab = Rect::from_min_size(r.left_top() + vec2(4. * zoom, -size.y), size);
        p.rect_filled(tab, 2. * zoom, color("svg:fill", if dark { Color32::from_rgb(46, 50, 60) } else { Color32::from_gray(243) }));
        p.galley(
            tab.min + vec2(5., 2.) * zoom,
            galley,
            text_col,
        );
        frame.titles.push((id.to_owned(), tab));
        if zone["folded"] != true {
            let grip = Rect::from_min_size(r.right_bottom() - vec2(12., 12.) * zoom, vec2(12., 12.) * zoom);
            p.add(egui::Shape::convex_polygon(
                vec![r.right_bottom(), r.right_bottom() - vec2(10. * zoom, 0.), r.right_bottom() - vec2(0., 10. * zoom)],
                border.gamma_multiply(0.55),
                Stroke::NONE,
            ));
            frame.handles.push((id.to_owned(), world.min, world.size(), grip));
        }
    }
    p.ctx()
        .data_mut(|d| d.insert_temp(frame_id(sheet), Arc::new(frame)));
}

impl Editor {
    pub(crate) fn can_begin_zone(&self) -> bool {
        self.scope.is_none() && !self.outline
    }
    pub(crate) fn zone_active(&self) -> bool {
        matches!(self.zone_tool, Tool::Requested | Tool::Draw(_))
    }
    pub(crate) fn begin_zone(&mut self) {
        if !self.can_begin_zone() {
            return;
        }
        if let Some(title) = self.edit.take() {
            self.apply(crate::canvas::Action::Commit(self.selected.clone(), title));
        }
        self.zone_tool = if self.zone_active() {
            Tool::Idle
        } else {
            Tool::Requested
        };
        self.rel = None;
    }
    fn resolve_zone_command(&mut self, frame: &FrameData) {
        if !matches!(self.zone_tool, Tool::Requested) {
            return;
        }
        let selected: Vec<_> = self.selection.iter().map(String::as_str)
            .filter(|id| frame.floats.iter().any(|f| f.id == *id)).collect();
        if let Some(bounds) = wrap_rect(frame, &selected) {
            self.create_zone(bounds, selected.into_iter().map(str::to_owned).collect());
        } else {
            self.zone_tool = Tool::Draw(None);
        }
    }
    fn create_zone(&mut self, r: Rect, ids: Vec<String>) {
        self.zone_tool = Tool::Idle;
        if !r.is_finite() || r.width() < 0. || r.height() < 0. {
            return;
        }
        if self.sheet().get("zones").is_some_and(|v| !v.is_array()) {
            self.message = "专区数据无法编辑".into();
            return;
        }
        self.mark();
        let entries = super::list(&mut self.doc.sheets[self.index], "zones");
        let mut zone = json!({"id":document::topic("")["id"],"title":"专区",
            "position":{"x":r.min.x,"y":r.min.y},"size":{"width":r.width(),"height":r.height()}});
        if !ids.is_empty() {
            for old in entries.iter_mut() {
                if let Some(items) = old.get_mut("items").and_then(Value::as_array_mut) {
                    items.retain(|v| !ids.iter().any(|id| v.as_str() == Some(id)));
                }
            }
            zone["items"] = json!(ids);
        }
        entries.push(zone);
    }
    fn finish_zone_drag(&mut self, frame: &FrameData, from: Pos2, to: Pos2, tap: bool) {
        let r = if tap {
            Rect::from_center_size(to, egui::Vec2::splat(TAP_SIZE))
        } else {
            Rect::from_two_pos(from, to)
        };
        let ids = frame
            .floats
            .iter()
            .filter(|f| {
                !tap && r.intersect(f.body).is_positive()
                    && !zones(self.sheet()).iter().any(|v| {
                        v["items"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(&f.id)))
                    })
            })
            .map(|f| f.id.clone())
            .collect();
        self.create_zone(r, ids);
    }
    fn rename_zone(&mut self, id: &str, title: &str) {
        let Some(i) = zones(self.sheet()).iter().position(|v| v["id"] == id) else {
            return;
        };
        if text(&zones(self.sheet())[i], "title") == title {
            return;
        }
        self.mark();
        let zone = &mut self.doc.sheets[self.index]["zones"][i];
        zone["title"] = json!(title);
        if let Some(obj) = zone.as_object_mut() {
            obj.remove("attributedTitle");
        }
    }
    fn resize_zone(&mut self, id: &str, width: f32, height: f32) {
        let Some(i) = zones(self.sheet()).iter().position(|v| v["id"] == id) else {
            return;
        };
        let (w, h) = (width.max(40.), height.max(30.));
        self.mark();
        let zone = &mut self.doc.sheets[self.index]["zones"][i];
        zone["size"] = json!({"width": w, "height": h});
    }
    fn toggle_zone_fold(&mut self, id: &str) {
        let Some(i) = zones(self.sheet()).iter().position(|v| v["id"] == id) else {
            return;
        };
        self.mark();
        let zone = &mut self.doc.sheets[self.index]["zones"][i];
        let folded = zone["folded"] == true;
        zone["folded"] = json!(!folded);
    }
    fn style_zone(&mut self, id: &str, fill: &str, border: &str) {
        let Some(i) = zones(self.sheet()).iter().position(|v| v["id"] == id) else {
            return;
        };
        self.mark();
        let zone = &mut self.doc.sheets[self.index]["zones"][i];
        zone["style"]["properties"]["svg:fill"] = json!(fill);
        zone["style"]["properties"]["border-line-color"] = json!(border);
    }
    fn remove_zone(&mut self, id: &str) {
        let Some(i) = zones(self.sheet()).iter().position(|v| v["id"] == id) else {
            return;
        };
        self.mark();
        let sheet = &mut self.doc.sheets[self.index];
        sheet["zones"].as_array_mut().unwrap().remove(i);
        if let Some(edges) = sheet.get_mut("relationships").and_then(Value::as_array_mut) {
            edges.retain(|r| r["end1Id"] != id && r["end2Id"] != id);
        }
    }

    /// Replaces the normal map renderer call; the canvas still owns all topic interaction.
    pub(crate) fn show_zone_map(&mut self, ui: &mut Ui) {
        // Toolbar and shortcut toggles can also close the inspector before layout.
        if self.panel == super::Panel::None {
            self.canvas.restore_inspector_pan();
        }
        let area = ui.available_rect_before_wrap();
        let scoped = self.scoped_sheet();
        let sheet = scoped.as_ref().unwrap_or(&self.doc.sheets[self.index]);
        let key = frame_id(sheet);
        let actions = self.canvas.show_with_selection(
            ui,
            sheet,
            &self.selected,
            &self.selection,
            &mut self.edit,
            &self.doc,
        );
        let frame = ui.ctx().data(|d| d.get_temp::<Arc<FrameData>>(key));
        let blocked = if let Some(frame) = frame.filter(|_| scoped.is_none()) {
            self.zone_controls(ui, area, &frame)
        } else {
            false
        };
        if !blocked {
            if !self.focus && self.panel == super::Panel::None
                && actions.contains(&crate::canvas::Action::ShowTopicFormat)
            {
                // Opening the inspector moves the canvas center. Keep the topic
                // under the pointer for double-click editing where space allows.
                let width = crate::interface::INSPECTOR_WIDTH;
                if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                    let shift = (area.right() - width - 32. - pt.x).min(0.);
                    self.canvas.offset_for_inspector(width * 0.5 + shift);
                }
            }
            for a in actions {
                self.apply(a);
            }
        }
        if scoped.is_none() && self.scope.is_none() && self.shot.is_none() {
            let tab = (self.panel == super::Panel::Format).then_some(self.inspector_tab);
            self.canvas.remember_view(tab);
        }
    }
    fn zone_controls(&mut self, ui: &mut Ui, area: Rect, frame: &FrameData) -> bool {
        let requested = self.zone_active();
        self.resolve_zone_command(frame);
        let over_outline = self.canvas.floating_outline_rect(area).is_some_and(|r| ui.rect_contains_pointer(r));
        if let Tool::Draw(start) = &mut self.zone_tool {
            let hit = ui
                .interact(area, ui.id().with("zone-draw"), Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::Crosshair);
            let world = |pt: Pos2| ((pt - frame.origin) / frame.zoom).to_pos2();
            let pointer = ui.input(|i| i.pointer.interact_pos());
            if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape)) {
                self.zone_tool = Tool::Idle;
                return true;
            }
            if let Some(pt) = pointer {
                if !over_outline && hit.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) {
                    *start = Some(world(pt));
                }
                if let Some(from) = *start {
                    let a = frame.origin + from.to_vec2() * frame.zoom;
                    let r = Rect::from_two_pos(a, pt);
                    ui.painter_at(area).rect(
                        r,
                        3.,
                        Color32::from_rgba_unmultiplied(40, 145, 235, 20),
                        Stroke::new(1_f32, Color32::from_rgb(50, 148, 227)),
                        egui::StrokeKind::Middle,
                    );
                    if ui.input(|i| i.pointer.primary_released()) {
                        if area.contains(pt) {
                            self.finish_zone_drag(frame, from, world(pt), a.distance(pt) < 3.);
                        } else {
                            self.zone_tool = Tool::Idle;
                        }
                    }
                }
            }
            return true;
        }
        if let Tool::Resize { id, origin, size } = &mut self.zone_tool {
            let world = |pt: Pos2| ((pt - frame.origin) / frame.zoom).to_pos2();
            if let Some(pt) = ui.input(|i| i.pointer.interact_pos()) {
                let w = world(pt);
                *size = egui::vec2((w.x - origin.x).max(40.), (w.y - origin.y).max(30.));
                let r = Rect::from_min_size(frame.origin + origin.to_vec2() * frame.zoom, *size * frame.zoom);
                ui.painter_at(area).rect_stroke(r, 4. * frame.zoom, Stroke::new(1.5_f32, Color32::from_rgb(217, 70, 78)), egui::StrokeKind::Middle);
            }
            if ui.input(|i| i.pointer.primary_released() || !i.pointer.any_down()) {
                let (id, s) = (id.clone(), *size);
                self.zone_tool = Tool::Idle;
                self.resize_zone(&id, s.x, s.y);
            }
            return true;
        }
        let mut blocked = requested;
        if !over_outline && matches!(self.zone_tool, Tool::Idle) {
            for (id, origin, size, grip) in &frame.handles {
                let grip = grip.intersect(area);
                if !grip.is_positive() {
                    continue;
                }
                let hit = ui
                    .interact(grip, ui.id().with(("zone-resize", id)), Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
                if hit.drag_started() {
                    self.zone_tool = Tool::Resize { id: id.clone(), origin: *origin, size: *size };
                    return true;
                }
            }
            for (id, r) in &frame.titles {
                let r = r.intersect(area);
                if !r.is_positive() {
                    continue;
                }
                let hit = ui
                    .interact(r, ui.id().with(("zone-title", id)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("编辑专区");
                if hit.clicked() {
                    if let Some(zone) = zones(self.sheet())
                        .iter()
                        .find(|v| v["id"].as_str() == Some(id))
                    {
                        self.zone_tool = Tool::Edit {
                            id: id.clone(),
                            title: text(zone, "title").into(),
                        };
                    }
                    blocked = true;
                    break;
                }
            }
        }
        let folded = if let Tool::Edit { id, .. } = &self.zone_tool {
            zones(self.sheet()).iter().find(|v| v["id"] == *id).is_some_and(|v| v["folded"] == true)
        } else {
            false
        };
        if let Tool::Edit { id, title } = &mut self.zone_tool {
            let mut save = false;
            let mut delete = false;
            let mut cancel = false;
            let mut toggle_fold = false;
            let mut pick_style: Option<(&str, &str)> = None;
            let modal = egui::Modal::new(Id::new("zone-editor")).show(ui.ctx(), |ui| {
                ui.heading("编辑专区");
                ui.add_space(6.);
                let input = ui.text_edit_singleline(title);
                save = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    ui.label("配色");
                    for (label, fill, border) in [
                        ("淡蓝", "#e8f1fb", "#5b9bd5"),
                        ("淡绿", "#e8f5ee", "#52a87b"),
                        ("淡黄", "#fdf6e3", "#d4a644"),
                        ("淡灰", "#f2f3f5", "#8c939d"),
                    ] {
                        if ui.button(label).clicked() {
                            pick_style = Some((fill, border));
                        }
                    }
                });
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    toggle_fold = ui.button(if folded { "展开专区" } else { "折叠专区" }).clicked();
                    delete = ui.button("移除专区").clicked();
                    cancel = ui.button("取消").clicked();
                    save |= ui.button("确定").clicked();
                });
            });
            if save || delete || cancel || toggle_fold || pick_style.is_some() || modal.should_close() {
                let (id, title) = (id.clone(), title.clone());
                self.zone_tool = Tool::Idle;
                if let Some((fill, border)) = pick_style {
                    self.style_zone(&id, fill, border);
                } else if toggle_fold {
                    self.toggle_zone_fold(&id);
                } else if save {
                    self.rename_zone(&id, &title);
                } else if delete {
                    self.remove_zone(&id);
                }
            }
            return true;
        }
        blocked
    }
}

#[cfg(test)]
mod tests {
    use super::super::Document;
    use super::*;

    fn map_frame(ctx: &egui::Context, editor: &mut Editor, events: Vec<egui::Event>) -> Rect {
        map_output(ctx, editor, events).0
    }

    fn map_output(ctx: &egui::Context, editor: &mut Editor, events: Vec<egui::Event>) -> (Rect, egui::FullOutput) {
        let mut area = Rect::NOTHING;
        let output = ctx.run(egui::RawInput {
            screen_rect: Some(rect(0., 0., 1000., 700.)),
            // Two releases are 600 ms apart so the second is a separate click.
            time: Some(ctx.input(|i| i.time) + 0.3),
            events,
            ..Default::default()
        }, |ctx| {
            editor.keys(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                area = ui.available_rect_before_wrap();
                editor.show_zone_map(ui);
            });
        });
        (area, output)
    }

    #[test]
    fn topic_click_opens_format_and_background_or_escape_clears_it_without_drift() {
        use super::super::Panel;
        let ctx = egui::Context::default();
        let mut editor = Editor::new(None, None);
        editor.reset(Document::blank(), None);
        let area = map_frame(&ctx, &mut editor, vec![]);
        let centers = editor.canvas.topic_centers(&ctx, editor.sheet());
        let (x, y) = centers[&editor.selected];
        let pt = area.center() + editor.canvas.pan + vec2(x, y) * editor.canvas.zoom;
        let click = |editor: &mut Editor, pos| {
            for pressed in [true, false] {
                map_frame(&ctx, editor, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                }]);
            }
        };
        editor.pick(editor.selected.clone());
        assert!(editor.panel == Panel::None);
        let id = editor.selected.clone();
        let pan = editor.canvas.pan;
        let background = area.right_top() + vec2(-25., 25.);
        for escape in [false, true, false] {
            click(&mut editor, pt);
            assert_eq!(editor.selected, id);
            assert_eq!(editor.selection, [id.clone()]);
            assert!(editor.panel == Panel::Format);
            assert_eq!(editor.inspector_tab, 1);
            assert_eq!(editor.canvas.views.format_tab(), Some(1));
            assert_ne!(editor.canvas.pan, pan);
            if escape {
                map_frame(&ctx, &mut editor, vec![egui::Event::Key {
                    key: egui::Key::Escape, physical_key: None, pressed: true,
                    repeat: false, modifiers: egui::Modifiers::NONE,
                }]);
            } else {
                click(&mut editor, background);
            }
            assert!(editor.selected.is_empty() && editor.selection.is_empty());
            assert!(editor.panel == Panel::None);
            assert_eq!(editor.inspector_tab, 0);
            assert_eq!(editor.canvas.views.format_tab(), None);
            assert!((editor.canvas.pan - pan).length() < 0.01);
        }
        click(&mut editor, pt);
        let delta = vec2(11., -17.);
        editor.canvas.pan += delta;
        click(&mut editor, background);
        assert!((editor.canvas.pan - pan - delta).length() < 0.01);
        assert!(!editor.dirty && !editor.history_available(true));
    }

    #[test]
    fn floating_outline_centers_topics_and_shares_fold_and_undo() {
        use super::super::Panel;
        let ctx = egui::Context::default();
        let mut editor = Editor::new(None, None);
        let mut doc = Document::blank();
        doc.sheets[0]["rootTopic"] = json!({"id":"r","title":"Root","children":{"attached":[
            {"id":"a","title":"Alpha","children":{"attached":[{"id":"b","title":"Bravo"}]}}
        ]}});
        editor.reset(doc, None);
        let area = map_frame(&ctx, &mut editor, vec![]);
        let bars = editor.canvas.floating_outline_rect(area).unwrap();
        map_frame(&ctx, &mut editor, vec![egui::Event::PointerMoved(bars.center())]);
        map_frame(&ctx, &mut editor, vec![]);
        let outline = editor.canvas.floating_outline_rect(area).unwrap();
        assert!(outline.width() > bars.width());
        let list = crate::outliner::list_rect(outline);
        let click = |editor: &mut Editor, pos| {
            for pressed in [true, false] {
                map_frame(&ctx, editor, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: egui::Modifiers::NONE,
                }]);
            }
        };
        editor.canvas.pan = vec2(1600., -850.);
        click(&mut editor, list.left_top() + vec2(63., 36.));
        assert_eq!(editor.selection, ["a"]);
        assert!(editor.panel == Panel::None && !editor.dirty);
        map_frame(&ctx, &mut editor, vec![]);
        let (x, y) = editor.canvas.topic_centers(&ctx, editor.sheet())["a"];
        assert!((editor.canvas.pan + vec2(x, y) * editor.canvas.zoom).length() < 0.01);

        click(&mut editor, list.left_top() + vec2(23., 36.));
        assert_eq!(editor.node()["branch"], "folded");
        map_frame(&ctx, &mut editor, vec![]);
        assert!(editor.canvas.floating_outline_rect(area).unwrap().height() < outline.height());
        editor.history(true);
        map_frame(&ctx, &mut editor, vec![]);
        assert_eq!(editor.canvas.floating_outline_rect(area), Some(outline));
        assert_ne!(editor.node()["branch"], "folded");
    }

    #[test]
    fn floating_outline_follows_canvas_clicks_and_respects_manual_scrolling() {
        use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, Shape};
        let ctx = egui::Context::default();
        let mut editor = Editor::new(None, None);
        let mut doc = Document::blank();
        let children: Vec<_> = (0..100).map(|i| {
            json!({"id":format!("n{i}"), "title":format!("Item {i}")})
        }).collect();
        doc.sheets[0]["rootTopic"] = json!({"id":"r","title":"Root","children":{"attached":children}});
        editor.reset(doc, None);
        let area = map_frame(&ctx, &mut editor, vec![]);
        let centers = editor.canvas.topic_centers(&ctx, editor.sheet());
        let click = |e: &mut Editor, pos| {
            for pressed in [true, false] {
                map_frame(&ctx, e, vec![Event::PointerMoved(pos), Event::PointerButton {
                    pos, pressed, button: PointerButton::Primary, modifiers: Modifiers::NONE,
                }]);
            }
        };
        let click_topic = |e: &mut Editor, id: &str, pos: Pos2| {
            let (x, y) = centers[id];
            e.canvas.zoom = 1.;
            e.canvas.pan = pos - area.center() - vec2(x, y);
            map_frame(&ctx, e, vec![Event::PointerMoved(pos)]);
            click(e, pos);
            assert_eq!(e.selected, id);
        };

        // A topic in the former card area is clickable while only dashes are visible.
        click_topic(&mut editor, "n99", area.min + vec2(145., 105.));
        let (_, output) = map_output(&ctx, &mut editor, vec![]);
        let bars = editor.canvas.floating_outline_rect(area).unwrap();
        let dashes: Vec<_> = output.shapes.iter().filter_map(|s| match &s.shape {
            Shape::Rect(r) if s.clip_rect == bars => Some(r),
            _ => None,
        }).collect();
        assert!(dashes.len() > 2 && dashes.len() < 101);
        assert!(dashes.windows(2).all(|w| w[0].rect.bottom() < w[1].rect.top()));
        let active = dashes.last().unwrap();
        assert!(active.rect.width() > dashes[0].rect.width());
        assert!(active.rect.height() > dashes[0].rect.height());
        assert_eq!(active.fill, crate::interface::ChromePalette::new(ctx.style().visuals.dark_mode).acc);

        map_frame(&ctx, &mut editor, vec![Event::PointerMoved(bars.center())]);
        let (_, opened) = map_output(&ctx, &mut editor, vec![]);
        let card = editor.canvas.floating_outline_rect(area).unwrap();
        let list = crate::outliner::list_rect(card);
        let shows = |output: &egui::FullOutput, title: &str| output.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Text(t) if t.galley.text() == title
                && list.contains_rect(s.clip_rect) && list.contains(t.pos + t.galley.size() * 0.5))
        });
        assert!(shows(&opened, "Item 99"));
        let pin = card.right_top() + vec2(-17., 17.);
        click(&mut editor, pin);
        click_topic(&mut editor, "n34", area.center());
        assert_eq!(editor.canvas.floating_outline_rect(area), Some(card));
        let (_, followed) = map_output(&ctx, &mut editor, vec![]);
        assert!(shows(&followed, "Item 34") && !shows(&followed, "Item 99"));

        let camera = (editor.canvas.pan, editor.canvas.zoom);
        map_frame(&ctx, &mut editor, vec![Event::PointerMoved(list.center()), Event::MouseWheel {
            unit: MouseWheelUnit::Point, delta: vec2(0., -480.), modifiers: Modifiers::NONE,
        }]);
        // Let egui finish applying its smoothed wheel delta before leaving the list.
        for _ in 0..20 { map_frame(&ctx, &mut editor, vec![]); }
        let (_, scrolled) = map_output(&ctx, &mut editor, vec![Event::PointerMoved(area.center())]);
        assert!(!shows(&scrolled, "Item 34"));
        assert_eq!((editor.canvas.pan, editor.canvas.zoom), camera);
        click(&mut editor, area.center());
        let (_, again) = map_output(&ctx, &mut editor, vec![]);
        assert!(shows(&again, "Item 34"));

        click(&mut editor, pin);
        map_frame(&ctx, &mut editor, vec![Event::PointerMoved(area.center())]);
        assert_eq!(editor.canvas.floating_outline_rect(area), Some(bars));
        assert!(!editor.dirty && !editor.history_available(true));
    }

    #[test]
    fn sheet_view_restores_before_opening_fit_and_allows_explicit_fit() {
        let ctx = egui::Context::default();
        let mut editor = Editor::new(None, None);
        editor.doc.sheets.push(crate::document::sheet("二"));
        map_frame(&ctx, &mut editor, vec![]);
        editor.canvas.pan = vec2(71., -23.);
        editor.canvas.zoom = 1.75;
        map_frame(&ctx, &mut editor, vec![]);
        editor.activate_sheet(1);
        map_frame(&ctx, &mut editor, vec![]);
        assert!(editor.canvas.zoom <= 1.);
        editor.activate_sheet(0);
        map_frame(&ctx, &mut editor, vec![]);
        assert_eq!((editor.canvas.pan, editor.canvas.zoom), (vec2(71., -23.), 1.75));
        editor.canvas.fit();
        map_frame(&ctx, &mut editor, vec![]);
        assert_ne!(editor.canvas.pan, vec2(71., -23.));
        assert!(!editor.dirty);
    }

    #[test]
    fn wrapping_preserves_pick_order_and_only_includes_internal_links() {
        let mut e = Editor::new(None, None);
        let body = rect(10., 30., 80., 20.);
        let frame = FrameData {
            floats: ["a", "b"].map(|id| Floating {id: id.into(), body, branch: body}).into(),
            links: vec![("a".into(), "b".into(), rect(10., -50., 80., 80.)),
                ("a".into(), "c".into(), rect(10., -100., 80., 130.))],
            ..Default::default()
        };
        e.selection = vec!["b".into(), "a".into()];
        e.begin_zone();
        e.resolve_zone_command(&frame);
        let zone = &e.sheet()["zones"][0];
        assert_eq!(zone["items"], json!(["b", "a"]));
        assert_eq!(zone_rect(zone), Some(rect(-10., -70., 120., 140.)));
    }

    #[test]
    fn small_drag_saves_actual_extent_and_only_collects_inside_that_extent() {
        let mut e = Editor::new(None, None);
        let frame = FrameData {
            floats: vec![Floating {
                id: "outside".into(),
                body: rect(18., 12., 4., 4.),
                branch: rect(18., 12., 4., 4.),
            }],
            ..Default::default()
        };
        e.finish_zone_drag(&frame, pos2(16., 40.), pos2(10., 10.), false);
        let z = &e.sheet()["zones"][0];
        assert_eq!(z["size"], json!({"width":6.,"height":30.}));
        assert_eq!(zone_rect(z), Some(rect(10., 10., 20., 30.)));
        assert!(z["items"].is_null());
        e.finish_zone_drag(&frame, pos2(10., 40.), pos2(10., 10.), false);
        assert_eq!(e.sheet()["zones"][1]["size"]["width"], 0.);
        e.finish_zone_drag(&frame, pos2(25., 10.), pos2(25., 10.), true);
        assert_eq!(zone_rect(&e.sheet()["zones"][2]), Some(rect(-25., -40., 100., 100.)));
    }

    #[test]
    fn canvas_drag_and_title_pick_use_the_painted_transform() {
        let ctx = egui::Context::default();
        let mut e = Editor::new(None, None);
        e.doc.sheets[0]["zones"] =
            json!([{"id":"old","title":"Owned","position":{"x":150,"y":10},"items":["taken"]}]);
        e.begin_zone();
        let origin = pos2(150., 120.);
        let frame = |e: &mut Editor, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(rect(0., 0., 800., 600.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    e.keys(ctx);
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let area = ui.available_rect_before_wrap();
                        ui.allocate_rect(area, Sense::click_and_drag());
                        paint(
                            &ui.painter_at(area),
                            e.sheet(),
                            origin,
                            2.,
                            [
                                ("included", rect(12., 15., 10., 9.), rect(12., 15., 10., 9.)),
                                ("taken", rect(14., 15., 10., 9.), rect(14., 15., 10., 9.)),
                                ("outside", rect(90., 30., 10., 9.), rect(90., 30., 10., 9.)),
                            ]
                             .into_iter(),
                            vec![],
                        );
                        let data = ctx
                            .data(|d| d.get_temp::<Arc<FrameData>>(frame_id(e.sheet())))
                            .unwrap();
                        e.zone_controls(ui, area, &data);
                    });
                },
            )
        };
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let start = origin + vec2(140., 90.);
        let end = origin + vec2(20., 20.);
        frame(&mut e, vec![]);
        frame(
            &mut e,
            vec![egui::Event::PointerMoved(start), pointer(start, true)],
        );
        frame(&mut e, vec![egui::Event::PointerMoved(end)]);
        frame(&mut e, vec![pointer(end, false)]);
        let new = &e.sheet()["zones"][1];
        assert_eq!(zone_rect(new), Some(rect(10., 10., 60., 35.)));
        assert_eq!(new["items"], json!(["included"]));
        assert_eq!(e.sheet()["zones"][0]["items"], json!(["taken"]));
        let id = text(new, "id").to_owned();
        let out = frame(&mut e, vec![]);
        assert!(out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="专区")));
        let title = ctx
            .data(|d| d.get_temp::<Arc<FrameData>>(frame_id(e.sheet())))
            .unwrap()
            .titles
            .last()
            .unwrap()
            .1
            .center();
        frame(
            &mut e,
            vec![egui::Event::PointerMoved(title), pointer(title, true)],
        );
        frame(&mut e, vec![pointer(title, false)]);
        assert!(matches!(&e.zone_tool,Tool::Edit{id:edited,..} if edited==&id));
        e.doc.sheets[0]["relationships"] =
            json!([{"end1Id":id,"end2Id":"f"},{"end1Id":"a","end2Id":"b"}]);
        e.remove_zone(&id);
        assert_eq!(zones(e.sheet()).len(), 1);
        assert_eq!(
            e.sheet()["relationships"],
            json!([{"end1Id":"a","end2Id":"b"}])
        );
        e.history(true);
        assert_eq!(zones(e.sheet()).len(), 2);
        e.begin_zone();
        frame(&mut e, vec![]);
        e.add_sheet();
        assert!(!e.zone_active());
    }

    #[test]
    fn floating_selection_wraps_whole_branch_and_zone_title_roundtrips() {
        let mut e = Editor::new(None, None);
        e.root_mut()["children"] =
            json!({"detached":[{"id":"f","title":"Float"}],"attached":[{"id":"a"}]});
        let frame = FrameData {
            floats: vec![Floating {
                id: "f".into(),
                body: rect(20., 30., 50., 20.),
                branch: rect(20., 30., 155., 60.),
            }],
            ..Default::default()
        };
        e.selection = vec!["a".into(), "f".into()];
        let before = e.sheet().clone();
        e.begin_zone();
        e.resolve_zone_command(&frame);
        let created = e.sheet()["zones"][0].clone();
        assert_eq!(created["items"], json!(["f"]));
        assert_eq!(zone_rect(&created), Some(rect(0., 10., 195., 100.)));
        let id = created["id"].as_str().unwrap().to_owned();
        e.doc.sheets[0]["zones"][0]["vendor"] = json!({"extra":true});
        e.rename_zone(&id, "Planning");
        let after = e.sheet().clone();
        e.rename_zone(&id, "Planning");
        e.history(true);
        assert_eq!(e.sheet()["zones"][0]["title"], created["title"]);
        e.history(true);
        assert_eq!(e.sheet(), &before);
        e.history(false);
        e.history(false);
        assert_eq!(e.sheet(), &after);
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/zone-roundtrip.xmind");
        e.doc.save(&path).unwrap();
        assert_eq!(Document::open(&path).unwrap().sheets[0], after);
        e.apply(crate::canvas::Action::Reparent("f".into(), "a".into()));
        assert_eq!(e.sheet()["zones"][0]["items"], json!([]));
        e.history(true);
        assert_eq!(e.sheet(), &after);
    }
}
