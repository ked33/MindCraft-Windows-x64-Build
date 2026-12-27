use crate::shortcuts::Command as Shortcut;
use crate::{recovery::Snapshot, editor::Editor, library::{Choice, Library, LibraryPalette}};
use eframe::{egui, App};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OpenTarget {
    #[default]
    Current,
    Foreground,
    Background,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TabAction {
    Select,
    Close,
}

fn document_tab(ui: &mut egui::Ui, pal: crate::interface::ChromePalette, label: &str, selected: bool) -> Option<TabAction> {
    let fill = if selected { pal.bar_bg } else { egui::Color32::TRANSPARENT };
    let stroke = if selected { egui::Stroke::new(1., pal.line) } else { egui::Stroke::NONE };
    // Register the whole tab before its controls so the dot and padding accept middle clicks too.
    let tab = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
        egui::Frame::NONE
            .fill(fill)
            .stroke(stroke)
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                if selected {
                    let (dot, _) = ui.allocate_exact_size(egui::vec2(6., 6.), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3., pal.acc);
                }
                let title = ui.selectable_label(selected, egui::RichText::new(label).size(12.0));
                let close = ui.small_button("×");
                (title, close)
            }).inner
    });
    let (title, close) = tab.inner;
    if close.clicked() || close.middle_clicked() || title.middle_clicked() || tab.response.middle_clicked() {
        Some(TabAction::Close)
    } else if title.clicked() || tab.response.clicked() {
        Some(TabAction::Select)
    } else {
        None
    }
}

pub struct Workspace {
    library: Library,
    tabs: Vec<Editor>,
    active: usize,
    home: bool,
    resume: bool,
    last: Option<PathBuf>,
    recovery: Option<Snapshot>,
    last_window_size: egui::Vec2,
    layout_passes: u8,
    last_system_dark: Option<bool>,
    settings_modal: crate::settings::SettingsModal,
}

impl Workspace {
    pub fn new(path: Option<PathBuf>, shot: Option<PathBuf>, library: Library) -> Self {
        let home = path.is_none();
        let recovery = if path.is_none() && shot.is_none() {
            crate::recovery::default_dir().and_then(|d| crate::recovery::read_snapshot(&d))
        } else {
            None
        };
        let mut ed = Editor::new(path, shot);
        ed.custom_title_bar = library.settings.custom_title_bar();
        ed.auto_save = library.settings.auto_save;
        ed.auto_save_secs = library.settings.auto_save_secs;
        ed.export_scale = library.settings.export_scale;
        ed.export_transparent_bg = library.settings.export_transparent_bg;
        ed.save_thumbnail = library.settings.save_thumbnail;
        ed.default_layout = library.settings.default_layout;
        ed.default_palette = library.settings.default_palette;
        ed.edit_new_topic = library.settings.edit_new_topic;
        ed.week_start = library.settings.week_start;
        ed.date_format = library.settings.date_format;
        ed.default_task_days = library.settings.default_task_days;
        ed.canvas.wheel_zoom = library.settings.wheel_behavior == crate::settings::WheelBehavior::Zoom;
        ed.canvas.wheel_sensitivity = library.settings.wheel_sensitivity;
        ed.canvas.show_navigator = library.settings.show_canvas_navigator;
        ed.canvas.show_floating_outline = library.settings.show_floating_outline;
        ed.canvas.show_quick_add = library.settings.show_quick_add;
        Self {
            library,
            tabs: vec![ed],
            active: 0,
            home,
            resume: !home,
            last: None,
            recovery,
            last_window_size: egui::Vec2::ZERO,
            layout_passes: 4,
            last_system_dark: None,
            settings_modal: crate::settings::SettingsModal::default(),
        }
    }

    pub fn editor(&self) -> &Editor {
        &self.tabs[self.active.min(self.tabs.len().saturating_sub(1))]
    }

    pub fn editor_mut(&mut self) -> &mut Editor {
        let idx = self.active.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[idx]
    }

