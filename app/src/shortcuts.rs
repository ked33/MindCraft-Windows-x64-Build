//! The catalog owns defaults, labels, scopes and stable settings keys. Only
//! overrides travel to config/settings.json. Each egui context gets its own snapshot.
use eframe::egui::{self, Context, Event, Key, Modifiers};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Arc};

const CMD: u8 = 1;
const ALT: u8 = 2;
const SHIFT: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    key: Key,
    flags: u8,
}

impl Chord {
    pub fn new(key: Key, m: Modifiers) -> Self {
        let flags = u8::from(m.command || (m.ctrl && !cfg!(target_os = "macos"))) * CMD
            | u8::from(m.alt) * ALT
            | u8::from(m.shift) * SHIFT;
        let key = match key {
            Key::OpenCurlyBracket if m.shift => Key::OpenBracket,
            Key::CloseCurlyBracket if m.shift => Key::CloseBracket,
            Key::Plus => Key::Equals,
            Key::Questionmark if m.shift => Key::Slash,
            _ => key,
        };
        Self { key, flags }
    }

    fn display(self) -> String {
        let mut parts = Vec::new();
        if self.flags & CMD != 0 {
            parts.push(if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            });
        }
        if self.flags & ALT != 0 {
            parts.push(if cfg!(target_os = "macos") {
                "Option"
            } else {
                "Alt"
            });
        }
        if self.flags & SHIFT != 0 {
            parts.push("Shift");
        }
        parts.push(match self.key {
            Key::ArrowUp => "↑",
            Key::ArrowDown => "↓",
            Key::ArrowLeft => "←",
            Key::ArrowRight => "→",
            Key::Escape => "Esc",
            k => k.symbol_or_name(),
        });
        parts.join("+")
    }

    fn reserved(self) -> bool {
        // egui-winit emits clipboard events instead of keys for these chords.
        matches!(self.key, Key::Escape | Key::Copy | Key::Cut | Key::Paste)
            || self.flags & CMD != 0 && matches!(self.key, Key::C | Key::V | Key::X)
            || cfg!(windows)
                && ((self.key == Key::Insert && self.flags & (CMD | SHIFT) != 0)
                    || (self.key == Key::Delete && self.flags & SHIFT != 0)
                    || (self.key == Key::F4 && self.flags & ALT != 0))
    }

    pub fn safe_in_input(self) -> bool {
        self.flags & (CMD | ALT) != 0
            || self
                .key
                .name()
                .strip_prefix('F')
                .is_some_and(|s| s.parse::<u8>().is_ok())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    App,
    Canvas,
    Title,
    Pitch,
}

impl Scope {
    fn overlaps(self, other: Self) -> bool {
        self == other
            || (self != Self::Pitch
                && other != Self::Pitch
                && (self == Self::App || other == Self::App))
    }
}

macro_rules! catalog {
    ($($scope:ident $group:literal { $($cmd:ident $label:literal [$($key:ident $( : $flags:expr )?),*] ),* $(,)? })*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Command { $($($cmd,)*)* }
        impl Command {
            pub const ALL: &'static [Self] = &[$($(Self::$cmd,)*)*];
            fn id(self) -> &'static str { match self { $($(Self::$cmd => stringify!($cmd),)*)* } }
            pub fn label(self) -> &'static str { match self { $($(Self::$cmd => $label,)*)* } }
            pub fn group(self) -> &'static str { match self { $($(Self::$cmd => $group,)*)* } }
            fn scope(self) -> Scope { match self { $($(Self::$cmd => Scope::$scope,)*)* } }
            fn defaults(self) -> &'static [Chord] {
                match self { $($(Self::$cmd => &[$(Chord { key: Key::$key, flags: 0 $(| $flags)? }),*],)*)* }
            }
        }
    }
}

