use crate::shortcuts::{Bindings, Command, ShortcutEditor};
use eframe::egui::{self, *};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

pub(crate) const WHEEL_SENSITIVITY: std::ops::RangeInclusive<f32> = 1.0..=20.0;

pub(crate) fn clamp_wheel_sensitivity(value: f32) -> f32 {
    value.clamp(*WHEEL_SENSITIVITY.start(), *WHEEL_SENSITIVITY.end())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WheelBehavior {
    #[default]
    Pan,
    Zoom,
}

impl WheelBehavior {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pan => "pan",
            Self::Zoom => "zoom",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "zoom" => Self::Zoom,
            _ => Self::Pan,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pan => "平移画布",
            Self::Zoom => "缩放画布",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeekStart {
    #[default]
    Monday,
    Sunday,
}

impl WeekStart {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Monday => "monday",
            Self::Sunday => "sunday",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "sunday" => Self::Sunday,
            _ => Self::Monday,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Monday => "周一",
            Self::Sunday => "周日",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DateFormat {
    #[default]
    Iso,
    Slash,
    Chinese,
}

impl DateFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Iso => "iso",
            Self::Slash => "slash",
            Self::Chinese => "chinese",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "slash" => Self::Slash,
            "chinese" => Self::Chinese,
            _ => Self::Iso,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Iso => "YYYY-MM-DD",
            Self::Slash => "YYYY/MM/DD",
            Self::Chinese => "MM月DD日",
        }
    }

    pub fn format_date(self, d: time::Date) -> String {
        match self {
            Self::Iso => d.to_string(),
            Self::Slash => format!("{:04}/{:02}/{:02}", d.year(), d.month() as u8, d.day()),
            Self::Chinese => format!("{:02}月{:02}日", d.month() as u8, d.day()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppSettings {
    pub shortcuts: Bindings,
    pub ui_font: String,
    pub theme: ThemeMode,
    pub show_previews: bool,
    pub auto_save: bool,
    pub auto_save_secs: u64,
    pub open_in_new_tab: bool,
    pub hide_windows_title_bar: bool,
    pub wheel_behavior: WheelBehavior,
    pub wheel_sensitivity: f32,
    pub show_canvas_navigator: bool,
    pub show_floating_outline: bool,
    pub show_quick_add: bool,
    pub edit_new_topic: bool,
    pub default_layout: usize,
    pub default_palette: usize,
    pub week_start: WeekStart,
    pub date_format: DateFormat,
    pub default_task_days: u64,
    pub export_scale: f32,
    pub export_transparent_bg: bool,
    pub export_expand_folded: bool,
    pub save_thumbnail: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            shortcuts: Bindings::default(),
            ui_font: String::new(),
            theme: ThemeMode::System,
            show_previews: true,
            auto_save: true,
            auto_save_secs: 30,
            open_in_new_tab: true,
            hide_windows_title_bar: true,
            wheel_behavior: WheelBehavior::Pan,
            wheel_sensitivity: 1.0,
            show_canvas_navigator: true,
            show_floating_outline: true,
            show_quick_add: true,
            edit_new_topic: false,
            default_layout: 0,
            default_palette: 0,
            week_start: WeekStart::Monday,
            date_format: DateFormat::Iso,
            default_task_days: 1,
            export_scale: 2.0,
            export_transparent_bg: false,
            export_expand_folded: true,
            save_thumbnail: true,
        }
    }
}

impl AppSettings {
    pub fn custom_title_bar(&self) -> bool {
        cfg!(windows) && self.hide_windows_title_bar
    }

    pub fn from_json(saved: &Value) -> Self {
        let mut s = Self::default();
        if let Some(v) = saved["showPreviews"].as_bool() {
            s.show_previews = v;
        }
        let cfg = &saved["settings"];
        s.shortcuts = Bindings::from_json(&cfg["shortcuts"]);
        s.ui_font = cfg["uiFont"].as_str().unwrap_or_default().to_owned();
        if let Some(t) = cfg["theme"].as_str() {
            s.theme = ThemeMode::from_str(t);
        }
        if let Some(v) = cfg["showPreviews"].as_bool() {
            s.show_previews = v;
        }
        if let Some(v) = cfg["autoSave"].as_bool() {
            s.auto_save = v;
        }
        if let Some(v) = cfg["autoSaveSecs"].as_u64() {
            if matches!(v, 15 | 30 | 60 | 120) {
                s.auto_save_secs = v;
            }
        }
        if let Some(v) = cfg["openInNewTab"].as_bool() {
            s.open_in_new_tab = v;
        }
        if let Some(v) = cfg["hideWindowsTitleBar"].as_bool() {
            s.hide_windows_title_bar = v;
        }
        if let Some(v) = cfg["wheelBehavior"].as_str() {
            s.wheel_behavior = WheelBehavior::from_str(v);
        }
        if let Some(v) = cfg["wheelSensitivity"].as_f64() {
            s.wheel_sensitivity = clamp_wheel_sensitivity(v as f32);
        }
        if let Some(v) = cfg["showCanvasNavigator"].as_bool() {
            s.show_canvas_navigator = v;
        }
        if let Some(v) = cfg["showFloatingOutline"].as_bool() {
            s.show_floating_outline = v;
        }
        if let Some(v) = cfg["showQuickAdd"].as_bool() {
            s.show_quick_add = v;
        }
        if let Some(v) = cfg["editNewTopic"].as_bool() {
            s.edit_new_topic = v;
        }
        if let Some(v) = cfg["defaultLayout"].as_u64() {
            if matches!(v as usize, 0 | 1 | 3 | 5 | 6 | 7) {
                s.default_layout = v as usize;
            }
        }
        if let Some(v) = cfg["defaultPalette"].as_u64() {
            if v < crate::palettes::COUNT as u64 {
                s.default_palette = v as usize;
            }
        }
        if let Some(v) = cfg["weekStart"].as_str() {
            s.week_start = WeekStart::from_str(v);
        }
        if let Some(v) = cfg["dateFormat"].as_str() {
            s.date_format = DateFormat::from_str(v);
        }
        if let Some(v) = cfg["defaultTaskDays"].as_u64() {
            if matches!(v, 1 | 2 | 3 | 5 | 7) {
                s.default_task_days = v;
            }
        }
        if let Some(v) = cfg["exportScale"].as_f64() {
            let f = v as f32;
            if (f - 1.0).abs() < 0.05 || (f - 2.0).abs() < 0.05 || (f - 3.0).abs() < 0.05 {
                s.export_scale = f.round();
            }
        }
        if let Some(v) = cfg["exportTransparentBg"].as_bool() {
            s.export_transparent_bg = v;
        }
        if let Some(v) = cfg["exportExpandFolded"].as_bool() {
            s.export_expand_folded = v;
        }
        if let Some(v) = cfg["saveThumbnail"].as_bool() {
            s.save_thumbnail = v;
        }
        s
    }

    pub fn to_json(&self) -> Value {
        json!({
            "theme": self.theme.as_str(),
            "uiFont": self.ui_font,
            "shortcuts": self.shortcuts.to_json(),
            "showPreviews": self.show_previews,
            "autoSave": self.auto_save,
            "autoSaveSecs": self.auto_save_secs,
            "openInNewTab": self.open_in_new_tab,
            "hideWindowsTitleBar": self.hide_windows_title_bar,
            "wheelBehavior": self.wheel_behavior.as_str(),
            "wheelSensitivity": self.wheel_sensitivity,
            "showCanvasNavigator": self.show_canvas_navigator,
            "showFloatingOutline": self.show_floating_outline,
            "showQuickAdd": self.show_quick_add,
            "editNewTopic": self.edit_new_topic,
            "defaultLayout": self.default_layout,
            "defaultPalette": self.default_palette,
            "weekStart": self.week_start.as_str(),
            "dateFormat": self.date_format.as_str(),
            "defaultTaskDays": self.default_task_days,
            "exportScale": self.export_scale,
            "exportTransparentBg": self.export_transparent_bg,
            "exportExpandFolded": self.export_expand_folded,
            "saveThumbnail": self.save_thumbnail,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Editor,
    Calendar,
    Export,
    Shortcuts,
}

impl SettingsTab {
    const ALL: [Self; 5] = [
        Self::General,
        Self::Editor,
        Self::Calendar,
        Self::Export,
        Self::Shortcuts,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::General => "常规",
            Self::Editor => "编辑器",
            Self::Calendar => "日历",
            Self::Export => "导出",
            Self::Shortcuts => "快捷键",
        }
    }

    fn icon(self) -> char {
        match self {
            Self::General => '\u{e157}',
            Self::Editor => '\u{e379}',
            Self::Calendar => '\u{e07d}',
            Self::Export => '\u{e158}',
            Self::Shortcuts => '\u{e10b}',
        }
    }
}

#[derive(Default)]
pub struct SettingsModal {
    pub open: bool,
    pub tab: SettingsTab,
    shortcuts: ShortcutEditor,
}

impl SettingsModal {
    fn close(&mut self, ctx: &Context) {
        self.open = false;
        self.shortcuts.cancel();
        ctx.memory_mut(|m| m.close_popup());
        ctx.request_repaint();
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut AppSettings,
        system_dark: bool,
        warning: Option<&str>,
    ) -> bool {
        if !self.open {
            return false;
        }
        let mut changed = false;
        if self.tab == SettingsTab::Shortcuts && self.shortcuts.capturing() {
            changed |= self.shortcuts.capture(ctx, &mut settings.shortcuts);
        } else if settings.shortcuts.take(ctx, Command::Close)
            || settings.shortcuts.take(ctx, Command::Settings)
            || (!ctx.memory(|m|m.any_popup_open()) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))) {
            self.close(ctx);
            return false;
        }
        let dark = resolve_dark(settings.theme, ctx);
        let screen = ctx.screen_rect();
        let modal_w = (screen.width() - 48.0).clamp(540.0, 700.0);
        let modal_h = (screen.height() - 48.0).clamp(420.0, 520.0);
        let mut close_clicked = false;

        let card_bg = if dark { Color32::from_rgb(35, 38, 46) } else { Color32::WHITE };
        let rail_bg = if dark { Color32::from_rgb(30, 32, 39) } else { Color32::from_rgb(246, 246, 248) };
        let card_border = if dark { Color32::from_rgb(62, 67, 78) } else { Color32::from_rgb(220, 224, 232) };
        let ink = if dark { Color32::from_rgb(242, 245, 250) } else { Color32::from_rgb(24, 24, 27) };
        let muted = if dark { Color32::from_rgb(168, 176, 190) } else { Color32::from_rgb(113, 113, 122) };
        let line = if dark { Color32::from_rgb(54, 58, 68) } else { Color32::from_rgb(228, 230, 235) };
        let acc = if dark { Color32::from_rgb(235, 94, 102) } else { Color32::from_rgb(217, 70, 78) };
        let tint = if dark { Color32::from_rgb(66, 36, 40) } else { Color32::from_rgb(252, 236, 237) };

        // A separate foreground Area can bring the backdrop above the card on the next open.
        let response = egui::Modal::new(Id::new("settings-floating-modal"))
            .backdrop_color(Color32::from_black_alpha(if dark { 115 } else { 42 }))
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, card_border))
                    .corner_radius(14.0)
                    .shadow(epaint::Shadow {
                        offset: [0, 14],
                        blur: 36,
                        spread: 2,
                        color: Color32::from_black_alpha(if dark { 140 } else { 48 }),
                    })
                    .show(ui, |ui| {
                        let modal_rect = Rect::from_min_size(ui.max_rect().min, vec2(modal_w, modal_h));
                        ui.set_min_size(modal_rect.size());
                        ui.set_max_size(modal_rect.size());

                        let rail_w = 180.0;
                        let rail_rect = Rect::from_min_size(modal_rect.min, vec2(rail_w, modal_h));
                        ui.painter().rect_filled(rail_rect, epaint::CornerRadius { nw: 14, sw: 14, ne: 0, se: 0 }, rail_bg);
                        ui.painter().vline(rail_rect.right(), rail_rect.y_range(), Stroke::new(1.0_f32, line));

                        // Left rail: traffic lights + title + vertical tab list + version footer
                        ui.scope_builder(UiBuilder::new().max_rect(rail_rect), |ui| {
                            let (header, _) = ui.allocate_exact_size(vec2(rail_w, 38.0), Sense::hover());
                            let close_center = pos2(header.left() + 18.0, header.center().y);
                            let close_res = ui.interact(
                                Rect::from_center_size(close_center, vec2(18.0, 18.0)),
                                ui.id().with("settings-close-dot"),
                                Sense::click(),
                            ).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("关闭设置 (Esc)");
                            ui.painter().circle_filled(close_center, 6.0, Color32::from_rgb(255, 95, 87));
                            if close_res.hovered() {
                                ui.painter().text(
                                    close_center,
                                    Align2::CENTER_CENTER,
                                    "×",
                                    FontId::proportional(11.0),
                                    Color32::from_rgb(90, 16, 12),
                                );
                            }
                            if close_res.clicked() {
                                close_clicked = true;
                            }
                            let inert_dot = if dark { Color32::from_rgb(68, 72, 82) } else { Color32::from_rgb(222, 225, 230) };
                            for i in 1..=2 {
                                ui.painter().circle_filled(close_center + vec2(i as f32 * 18.0, 0.0), 6.0, inert_dot);
                            }
                            ui.painter().text(
                                pos2(header.right() - 14.0, header.center().y),
                                Align2::RIGHT_CENTER,
                                "偏好设置",
                                FontId::proportional(12.0),
                                muted,
                            );

                            ui.add_space(6.0);
                            for (idx, tab) in SettingsTab::ALL.into_iter().enumerate() {
                                let (r, _) = ui.allocate_exact_size(vec2(rail_w - 20.0, 32.0), Sense::hover());
                                let r = r.translate(vec2(10.0, 0.0));
                                let res = ui.interact(r, ui.id().with(("settings-tab", idx)), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                let active = self.tab == tab;
                                if active || res.hovered() {
                                    let fill = if active {
                                        tint
                                    } else if dark {
                                        Color32::from_rgb(44, 48, 58)
                                    } else {
                                        Color32::from_rgb(236, 238, 242)
                                    };
                                    ui.painter().rect_filled(r, 8.0, fill);
                                }
                                let fg = if active { acc } else { ink };
                                ui.painter().text(
                                    pos2(r.left() + 18.0, r.center().y),
                                    Align2::CENTER_CENTER,
                                    tab.icon(),
                                    FontId::new(15.0, FontFamily::Name("lucide".into())),
                                    fg,
                                );
                                ui.painter().text(
                                    pos2(r.left() + 34.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    tab.label(),
                                    FontId::proportional(13.0),
                                    fg,
                                );
                                if res.clicked() {
                                    self.shortcuts.cancel();
                                    self.tab = tab;
                                }
                            }

                            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(14.0);
                                    ui.label(RichText::new(format!("MindCraft v{}", env!("CARGO_PKG_VERSION"))).size(11.0).color(muted));
                                });
                            });
                        });

                        let body_rect = Rect::from_min_max(
                            pos2(rail_rect.right() + 24.0, modal_rect.top() + 20.0),
                            pos2(modal_rect.right() - 22.0, modal_rect.bottom() - 16.0),
                        );
                        ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
                            ui.label(RichText::new(self.tab.label()).size(16.0).strong().color(ink));
                            ui.add_space(10.0);
                            if self.tab == SettingsTab::Shortcuts {
                                changed |= self.shortcuts.header(ui, &mut settings.shortcuts);
                            }
                            ScrollArea::vertical().id_salt(("settings-modal-scroll", self.tab as u8)).show(ui, |ui| {
                                ui.set_width(body_rect.width());
                                ui.spacing_mut().item_spacing.y = 14.0;
                                match self.tab {
                                    SettingsTab::General => {
                                        settings_group(ui, dark, |ui| {
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "theme-mode",
                                                "外观",
                                                None,
                                                settings.theme,
                                                &[
                                                    (ThemeMode::System, "跟随系统"),
                                                    (ThemeMode::Light, "浅色"),
                                                    (ThemeMode::Dark, "深色"),
                                                ],
                                                true,
                                                dark,
                                            ) {
                                                settings.theme = v;
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            ui.horizontal(|ui| {
                                                ui.label("全局界面字体");
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if let Some(value) = crate::fonts::picker(ui, "ui-font", 184., &settings.ui_font, "", false) {
                                                        settings.ui_font = value;
                                                        changed = true;
                                                    }
                                                });
                                            });
                                            ui.weak("适用于首页、设置、工具栏和侧栏等界面。");
                                            #[cfg(windows)]
                                            {
                                                group_sep(ui, dark);
                                                changed |= row_toggle(
                                                    ui,
                                                    "隐藏 Windows 标题栏",
                                                    Some("将窗口按钮放在工具栏中，拖动空白处移动窗口"),
                                                    &mut settings.hide_windows_title_bar,
                                                    true,
                                                    dark,
                                                );
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "显示首页导图预览",
                                                Some("在资料库卡片中渲染导图缩略图"),
                                                &mut settings.show_previews,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "在新标签页中打开导图",
                                                None,
                                                &mut settings.open_in_new_tab,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                        });
                                        settings_group(ui, dark, |ui| {
                                            if row_toggle(
                                                ui,
                                                "定时自动保存与异常恢复",
                                                Some("崩溃或强制退出后下次启动可恢复快照"),
                                                &mut settings.auto_save,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "autosave-secs",
                                                "自动保存间隔",
                                                None,
                                                settings.auto_save_secs,
                                                &[(15, "15 秒"), (30, "30 秒"), (60, "60 秒"), (120, "120 秒")],
                                                settings.auto_save,
                                                dark,
                                            ) {
                                                settings.auto_save_secs = v;
                                                changed = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            if ui.button("恢复默认设置").clicked() {
                                                *settings = AppSettings::default();
                                                changed = true;
                                            }
                                            let eff = if dark { "深色" } else { "浅色" };
                                            let sys = if system_dark { "深色" } else { "浅色" };
                                            ui.label(RichText::new(format!("当前：{eff}（系统：{sys}）")).size(12.0).color(muted));
                                            if let Some(msg) = warning {
                                                ui.label(RichText::new(msg).size(12.0).color(muted));
                                            }
                                        });
                                    }
                                    SettingsTab::Editor => {
                                        settings_group(ui, dark, |ui| {
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "wheel-behavior",
                                                "滚轮行为",
                                                Some("触控板双指捏合始终支持缩放"),
                                                settings.wheel_behavior,
                                                &[
                                                    (WheelBehavior::Pan, WheelBehavior::Pan.label()),
                                                    (WheelBehavior::Zoom, WheelBehavior::Zoom.label()),
                                                ],
                                                true,
                                                dark,
                                            ) {
                                                settings.wheel_behavior = v;
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            ui.allocate_ui_with_layout(vec2(ui.available_width(), 48.0), Layout::left_to_right(Align::Center), |ui| {
                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    ui.label(RichText::new("滚轮灵敏度").size(13.5).color(ink));
                                                    ui.label(RichText::new("1–20×，含 Shift + 滚轮横向滚动").size(11.5).color(muted));
                                                });
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    changed |= ui.add(
                                                        Slider::new(&mut settings.wheel_sensitivity, WHEEL_SENSITIVITY)
                                                            .max_decimals(2).suffix("×")
                                                    ).changed();
                                                });
                                            });
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "显示画布导航预览",
                                                Some("在画布左下角常显全局预览，可点击或拖动定位"),
                                                &mut settings.show_canvas_navigator,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "显示悬浮大纲",
                                                Some("悬停左上角短横线展开大纲，可固定并跟随选中主题"),
                                                &mut settings.show_floating_outline,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "显示主题快捷「＋」按钮",
                                                Some("选中主题时在边缘显示子主题与同级添加按钮"),
                                                &mut settings.show_quick_add,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "新建节点后自动进入编辑",
                                                Some("创建子主题或同级主题后立即编辑标题"),
                                                &mut settings.edit_new_topic,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                        });
                                        settings_group(ui, dark, |ui| {
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "default-layout",
                                                "新建导图默认结构",
                                                None,
                                                settings.default_layout,
                                                &[
                                                    (0, "思维导图"),
                                                    (1, "逻辑图"),
                                                    (3, "组织结构图"),
                                                    (5, "树形图"),
                                                    (6, "时间轴"),
                                                    (7, "鱼骨图"),
                                                ],
                                                true,
                                                dark,
                                            ) {
                                                settings.default_layout = v;
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "default-palette",
                                                "新建导图默认配色",
                                                None,
                                                settings.default_palette,
                                                &(0..crate::palettes::COUNT)
                                                    .map(|k| (k, crate::palettes::name(k)))
                                                    .collect::<Vec<_>>(),
                                                true,
                                                dark,
                                            ) {
                                                settings.default_palette = v;
                                                changed = true;
                                            }
                                        });
                                    }
                                    SettingsTab::Calendar => {
                                        settings_group(ui, dark, |ui| {
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "week-start",
                                                "一周开始于",
                                                Some("应用于任务侧栏的日历选择器"),
                                                settings.week_start,
                                                &[
                                                    (WeekStart::Monday, WeekStart::Monday.label()),
                                                    (WeekStart::Sunday, WeekStart::Sunday.label()),
                                                ],
                                                true,
                                                dark,
                                            ) {
                                                settings.week_start = v;
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "date-format",
                                                "日期显示格式",
                                                None,
                                                settings.date_format,
                                                &[
                                                    (DateFormat::Iso, DateFormat::Iso.label()),
                                                    (DateFormat::Slash, DateFormat::Slash.label()),
                                                    (DateFormat::Chinese, DateFormat::Chinese.label()),
                                                ],
                                                true,
                                                dark,
                                            ) {
                                                settings.date_format = v;
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "default-task-days",
                                                "新建任务默认工期",
                                                None,
                                                settings.default_task_days,
                                                &[(1, "1 天"), (2, "2 天"), (3, "3 天"), (5, "5 天"), (7, "7 天")],
                                                true,
                                                dark,
                                            ) {
                                                settings.default_task_days = v;
                                                changed = true;
                                            }
                                        });
                                    }
                                    SettingsTab::Export => {
                                        settings_group(ui, dark, |ui| {
                                            let scale_idx = (settings.export_scale.round() as u8).clamp(1, 3);
                                            if let Some(v) = row_dropdown(
                                                ui,
                                                "export-scale",
                                                "默认 PNG 导出倍率",
                                                None,
                                                scale_idx,
                                                &[(1, "1x 标准"), (2, "2x 高清"), (3, "3x 超清")],
                                                true,
                                                dark,
                                            ) {
                                                settings.export_scale = f32::from(v);
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "PNG 导出使用透明背景",
                                                Some("去除导图画布底色，便于插入 PPT 与文档"),
                                                &mut settings.export_transparent_bg,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "导出时自动展开折叠分支",
                                                Some("导出 PNG、SVG、PDF 时自动展开已收起的主题"),
                                                &mut settings.export_expand_folded,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                            group_sep(ui, dark);
                                            if row_toggle(
                                                ui,
                                                "保存时自动生成缩略图",
                                                Some("写入 .xmind 文件供资料库与访达预览"),
                                                &mut settings.save_thumbnail,
                                                true,
                                                dark,
                                            ) {
                                                changed = true;
                                            }
                                        });
                                    }
                                    SettingsTab::Shortcuts => {
                                        changed |= self.shortcuts.rows(ui, &mut settings.shortcuts);
                                    }
                                }
                            });
                        });
                    });
            });

        if close_clicked || (!response.any_popup_open && response.backdrop_response.clicked()) {
            self.close(ctx);
        }
        changed
    }
}