    fn sync_tab_settings(&mut self, dark: bool) {
        let s = &self.library.settings;
        for tab in &mut self.tabs {
            tab.dark_mode = dark;
            tab.custom_title_bar = s.custom_title_bar();
            tab.auto_save = s.auto_save;
            tab.auto_save_secs = s.auto_save_secs;
            tab.export_scale = s.export_scale;
            tab.export_transparent_bg = s.export_transparent_bg;
            tab.export_expand_folded = s.export_expand_folded;
            tab.save_thumbnail = s.save_thumbnail;
            tab.default_layout = s.default_layout;
            tab.default_palette = s.default_palette;
            tab.edit_new_topic = s.edit_new_topic;
            tab.week_start = s.week_start;
            tab.date_format = s.date_format;
            tab.default_task_days = s.default_task_days;
            tab.canvas.wheel_zoom = s.wheel_behavior == crate::settings::WheelBehavior::Zoom;
            tab.canvas.wheel_sensitivity = s.wheel_sensitivity;
            tab.canvas.show_navigator = s.show_canvas_navigator;
            tab.canvas.show_floating_outline = s.show_floating_outline;
            tab.canvas.show_quick_add = s.show_quick_add;
        }
    }

    fn new_tab(&mut self, path: Option<PathBuf>) {
        let mut ed = Editor::new(path, None);
        ed.custom_title_bar = self.library.settings.custom_title_bar();
        ed.canvas.layout = self.library.settings.default_layout;
        if ed.path.is_none() { ed.use_default_palette(self.library.settings.default_palette); }
        self.tabs.push(ed);
        self.active = self.tabs.len() - 1;
        self.home = false;
        self.resume = true;
    }

    fn close_active_tab(&mut self, ctx: &egui::Context) {
        if self.home {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            self.close_tab(self.active);
        }
    }

    fn close_tab(&mut self, index: usize) {
        if !self.tabs[index].confirm() {
            return;
        }
        if self.tabs.len() == 1 {
            // A closed map must not be reused by the same-path tab lookup.
            self.tabs[0] = Editor::new(None, None);
            self.last = None;
            self.home = true;
            self.resume = false;
        } else {
            self.tabs.remove(index);
            if index < self.active {
                self.active -= 1;
            } else {
                self.active = self.active.min(self.tabs.len() - 1);
            }
        }
    }

    fn open_recent(&mut self, path: PathBuf, target: OpenTarget) {
        // Validate the file in an independent editor before asking to discard
        // unsaved changes. A failed open must never create or replace a tab.
        let ed = Editor::new(Some(path.clone()), None);
        if ed.message.starts_with("打开失败") || ed.message == "文件没有画布" {
            self.editor_mut().message = ed.message;
            return;
        }
        match target {
            OpenTarget::Current => {
                if !self.editor().confirm() { return; }
                *self.editor_mut() = ed;
            }
            OpenTarget::Foreground | OpenTarget::Background => {
                self.tabs.push(ed);
                if target == OpenTarget::Foreground { self.active = self.tabs.len()-1; }
            }
        }
        self.library.remember(&path);
        self.last = self.editor().path.clone();
    }

    fn global_keys(&mut self, ctx: &egui::Context) {
        if self.settings_modal.open || self.editor().pitch.active {return;}
        let keys = self.library.settings.shortcuts.clone();
        if keys.take(ctx, Shortcut::Settings) {
            self.settings_modal.open = true;
        } else if keys.take(ctx, Shortcut::Close) {
            self.close_active_tab(ctx);
        } else if !self.home {
            if keys.take(ctx, Shortcut::NewTab) {
                self.new_tab(None);
            } else if self.tabs.len() > 1 {
                for (idx, cmd) in Shortcut::TABS.into_iter().enumerate() {
                    if keys.take(ctx, cmd) {
                        self.active = if idx == 8 {self.tabs.len()-1} else {idx.min(self.tabs.len()-1)};
                        break;
                    }
                }
            }
        }
    }