catalog! {
    App "文件与窗口" {
        New "新建导图" [N:CMD], Open "打开文件" [O:CMD],
        Save "保存导图" [S:CMD], SaveAs "另存为" [S:CMD|SHIFT],
        Search "查找与替换 / 首页搜索" [F:CMD], Settings "偏好设置" [Comma:CMD],
        NewTab "新建标签页" [T:CMD], Close "关闭标签页 / 设置" [W:CMD],
    }
    Canvas "主题编辑" {
        Undo "撤销" [Z:CMD], Redo "重做" [Z:CMD|SHIFT],
        Child "添加子主题" [Tab, Insert], Sibling "添加同级主题" [Enter],
        Before "在前面添加同级主题" [Enter:SHIFT], Parent "插入父主题" [Enter:CMD],
        Edit "编辑主题标题" [Space, F2], Delete "删除选中主题" [Delete, Backspace],
        Copy "复制主题" [C:CMD], Cut "剪切主题" [X:CMD], Paste "粘贴主题" [V:CMD],
    }
    Title "编辑标题时" {
        CommitTitle "提交标题" [Enter, Tab], NewLine "标题内换行" [Enter:SHIFT],
    }
    Canvas "格式与样式" {
        Bold "粗体" [B:CMD], Italic "斜体" [I:CMD], Underline "下划线" [U:CMD],
        Bigger "增大字号" [Period:CMD|SHIFT], Smaller "减小字号" [Comma:CMD|SHIFT],
        CopyStyle "复制样式" [C:CMD|ALT], PasteStyle "粘贴样式" [V:CMD|ALT],
        ResetStyle "重置样式" [Num0:CMD|ALT],
    }
    Canvas "画布与视图" {
        PrevSheet "上一张画布" [OpenBracket:CMD|SHIFT], NextSheet "下一张画布" [CloseBracket:CMD|SHIFT],
        AddSheet "新建画布" [], ZoomIn "放大" [Equals:CMD, Equals:CMD|SHIFT],
        ZoomOut "缩小" [Minus:CMD], ActualSize "缩放至 100%" [Num0:CMD], Fit "适应画布" [],
        Fold "折叠 / 展开分支" [Slash:CMD], FoldAll "递归折叠 / 展开" [Slash:CMD|ALT],
        FocusBranch "进入 / 退出分支聚焦" [Semicolon:CMD],
        Map "导图" [], Outline "大纲" [], Gantt "甘特图" [], Focus "专注模式" [], Slides "演说预览" [],
    }
    Canvas "主题导航与移动" {
        Up "选择上方主题" [ArrowUp], Down "选择下方主题" [ArrowDown],
        Left "选择左侧主题" [ArrowLeft], Right "选择右侧主题" [ArrowRight],
        ExtendUp "向上扩选" [ArrowUp:SHIFT], ExtendDown "向下扩选" [ArrowDown:SHIFT],
        ExtendLeft "向左扩选" [ArrowLeft:SHIFT], ExtendRight "向右扩选" [ArrowRight:SHIFT],
        MoveUp "上移" [ArrowUp:ALT], MoveDown "下移" [ArrowDown:ALT],
        MoveLeft "左移" [ArrowLeft:ALT], MoveRight "右移" [ArrowRight:ALT],
    }
    Canvas "插入与工具" {
        Floating "自由主题" [], Callout "标注" [], Relation "联系线" [], Summary "概要" [],
        Boundary "外框" [], Zone "专区" [], Label "标签" [], Task "任务" [],
        Image "本地图片" [], Attachment "附件" [], Link "超链接" [], Formula "公式" [], Notes "备注" [],
        Format "格式面板" [], Markers "标记面板" [],
    }
    App "切换标签页" {
        Tab1 "第 1 个标签页" [Num1:CMD], Tab2 "第 2 个标签页" [Num2:CMD],
        Tab3 "第 3 个标签页" [Num3:CMD], Tab4 "第 4 个标签页" [Num4:CMD],
        Tab5 "第 5 个标签页" [Num5:CMD], Tab6 "第 6 个标签页" [Num6:CMD],
        Tab7 "第 7 个标签页" [Num7:CMD], Tab8 "第 8 个标签页" [Num8:CMD], Tab9 "最后一个标签页" [Num9:CMD],
    }
    Canvas "展开层级" {
        Level1 "显示至第 1 层" [Num1:CMD|ALT], Level2 "显示至第 2 层" [Num2:CMD|ALT],
        Level3 "显示至第 3 层" [Num3:CMD|ALT], Level4 "显示至第 4 层" [Num4:CMD|ALT],
        Level5 "显示至第 5 层" [Num5:CMD|ALT], Level6 "显示至第 6 层" [Num6:CMD|ALT],
        Level7 "显示至第 7 层" [Num7:CMD|ALT], Level8 "显示至第 8 层" [Num8:CMD|ALT],
        Level9 "显示至第 9 层" [Num9:CMD|ALT],
    }
    Pitch "全屏演说" {
        Next "下一步" [Space, ArrowRight, ArrowDown, PageDown, Enter],
        Previous "上一步" [ArrowLeft, ArrowUp, PageUp, Backspace],
        First "第一张" [Home], Last "最后一张" [End], ShowNotes "演说者备注" [N],
        Fullscreen "切换全屏" [F], Help "快捷键提示" [H, Questionmark, Slash:SHIFT],
    }
}