fn settings_group(ui: &mut Ui, dark: bool, body: impl FnOnce(&mut Ui)) {
    let bg = if dark { Color32::from_rgb(44, 48, 58) } else { Color32::from_rgb(245, 246, 248) };
    let border = if dark { Color32::from_rgb(58, 63, 75) } else { Color32::from_rgb(234, 237, 242) };
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(14, 4))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(160.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            body(ui);
        });
}

fn group_sep(ui: &mut Ui, dark: bool) {
    let col = if dark { Color32::from_rgb(58, 63, 75) } else { Color32::from_rgb(230, 233, 238) };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, col));
}

fn toggle_switch(ui: &mut Ui, value: &mut bool, enabled: bool, dark: bool) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(38.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let clicked = enabled && res.clicked();
    if clicked {
        *value = !*value;
    }
    let track = if !enabled {
        if dark { Color32::from_rgb(52, 56, 66) } else { Color32::from_rgb(225, 228, 234) }
    } else if *value {
        if dark { Color32::from_rgb(235, 94, 102) } else { Color32::from_rgb(217, 70, 78) }
    } else if dark {
        Color32::from_rgb(72, 77, 90)
    } else {
        Color32::from_rgb(212, 216, 224)
    };
    ui.painter().rect_filled(r, 11.0, track);
    let knob_x = if *value { r.right() - 11.0 } else { r.left() + 11.0 };
    let knob_c = pos2(knob_x, r.center().y);
    ui.painter().circle_filled(knob_c + vec2(0.0, 0.8), 8.5, Color32::from_black_alpha(32));
    ui.painter().circle_filled(knob_c, 8.5, Color32::WHITE);
    if enabled {
        res.on_hover_cursor(CursorIcon::PointingHand);
    }
    clicked
}