    fn dispatch(&mut self, ctx: &egui::Context, choice: Choice) {
        let p = match choice {
            Choice::New => {
                if !self.editor_mut().confirm() { return; }
                self.editor_mut().dirty = false;
                self.editor_mut().new_doc();
                None
            }
            Choice::Demo => {
                if !self.editor_mut().confirm() { return; }
                let shot = self.editor_mut().shot.take();
                let idx = self.active;
                self.tabs[idx] = Editor::new(None, shot);
                None
            }
            Choice::Template(id) => {
                if let Some(doc) = crate::templates::build(&id) {
                    let open_new = self.library.settings.open_in_new_tab
                        && (self.tabs.len() > 1 || self.editor().path.is_some() || self.editor().dirty);
                    if open_new {
                        let mut ed = Editor::new(None, None);
                        ed.reset(doc, None);
                        ed.dirty = false;
                        self.tabs.push(ed);
                        self.active = self.tabs.len() - 1;
                    } else if self.editor_mut().confirm() {
                        self.editor_mut().reset(doc, None);
                        self.editor_mut().dirty = false;
                    }
                }
                None
            }
            Choice::Resume => None,
            Choice::Settings => {
                self.settings_modal.open = true;
                return;
            }
            Choice::AddFolder => {
                if let Some(dir) = rfd::FileDialog::new().set_title("添加本地文件夹").pick_folder() {
                    self.library.add_folder(dir);
                }
                return;
            }
            Choice::BatchExport { paths, format, expand_folded } => {
                let Some(dest_dir) = rfd::FileDialog::new().set_title("选择批量导出文件夹").pick_folder() else {
                    return;
                };
                let opts = crate::export::ExportOptions {
                    expand_folded,
                    scale: self.library.settings.export_scale,
                    transparent_bg: self.library.settings.export_transparent_bg,
                };
                let report = crate::export::batch_export_files(ctx, &paths, &dest_dir, format, &opts);
                self.library.status_notice = Some(if report.failed.is_empty() {
                    format!("批量导出完成：已导出 {} 个文件到 {}", report.succeeded, dest_dir.display())
                } else {
                    format!("批量导出完成：成功 {} 个，失败 {} 个", report.succeeded, report.failed.len())
                });
                self.library.batch_mode = false;
                self.library.batch_selected.clear();
                return;
            }
            Choice::Open => {
                let Some(p) = rfd::FileDialog::new()
                    .add_filter("支持的导图", &["xmind", "mindcraft", "md", "markdown", "opml", "mm"])
                    .pick_file()
                else {
                    return;
                };
                Some(p)
            }
            Choice::Path(p) => Some(p),
        };
        if let Some(path) = p {
            if let Some(idx) = self.tabs.iter().position(|t| t.path.as_ref() == Some(&path)) {
                self.active = idx;
                self.home = false;
                self.resume = true;
                return;
            }
            let open_new_tab = self.library.settings.open_in_new_tab
                && (self.tabs.len() > 1 || self.editor().path.is_some() || self.editor().dirty);
            if open_new_tab {
                let mut ed = Editor::new(None, None);
                ed.message.clear();
                ed.load(path);
                if ed.message.starts_with("打开失败") || ed.message == "文件没有画布" {
                    rfd::MessageDialog::new().set_title("无法打开导图").set_description(&ed.message).show();
                    return;
                }
                self.tabs.push(ed);
                self.active = self.tabs.len() - 1;
            } else {
                self.editor_mut().message.clear();
                self.editor_mut().load(path);
                if self.editor().message.starts_with("打开失败") || self.editor().message == "文件没有画布" {
                    rfd::MessageDialog::new().set_title("无法打开导图").set_description(&self.editor().message).show();
                    self.editor_mut().message.clear();
                    return;
                }
            }
        }
        self.home = false;
        self.resume = true;
    }

    pub fn open_panel(&mut self, panels: &str) {
        use crate::editor::{LeftPanel, Panel};
        self.home = false;
        let ed = self.editor_mut();
        for p in panels.split(',') {
            match p {
                "format" | "map" => { ed.panel = Panel::Format; ed.inspector_tab = usize::from(p == "format"); }
                "slide" => { ed.panel = Panel::Slide; }
                "markers" | "illustrations" | "stickers" => {
                    ed.panel = Panel::Markers;
                    ed.marker_tab = match p { "illustrations" => 1, "stickers" => 2, _ => 0 };
                }
                "search" => ed.left = LeftPanel::Search,
                p if p.starts_with("pitch") => {
                    // `pitch`, `pitch:3`, `pitch:3:2`, optionally `-notes`.
                    let notes = p.ends_with("-notes");
                    let mut parts = p.trim_end_matches("-notes").split(':').skip(1);
                    let slide = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    let revealed = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    ed.pitch.open_at(slide, revealed, notes);
                }
                "task" => ed.open_task(),
                _ => (),
            }
        }
    }
}