impl Command {
    pub const TABS: [Self; 9] = [
        Self::Tab1,
        Self::Tab2,
        Self::Tab3,
        Self::Tab4,
        Self::Tab5,
        Self::Tab6,
        Self::Tab7,
        Self::Tab8,
        Self::Tab9,
    ];
    pub fn direction(self) -> Key {
        match self {
            Self::Up | Self::ExtendUp | Self::MoveUp => Key::ArrowUp,
            Self::Down | Self::ExtendDown | Self::MoveDown => Key::ArrowDown,
            Self::Left | Self::ExtendLeft | Self::MoveLeft => Key::ArrowLeft,
            Self::Right | Self::ExtendRight | Self::MoveRight => Key::ArrowRight,
            _ => unreachable!(),
        }
    }
}

// An absent override inherits every default alias. An empty list unbinds the
// command. Arc makes the per-frame snapshot cheap even with many overrides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bindings(Arc<BTreeMap<Command, Vec<Chord>>>);

impl Bindings {
    pub fn install(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("shortcuts"), self.clone()));
    }
    pub fn current(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(egui::Id::new("shortcuts")))
            .unwrap_or_default()
    }
    fn keys(&self, cmd: Command) -> &[Chord] {
        self.0.get(&cmd).map_or(cmd.defaults(), Vec::as_slice)
    }
    pub fn hint(&self, cmd: Command) -> Option<String> {
        self.keys(cmd).first().map(|c| c.display())
    }
    pub fn tip(&self, cmd: Command, label: &str) -> String {
        self.hint(cmd)
            .map_or_else(|| label.to_string(), |h| format!("{label} ({h})"))
    }
    pub fn resolve(&self, scope: Scope, chord: Chord) -> Option<Command> {
        Command::ALL
            .iter()
            .copied()
            .find(|&c| c.scope().overlaps(scope) && self.keys(c).contains(&chord))
    }
    pub fn take(&self, ctx: &Context, cmd: Command) -> bool {
        let busy = ctx.wants_keyboard_input();
        ctx.input_mut(|i| {
            let mut hit = false;
            let mut text = false;
            i.events.retain(|e| {
                if std::mem::take(&mut text) && matches!(e, Event::Text(_)) {
                    return false;
                }
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } = e
                {
                    let chord = Chord::new(*key, *modifiers);
                    if (!busy || chord.safe_in_input() || cmd.scope() == Scope::Pitch)
                        && self.keys(cmd).contains(&chord)
                    {
                        hit |= !*repeat || cmd.scope() == Scope::Pitch;
                        text = !modifiers.command;
                        return false;
                    }
                }
                true
            });
            hit
        })
    }
    fn conflict(&self, cmd: Command, keys: &[Chord]) -> Option<Command> {
        Command::ALL.iter().copied().find(|&other| {
            other != cmd
                && cmd.scope().overlaps(other.scope())
                && keys.iter().any(|key| self.keys(other).contains(key))
        })
    }
    fn set(&mut self, cmd: Command, keys: &[Chord]) -> Result<(), String> {
        if keys.iter().any(|key| {
            !cmd.defaults().contains(key)
                && (key.reserved() || (cmd.scope() == Scope::Title && !key.safe_in_input()))
        }) {
            return Err("该按键已保留，请换用功能键或其他组合键".into());
        }
        if let Some(other) = self.conflict(cmd, keys) {
            return Err(format!("已用于「{}」，请先清除该绑定", other.label()));
        }
        let map = Arc::make_mut(&mut self.0);
        if keys == cmd.defaults() {
            map.remove(&cmd);
        } else {
            map.insert(cmd, keys.to_vec());
        }
        Ok(())
    }
    pub fn to_json(&self) -> Value {
        let mut out = json!({});
        for (cmd, keys) in self.0.iter() {
            out[cmd.id()] = keys.first().map_or(
                Value::Null,
                |k| json!({"key":k.key.name(), "modifiers":k.flags}),
            );
        }
        out
    }
    pub fn from_json(value: &Value) -> Self {
        let mut map = BTreeMap::new();
        for &cmd in Command::ALL {
            let Some(raw) = value.get(cmd.id()) else {
                continue;
            };
            if raw.is_null() {
                map.insert(cmd, vec![]);
                continue;
            }
            let Some(key) = raw["key"].as_str().and_then(Key::from_name) else {
                continue;
            };
            let Some(flags) = raw["modifiers"].as_u64().filter(|&n| n < 8) else {
                continue;
            };
            let chord = Chord {
                key,
                flags: flags as u8,
            };
            if cmd.defaults().contains(&chord)
                || (!chord.reserved() && (cmd.scope() != Scope::Title || chord.safe_in_input()))
            {
                map.insert(cmd, vec![chord]);
            }
        }
        // Validate the final mapping, so swaps survive regardless of JSON order.
        let mut bindings = Self(Arc::new(map));
        loop {
            let conflict = bindings
                .0
                .keys()
                .copied()
                .find(|&cmd| bindings.conflict(cmd, bindings.keys(cmd)).is_some());
            let Some(cmd) = conflict else { break };
            Arc::make_mut(&mut bindings.0).remove(&cmd);
        }
        bindings
    }
}