fn row_toggle(ui: &mut Ui, title: &str, subtitle: Option<&str>, value: &mut bool, enabled: bool, dark: bool) -> bool {
    let h = if subtitle.is_some() { 54.0 } else { 44.0 };
    let mut toggled = false;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), h), Layout::left_to_right(Align::Center), |ui| {
        let ink = if !enabled {
            if dark { Color32::from_rgb(112, 118, 132) } else { Color32::from_rgb(168, 174, 184) }
        } else if dark {
            Color32::from_rgb(242, 245, 250)
        } else {
            Color32::from_rgb(30, 34, 42)
        };
        let muted = if dark { Color32::from_rgb(160, 168, 182) } else { Color32::from_rgb(118, 124, 136) };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(if subtitle.is_some() { 8.0 } else { 13.0 });
            ui.label(RichText::new(title).size(13.5).color(ink));
            if let Some(sub) = subtitle {
                ui.label(RichText::new(sub).size(11.5).color(muted));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle_switch(ui, value, enabled, dark) {
                toggled = true;
            }
        });
    });
    toggled
}

fn row_dropdown<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    subtitle: Option<&str>,
    current: T,
    options: &[(T, &str)],
    enabled: bool,
    dark: bool,
) -> Option<T> {
    let h = if subtitle.is_some() { 54.0 } else { 44.0 };
    let mut picked = None;
    let current_label = options
        .iter()
        .find(|(v, _)| *v == current)
        .map_or("", |(_, l)| *l);

    ui.allocate_ui_with_layout(vec2(ui.available_width(), h), Layout::left_to_right(Align::Center), |ui| {
        let ink = if !enabled {
            if dark { Color32::from_rgb(112, 118, 132) } else { Color32::from_rgb(168, 174, 184) }
        } else if dark {
            Color32::from_rgb(242, 245, 250)
        } else {
            Color32::from_rgb(30, 34, 42)
        };
        let muted = if dark { Color32::from_rgb(160, 168, 182) } else { Color32::from_rgb(118, 124, 136) };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(if subtitle.is_some() { 8.0 } else { 13.0 });
            ui.label(RichText::new(title).size(13.5).color(ink));
            if let Some(sub) = subtitle {
                ui.label(RichText::new(sub).size(11.5).color(muted));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text_g = ui.painter().layout_no_wrap(format!("{current_label}  ⌄"), FontId::proportional(13.0), if enabled { muted } else { ink });
            let btn_size = vec2(text_g.size().x + 16.0, 28.0);
            let (r, res) = ui.allocate_exact_size(btn_size, if enabled { Sense::click() } else { Sense::hover() });
            if enabled && res.hovered() {
                ui.painter().rect_filled(r, 7.0, if dark { Color32::from_rgb(56, 61, 74) } else { Color32::from_rgb(232, 236, 242) });
            }
            ui.painter().galley(pos2(r.left() + 8.0, r.center().y - text_g.size().y * 0.5), text_g, muted);
            if enabled {
                let res = res.on_hover_cursor(CursorIcon::PointingHand);
                let pop_id = ui.id().with(("settings-dd", id_salt));
                if res.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(pop_id));
                }
                egui::popup::popup_above_or_below_widget(
                    ui,
                    pop_id,
                    &res,
                    AboveOrBelow::Below,
                    egui::popup::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                        ui.set_min_width(136.0);
                        ScrollArea::vertical().max_height(210.).show(ui, |ui| {
                            for (val, label) in options {
                                if crate::interface::menu_check(ui, label, *val == current).clicked() {
                                    picked = Some(*val);
                                }
                            }
                        });
                    },
                );
            }
        });
    });
    picked
}