impl App for Workspace {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let dark = match self.library.settings.theme {
            crate::settings::ThemeMode::Dark => true,
            crate::settings::ThemeMode::Light => false,
            crate::settings::ThemeMode::System => visuals.dark_mode,
        };
        if self.home {
            LibraryPalette::new(dark).bg.to_normalized_gamma_f32()
        } else if dark {
            egui::Color32::from_rgb(24, 26, 32).to_normalized_gamma_f32()
        } else {
            egui::Color32::from_gray(242).to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let win_size = ctx.screen_rect().size();
        if win_size != self.last_window_size {
            self.last_window_size = win_size;
            self.layout_passes = 3;
        }
        let system_dark = crate::settings::resolve_dark(crate::settings::ThemeMode::System, ctx);
        let theme_changed = self.last_system_dark != Some(system_dark);
        if theme_changed {
            self.last_system_dark = Some(system_dark);
        }
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("reposition-traffic-lights"))).unwrap_or(false) {
            self.layout_passes = self.layout_passes.max(2);
        }
        crate::macos_window::position_traffic_lights();
        if self.layout_passes > 0 {
            crate::macos_window::configure_app_menu(crate::APP_NAME);
            crate::macos_window::sync_dev_dock_icon();
            self.layout_passes -= 1;
        } else if theme_changed {
            crate::macos_window::sync_dev_dock_icon();
        }
        for path in crate::macos_window::take_pending_open_files() {
            self.dispatch(ctx, Choice::Path(path));
        }
        let dark = crate::settings::resolve_dark(self.library.settings.theme, ctx);
        crate::interface::apply_theme(ctx, dark);
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("toggle-export-expand-folded"))).unwrap_or(false) {
            self.library.settings.export_expand_folded = !self.library.settings.export_expand_folded;
            self.library.persist();
        }
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("theme-label"), self.library.settings.theme.label().to_owned()));
        self.sync_tab_settings(dark);

        let keys = self.library.settings.shortcuts.clone();
        keys.install(ctx);
        crate::fonts::sync_ui_font(ctx, &self.library.settings.ui_font);
        self.global_keys(ctx);
        // Settings render last. Isolate their input from the underlying canvas,
        // search fields and home shortcuts, including text and IME events.
        let mut modal_events = Vec::new();
        if self.settings_modal.open {
            ctx.input_mut(|i| i.events.retain(|event| {
                if crate::shortcuts::keyboard_event(event) {
                    modal_events.push(event.clone());
                    false
                } else { true }
            }));
        }

        if self.home {
            crate::interface::set_window_title(ctx, crate::APP_NAME.into());
            if let Some(Snapshot { doc, source, title, owner }) = self.recovery.clone() {
                egui::Window::new("恢复未保存的导图")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 28.0])
                    .show(ctx, |ui| {
                        ui.label(format!("检测到上次未正常退出的自动保存快照：「{title}」"));
                        ui.horizontal(|ui| {
                            if ui.button("恢复快照").clicked() {
                                self.editor_mut().reset(doc, source);
                                self.editor_mut().recovery_owner = Some(owner.clone());
                                if self.editor().path.is_none() {
                                    if let Some(dir) = crate::recovery::default_dir() {
                                        self.editor_mut().restore_views(Some(&dir.join(crate::recovery::ARCHIVE)));
                                    }
                                }
                                self.editor_mut().dirty = true;
                                self.home = false;
                                self.resume = true;
                                self.recovery = None;
                            }
                            if ui.button("忽略并清理").clicked() {
                                if let Some(dir) = crate::recovery::default_dir() {
                                    crate::recovery::clear_owned_snapshot(&dir, &owner);
                                }
                                self.recovery = None;
                            }
                        });
                    });
            }
            let action = self.library.show(ctx, self.resume);
            let drop = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
            let hotkey = if keys.take(ctx, Shortcut::Open) { Some(Choice::Open) }
                else if keys.take(ctx, Shortcut::New) { Some(Choice::New) }
                else { None };
            if let Some(choice) = drop.map(Choice::Path).or(hotkey).or(action) {
                self.dispatch(ctx, choice);
            }
            self.editor_mut().finish_frame(ctx);
        } else {
            if ctx.memory(|m| m.any_popup_open()) {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("recent-paths"),self.library.recent_paths()));
            }
            let show_tabs = self.tabs.len() > 1 && !self.editor().focus && !self.editor().pitch.active;
            let mut tab_action = None;
            let mut add_new = false;
            let tabs_snapshot: Vec<String> = self.tabs.iter().map(|t| {
                let name = t.path.as_ref()
                    .and_then(|p| p.file_stem())
                    .and_then(|s| s.to_str())
                    .unwrap_or("未命名导图");
                if t.dirty { format!("● {name}") } else { name.to_owned() }
            }).collect();
            let active_idx = self.active;
            let pal = crate::interface::ChromePalette::new(dark);

            self.editor_mut().update_workspace(ctx, |ctx| {
                if !show_tabs {
                    return;
                }
                egui::TopBottomPanel::top("doc-tabs")
                    .exact_height(30.0)
                    .frame(egui::Frame::new().fill(pal.sidebar_bg).inner_margin(egui::Margin::symmetric(10, 0)))
                    .show_separator_line(false)
                    .show(ctx, |ui| {
                        let bar = ui.max_rect();
                        ui.painter().hline(0.0..=ctx.screen_rect().width(), bar.bottom() - 0.5, egui::Stroke::new(1.0_f32, pal.line));
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            for (i, label) in tabs_snapshot.iter().enumerate() {
                                if let Some(action) = document_tab(ui, pal, label, i == active_idx) {
                                    tab_action = Some((i, action));
                                }
                            }
                            if ui.small_button("+").on_hover_text(keys.tip(Shortcut::NewTab,"新建标签页")).clicked() {
                                add_new = true;
                            }
                        });
                    });
            });
            if let Some((index, action)) = tab_action {
                match action {
                    TabAction::Select => self.active = index,
                    TabAction::Close => self.close_tab(index),
                }
            }
            if add_new { self.new_tab(None); }

            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("go-home"))).unwrap_or(false) {
                self.home = true;
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open-settings"))).unwrap_or(false) {
                self.settings_modal.open = true;
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open-templates"))).unwrap_or(false) {
                self.home = true;
                self.library.open_templates();
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("cycle-theme"))).unwrap_or(false) {
                self.library.settings.theme = self.library.settings.theme.next();
                self.library.persist();
            }
            if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("new-tab"))).unwrap_or(false) {
                self.new_tab(None);
            }
            if let Some(saved_path) = self.editor_mut().just_saved.take() {
                if self.editor().shot.is_none() {
                    self.library.remember(&saved_path);
                }
            }
            if let Some((path, target)) = ctx.data_mut(|d| d.remove_temp::<(PathBuf, OpenTarget)>(egui::Id::new("open-recent"))) {
                self.open_recent(path, target);
                ctx.request_repaint();
            }
            let cur_path = self.editor().path.clone();
            if cur_path != self.last {
                if self.editor().shot.is_none() {
                    if let Some(ref p) = cur_path { self.library.remember(p); }
                }
                self.last = cur_path;
            }
        }
        ctx.input_mut(|i| i.events.extend(modal_events));
        let custom = self.library.settings.custom_title_bar();
        let warning = self.library.warning();
        if self.settings_modal.show(ctx, &mut self.library.settings, system_dark, warning) {
            self.library.persist();
            if custom != self.library.settings.custom_title_bar() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!self.library.settings.custom_title_bar()));
                ctx.request_repaint();
            }
        }
        if custom && !self.editor().pitch.active {
            crate::window_chrome::resize_edges(ctx);
        }

        // The native close button, Alt+F4 and the toolbar close the whole workspace.
        if ctx.input(|i| i.viewport().close_requested()) && !self.editor().close_ok {
            if let Some(index) = self.tabs.iter().position(|tab| !tab.confirm_discard()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.active = index;
                self.home = false;
            } else {
                for tab in &self.tabs {
                    tab.clear_autosave();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_open_targets_replace_activate_or_preserve_current_tab() {
        let mut ws = Workspace::new(None,None,Library::default());
        let dir = std::env::temp_dir().join(format!("mindcraft-recent-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.xmind");
        crate::document::Document::blank().save(&path).unwrap();
        ws.home=false;
        ws.open_recent(path.clone(),OpenTarget::Current);
        assert_eq!(ws.tabs.len(),1);
        assert_eq!(ws.editor().path.as_ref(),Some(&path));
        ws.editor_mut().dirty=true;
        ws.open_recent(path.clone(),OpenTarget::Background);
        assert_eq!((ws.tabs.len(),ws.active),(2,0));
        assert!(ws.editor().dirty);
        ws.open_recent(path.clone(),OpenTarget::Foreground);
        assert_eq!((ws.tabs.len(),ws.active),(3,2));
        assert_eq!(ws.editor().path.as_ref(),Some(&path));
        assert!(!ws.editor().dirty);
        std::fs::remove_file(&path).unwrap();
        ws.open_recent(path,OpenTarget::Foreground);
        assert_eq!((ws.tabs.len(),ws.active),(3,2));
        assert!(ws.editor().message.starts_with("打开失败"));
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn middle_click_closes_the_target_document_and_preserves_other_active_tabs() {
        use egui::{Event, PointerButton, Shape};
        let ctx = egui::Context::default();
        let mut ws = Workspace::new(None, None, Library::default());
        for _ in 0..3 { ws.new_tab(None); }
        for (tab, name) in ws.tabs.iter_mut().zip(["Alpha", "Beta", "Gamma", "Delta"]) {
            tab.path = Some(PathBuf::from(name));
        }
        let frame = |ws: &Workspace, events| {
            let mut action = None;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 500.))),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::TopBottomPanel::top("doc-tabs").exact_height(30.).show(ctx, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let pal = crate::interface::ChromePalette::new(false);
                        for (i, tab) in ws.tabs.iter().enumerate() {
                            let label = tab.path.as_ref().unwrap().to_str().unwrap();
                            if let Some(a) = document_tab(ui, pal, label, ws.active == i) {
                                action = Some((i, a));
                            }
                        }
                    });
                });
            });
            (output, action)
        };
        let click = |ws: &Workspace, label: &str, button| {
            let (output, _) = frame(ws, vec![]);
            let pos = output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            }).expect("visible tab title");
            let event = |pressed| vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button, pressed, modifiers: egui::Modifiers::NONE,
            }];
            assert_eq!(frame(ws, event(true)).1, None);
            frame(ws, event(false)).1
        };
        assert_eq!(click(&ws, "Beta", PointerButton::Primary), Some((1, TabAction::Select)));
        ws.active = 1;
        for (label, index, active) in [("Alpha", 0, "Beta"), ("Delta", 2, "Beta"), ("Beta", 0, "Gamma")] {
            assert_eq!(click(&ws, label, PointerButton::Middle), Some((index, TabAction::Close)));
            ws.close_tab(index);
            assert_eq!(ws.editor().path.as_deref(), Some(std::path::Path::new(active)));
        }
        assert_eq!(ws.tabs.len(), 1);
        assert!(!ws.home);
    }

    #[test]
    fn command_shortcuts_switch_and_close_tabs() {
        let mut ws = Workspace::new(None, None, Library::default());
        ws.new_tab(None);
        ws.new_tab(None);
        assert_eq!(ws.tabs.len(), 3);
        assert_eq!(ws.active, 2);

        let ctx = egui::Context::default();
        let frame_with = |ws: &mut Workspace, key: egui::Key| {
            // Separate presses, even for successive Ctrl+W checks.
            let _ = ctx.run(egui::RawInput { events: vec![egui::Event::Key {
                key, physical_key:None, pressed:false, repeat:false, modifiers:egui::Modifiers::COMMAND,
            }], ..Default::default() }, |_| {});
            let _ = ctx.run(egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                }],
                ..Default::default()
            }, |ctx| {
                ws.global_keys(ctx);
            });
        };

        frame_with(&mut ws, egui::Key::Num1);
        assert_eq!(ws.active, 0);
        frame_with(&mut ws, egui::Key::Num9);
        assert_eq!(ws.active, 2);
        frame_with(&mut ws, egui::Key::W);
        assert_eq!(ws.tabs.len(), 2);
        frame_with(&mut ws, egui::Key::W);
        assert_eq!(ws.tabs.len(), 1);
        ws.editor_mut().path = Some(PathBuf::from("closed.xmind"));
        frame_with(&mut ws, egui::Key::W);
        assert!(ws.editor().path.is_none());
        assert!(ws.home);
        assert!(!ws.resume);

        ws.home = false;
        let _ = ctx.run(egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Comma,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            ..Default::default()
        }, |ctx| {
            ws.global_keys(ctx);
        });
        assert!(ws.settings_modal.open);
        assert!(!ws.home);
    }
}