#[derive(Default)]
pub struct ShortcutEditor {
    recording: Option<Command>,
    filter: String,
    message: String,
    confirm_reset: bool,
}

impl ShortcutEditor {
    pub fn capturing(&self) -> bool {
        self.recording.is_some()
    }

    pub fn capture(&mut self, ctx: &Context, bindings: &mut Bindings) -> bool {
        let Some(cmd) = self.recording else {
            return false;
        };
        let mut pressed = None;
        ctx.input_mut(|i| {
            // Keep mouse clicks so the user can cancel or select a different row.
            i.events.retain(|event| {
                match event {
                    Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        repeat: false,
                        ..
                    } => {
                        pressed.get_or_insert(Chord::new(*key, *modifiers));
                    }
                    Event::Copy | Event::Cut | Event::Paste(_) => {
                        self.message = "剪贴板组合键由系统处理，请换一个按键".into();
                    }
                    _ => {}
                }
                !keyboard_event(event)
            });
        });
        if let Some(chord) = pressed {
            if chord.key == Key::Escape {
                self.cancel();
            } else {
                return self.update(bindings, cmd, &[chord]);
            }
        }
        false
    }

    fn update(&mut self, bindings: &mut Bindings, cmd: Command, keys: &[Chord]) -> bool {
        match bindings.set(cmd, keys) {
            Ok(()) => {
                self.cancel();
                true
            }
            Err(reason) => {
                self.message = reason;
                false
            }
        }
    }

    pub fn cancel(&mut self) {
        self.recording = None;
        self.message.clear();
        self.confirm_reset = false;
    }

    pub fn header(&mut self, ui: &mut egui::Ui, bindings: &mut Bindings) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 112.).max(100.);
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("搜索命令或快捷键")
                    .desired_width(w),
            );
            if search.gained_focus() {
                self.cancel();
            }
            if ui
                .add_enabled(
                    !bindings.0.is_empty(),
                    egui::Button::new(if self.confirm_reset {
                        "确认全部恢复"
                    } else {
                        "全部恢复默认"
                    }),
                )
                .clicked()
            {
                if self.confirm_reset {
                    *bindings = Bindings::default();
                    self.cancel();
                    changed = true;
                } else {
                    self.cancel();
                    self.confirm_reset = true;
                }
            }
        });
        if !self.message.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.message);
        } else if let Some(cmd) = self.recording {
            ui.label(format!("「{}」请按新组合键，Esc 取消", cmd.label()));
        } else {
            ui.weak("点击键位后按下新组合键。Esc 取消录入、退出编辑或演说。");
        }
        changed
    }

    pub fn rows(&mut self, ui: &mut egui::Ui, bindings: &mut Bindings) -> bool {
        let filter = self.filter.trim().to_lowercase();
        let mut changed = false;
        let mut group = "";
        ui.spacing_mut().item_spacing.y = 5.;
        for &cmd in Command::ALL {
            let keys = bindings.keys(cmd);
            let all = keys
                .iter()
                .map(|c| c.display())
                .collect::<Vec<_>>()
                .join(" / ");
            if !filter.is_empty()
                && !format!("{} {} {} {}", cmd.group(), cmd.label(), cmd.id(), all)
                    .to_lowercase()
                    .contains(&filter)
            {
                continue;
            }
            if group != cmd.group() {
                group = cmd.group();
                ui.add_space(5.);
                ui.strong(group);
                ui.separator();
            }
            let recording = self.recording == Some(cmd);
            let modified = bindings.0.contains_key(&cmd);
            let bound = !keys.is_empty();
            let caption = if recording {
                "按键中…".to_owned()
            } else if !bound {
                "未设置".to_owned()
            } else if keys.len() > 2 {
                format!("{} 等 {} 个", keys[0].display(), keys.len())
            } else {
                all.clone()
            };
            ui.push_id(cmd.id(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.label(egui::RichText::new(cmd.label()).size(13.));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(modified, egui::Button::new("恢复").small())
                            .on_hover_text("恢复默认键位")
                            .clicked()
                        {
                            changed |= self.update(bindings, cmd, cmd.defaults());
                        }
                        if ui
                            .add_enabled(bound, egui::Button::new("清除").small())
                            .clicked()
                        {
                            changed |= self.update(bindings, cmd, &[]);
                        }
                        let width = ui.available_width().min(162.);
                        let mut response = ui.add_sized(
                            [width, 26.],
                            egui::Button::new(egui::RichText::new(caption).size(12.))
                                .selected(recording),
                        );
                        if bound {
                            response = response.on_hover_text(all);
                        }
                        if response.clicked() {
                            self.cancel();
                            response.surrender_focus();
                            if !recording {
                                self.recording = Some(cmd);
                            }
                        }
                    });
                });
            });
        }
        if group.is_empty() {
            ui.weak("没有匹配的命令");
        }
        changed
    }
}