#[cfg(all(target_os = "macos", not(test)))]
fn macos_system_dark() -> bool {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    static CACHE: OnceLock<Mutex<(Instant, bool)>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| {
        let dark = query_macos_dark();
        Mutex::new((Instant::now(), dark))
    });
    if let Ok(mut guard) = lock.lock() {
        if guard.0.elapsed() >= Duration::from_secs(3) {
            guard.1 = query_macos_dark();
            guard.0 = Instant::now();
        }
        return guard.1;
    }
    false
}

#[cfg(all(target_os = "macos", not(test)))]
fn query_macos_dark() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .ok()
        .is_some_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("Dark")
        })
}

#[cfg(any(not(target_os = "macos"), test))]
fn macos_system_dark() -> bool {
    false
}

pub fn resolve_dark(mode: ThemeMode, ctx: &egui::Context) -> bool {
    match mode {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => {
            if let Some(theme) = ctx.system_theme() {
                theme == egui::Theme::Dark
            } else {
                macos_system_dark()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_json_round_trip_and_legacy_migration() {
        let legacy = json!({ "showPreviews": false });
        let migrated = AppSettings::from_json(&legacy);
        assert!(!migrated.show_previews);
        assert_eq!(migrated.theme, ThemeMode::System);
        assert_eq!(migrated.wheel_behavior, WheelBehavior::Pan);
        assert!((migrated.wheel_sensitivity - 1.0).abs() < f32::EPSILON);
        assert!(migrated.show_canvas_navigator);
        assert!(migrated.show_floating_outline);
        assert!(AppSettings::from_json(&json!({"showCanvasNavigator": false})).show_floating_outline);
        assert!(migrated.show_quick_add);
        assert!(migrated.hide_windows_title_bar);
        assert!(!migrated.edit_new_topic);
        assert!(migrated.save_thumbnail);
        assert!(migrated.export_expand_folded);

        let custom = AppSettings {
            shortcuts: Bindings::default(),
            ui_font: "Georgia".into(),
            theme: ThemeMode::Dark,
            show_previews: false,
            auto_save: false,
            auto_save_secs: 60,
            open_in_new_tab: false,
            hide_windows_title_bar: false,
            wheel_behavior: WheelBehavior::Zoom,
            wheel_sensitivity: 2.5,
            show_canvas_navigator: false,
            show_floating_outline: false,
            show_quick_add: false,
            edit_new_topic: true,
            default_layout: 6,
            default_palette: 2,
            week_start: WeekStart::Sunday,
            date_format: DateFormat::Slash,
            default_task_days: 5,
            export_scale: 3.0,
            export_transparent_bg: true,
            export_expand_folded: false,
            save_thumbnail: false,
        };
        let wrapped = json!({ "settings": custom.to_json() });
        assert_eq!(AppSettings::from_json(&wrapped), custom);
        for (saved, expected) in [(0.25, 1.), (1., 1.), (9.5, 9.5), (20., 20.), (21., 20.)] {
            let value = json!({"settings": {"wheelSensitivity": saved}});
            let loaded = AppSettings::from_json(&value);
            assert_eq!(loaded.wheel_sensitivity, expected);
            assert_eq!(loaded.to_json()["wheelSensitivity"], json!(expected));
        }
    }

    #[test]
    fn date_format_formats_expected_strings() {
        let d = time::Date::from_calendar_date(2026, time::Month::November, 5).unwrap();
        assert_eq!(DateFormat::Iso.format_date(d), "2026-11-05");
        assert_eq!(DateFormat::Slash.format_date(d), "2026/11/05");
        assert_eq!(DateFormat::Chinese.format_date(d), "11月05日");
    }

    #[test]
    fn settings_remain_interactive_after_backdrop_and_close_button_dismissals() {
        let ctx = Context::default();
        crate::interface::style(&ctx);
        let mut modal = SettingsModal::default();
        let mut settings = AppSettings::default();
        let open_pos = pos2(60., 30.);
        let outside = pos2(60., 340.);
        let frame = |modal: &mut SettingsModal, settings: &mut AppSettings, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 768.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let button = |pos| Rect::from_center_size(pos, vec2(80., 28.));
                    if ui.put(button(open_pos), Button::new("设置")).clicked() {
                        modal.open = true;
                    }
                    assert!(!ui.put(button(outside), Button::new("背景")).clicked(), "click leaked through backdrop");
                });
                modal.show(ctx, settings, false, None);
            })
        };
        let click = |modal: &mut SettingsModal, settings: &mut AppSettings, pos| {
            for pressed in [true, false] {
                frame(modal, settings, vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
                ]);
            }
        };
        for round in 0..3 {
            // Let the closed layer leave egui's hit test before pressing the launcher again.
            frame(&mut modal, &mut settings, vec![]);
            frame(&mut modal, &mut settings, vec![]);
            click(&mut modal, &mut settings, open_pos);
            assert!(modal.open, "opening settings on round {round}");
            frame(&mut modal, &mut settings, vec![]);
            let output = frame(&mut modal, &mut settings, vec![]);
            if round == 0 {
                click(&mut modal, &mut settings, outside);
            } else {
                let target = if round == 1 { SettingsTab::Editor } else { SettingsTab::General };
                let tab = output.shapes.iter().find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.job.text == target.label() => Some(t.pos + t.galley.size() * 0.5),
                    _ => None,
                }).expect("inactive tab in settings rail");
                click(&mut modal, &mut settings, tab);
                assert_eq!(modal.tab, target);
                let output = frame(&mut modal, &mut settings, vec![]);
                if round == 1 {
                    let mut switches = output.shapes.iter().filter_map(|s| match &s.shape {
                        Shape::Rect(r) if (r.rect.size() - vec2(38., 22.)).length() < 0.1 => Some(r.rect.center()),
                        _ => None,
                    });
                    click(&mut modal, &mut settings, switches.next().expect("navigator switch"));
                    assert!(!settings.show_canvas_navigator);
                    assert!(settings.show_floating_outline);
                    click(&mut modal, &mut settings, switches.next().expect("floating outline switch"));
                    assert!(!settings.show_floating_outline);
                    assert!(!settings.show_canvas_navigator);
                }
                let close = output.shapes.iter().find_map(|s| match &s.shape {
                    Shape::Circle(c) if c.radius == 6. => Some(c.center),
                    _ => None,
                }).expect("close button");
                click(&mut modal, &mut settings, close);
            }
            assert!(!modal.open, "closing settings on round {round}");
        }
    }

    #[test]
    fn settings_modal_renders_all_tabs_and_closes_on_escape() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut settings = AppSettings::default();
        let mut modal = SettingsModal { open: true, tab: SettingsTab::General, ..Default::default() };
        for tab in SettingsTab::ALL {
            modal.tab = tab;
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 768.0))),
                ..Default::default()
            }, |ctx| {
                let _ = modal.show(ctx, &mut settings, false, None);
            });
            assert!(modal.open);
        }
        let _ = ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 768.0))),
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        }, |ctx| {
            let _ = modal.show(ctx, &mut settings, false, None);
        });
        assert!(!modal.open);
    }

    #[test]
    fn resolve_dark_respects_explicit_and_system_theme() {
        let ctx = egui::Context::default();
        assert!(!resolve_dark(ThemeMode::Light, &ctx));
        assert!(resolve_dark(ThemeMode::Dark, &ctx));

        let _ = ctx.run(
            egui::RawInput {
                system_theme: Some(egui::Theme::Dark),
                ..Default::default()
            },
            |ctx| {
                assert!(resolve_dark(ThemeMode::System, ctx));
            },
        );
        let _ = ctx.run(
            egui::RawInput {
                system_theme: Some(egui::Theme::Light),
                ..Default::default()
            },
            |ctx| {
                assert!(!resolve_dark(ThemeMode::System, ctx));
            },
        );
    }
}