pub fn keyboard_event(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::Text(_)
            | Event::Ime(_)
            | Event::Copy
            | Event::Cut
            | Event::Paste(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command as C;

    fn key_event(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            physical_key: None,
            repeat: false,
        }
    }

    #[test]
    fn catalog_has_no_ambiguous_aliases_and_matches_exact_modifiers() {
        let keys = Bindings::default();
        for &cmd in Command::ALL {
            assert_eq!(keys.conflict(cmd, cmd.defaults()), None, "{cmd:?}");
            for chord in cmd.defaults() {
                assert_eq!(Key::from_name(chord.key.name()), Some(chord.key));
            }
        }
        assert_eq!(
            keys.resolve(
                Scope::Canvas,
                Chord::new(Key::Num1, Modifiers::COMMAND | Modifiers::ALT)
            ),
            Some(C::Level1)
        );
        assert_eq!(
            keys.resolve(
                Scope::Canvas,
                Chord::new(Key::Comma, Modifiers::COMMAND | Modifiers::SHIFT)
            ),
            Some(C::Smaller)
        );
        assert_eq!(
            keys.resolve(Scope::Pitch, Chord::new(Key::Space, Modifiers::NONE)),
            Some(C::Next)
        );
    }

    #[test]
    fn overrides_swap_clear_reset_and_reject_conflicts() {
        let mut keys = Bindings::default();
        assert!(keys.set(C::Child, C::Sibling.defaults()).is_err());
        assert!(keys
            .set(C::Child, &[Chord::new(Key::Escape, Modifiers::NONE)])
            .is_err());
        keys.set(C::Sibling, &[]).unwrap();
        keys.set(C::Child, C::Sibling.defaults()).unwrap();
        keys.set(C::Sibling, &[C::Child.defaults()[0]]).unwrap();
        assert_eq!(Bindings::from_json(&keys.to_json()), keys);
        keys.set(C::Sibling, &[]).unwrap();
        assert_eq!(Bindings::from_json(&keys.to_json()), keys);
        keys.set(C::Child, C::Child.defaults()).unwrap();
        keys.set(C::Sibling, C::Sibling.defaults()).unwrap();
        assert_eq!(keys, Bindings::default());
    }

    #[test]
    fn capture_does_not_leak_key_or_text_and_escape_cancels() {
        let ctx = Context::default();
        let mut ui = ShortcutEditor {
            recording: Some(C::Child),
            ..Default::default()
        };
        let mut keys = Bindings::default();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![key_event(Key::J, Modifiers::NONE), Event::Text("j".into())],
                ..Default::default()
            },
            |ctx| {
                assert!(ui.capture(ctx, &mut keys));
                assert!(ctx.input(|i| i.events.is_empty()));
            },
        );
        assert_eq!(keys.hint(C::Child).as_deref(), Some("J"));
        ui.recording = Some(C::Child);
        let _ = ctx.run(
            egui::RawInput {
                events: vec![key_event(Key::Escape, Modifiers::NONE)],
                ..Default::default()
            },
            |ctx| {
                assert!(!ui.capture(ctx, &mut keys));
            },
        );
        assert!(!ui.capturing());
        assert_eq!(keys.hint(C::Child).as_deref(), Some("J"));
    }

    #[test]
    fn editor_uses_recorded_command_and_swallows_its_text() {
        let ctx = Context::default();
        let mut keys = Bindings::default();
        keys.set(C::Child, &[Chord::new(Key::J, Modifiers::NONE)])
            .unwrap();
        keys.install(&ctx);
        let mut ed = crate::editor::Editor::new(None, None);
        let root = ed.selected.clone();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![key_event(Key::Tab, Modifiers::NONE)],
                ..Default::default()
            },
            |ctx| ed.keys(ctx),
        );
        assert_eq!(ed.selected, root);
        let _ = ctx.run(
            egui::RawInput {
                events: vec![key_event(Key::J, Modifiers::NONE), Event::Text("j".into())],
                ..Default::default()
            },
            |ctx| ed.keys(ctx),
        );
        assert_ne!(ed.selected, root);
        assert!(ed.edit.is_none());
        assert!(ed.dirty);
    }
}
