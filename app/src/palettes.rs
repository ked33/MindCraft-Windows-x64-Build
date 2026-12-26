//! Workbook palette indices are persistent. Keep the original four first and append only.
use crate::{canvas::PALETTES, document};
use serde_json::{json, Value};

const ORIGINAL: [&str; PALETTES.len()] = ["经典", "柔和", "明快", "石墨"];
// Name, paper, ink, main topic fill, branch colors. First 16 from ramo's
// crates/session/src/commands/palette.rs, followed by three editor palettes.
#[rustfmt::skip]
const SCHEMES: &[(&str, &str, &str, &str, &str)] = &[
    ("海湾", "#f0f5fa", "#1a2a3a", "#cce6fa", "#2277ac #138687 #5765ad #b16636"),
    ("松雾", "#f2f7f4", "#1a2e22", "#ccebd7", "#2c8558 #537831 #207779 #97732a"),
    ("陶土", "#faf3ef", "#3a2a1a", "#f6d9c8", "#b54936 #965078 #b57222 #576e86"),
    ("水墨", "#fafaf8", "#26282b", "#e3e4e1", "#5b6066 #8a4b3a #4a6b62 #7a6a3f"),
    ("浆果", "#fdf4f8", "#4a1230", "#f8d3e3", "#b8346e #7d4bb0 #c2552f #2f7f8f"),
    ("柑橘", "#fffaf0", "#4a2a06", "#ffe2b0", "#c2620a #93720a #5a8020 #b5452f"),
    ("晴空", "#f3f9ff", "#0e2c4f", "#cfe4ff", "#1f6fd1 #0f85a0 #6a5fd0 #c0567a"),
    ("兰紫", "#f8f5fd", "#2f1d52", "#e2d6f8", "#7549c4 #b0418f #3d72c4 #a3662a"),
    ("草甸", "#f7faee", "#25340d", "#dcebb8", "#5b8514 #2f8a5a #a0740f #4c78a8"),
    ("港口", "#f2f8f8", "#0f3238", "#c5e6e6", "#12808a #2c69a8 #b0602f #6c7a1f"),
    ("红砖", "#fcf5f3", "#451812", "#f5cec5", "#b83a28 #a8641a #7a4f8f #3f7a6a"),
    ("沙丘", "#fbf8f1", "#3b3020", "#ecdfc4", "#957038 #ad5538 #5f7d4a #5574a0"),
    ("糖果", "#fffafd", "#33204a", "#ffe0ee", "#d0417f #7a5ae0 #0c8896 #b96a08"),
    ("夜航", "#161b26", "#dfe8f7", "#2b3850", "#6fa8ff #5fd0b5 #ffb56b #e58ad0"),
    ("林夜", "#141d19", "#dff0e6", "#28402f", "#7cd39a #d9c65c #6fc3d8 #f09a7a"),
    ("余烬", "#1f1714", "#f7e6dc", "#47291f", "#ff9166 #ffc65c #e57fa0 #8fc0e0"),
    ("Nord", "#2E3440", "#ECEFF4", "#434C5E", "#88C0D0 #A3BE8C #EBCB8B #B48EAD"),
    ("One Dark", "#282C34", "#ABB2BF", "#353B45", "#61AFEF #98C379 #E5C07B #E06C75"),
    ("One Dark Pro", "#282C34", "#D7DAE0", "#3E4451", "#C678DD #56B6C2 #D19A66 #E06C75"),
];

pub const COUNT: usize = ORIGINAL.len() + SCHEMES.len();

pub fn name(index: usize) -> &'static str {
    if index < ORIGINAL.len() {
        ORIGINAL[index]
    } else {
        SCHEMES[index - ORIGINAL.len()].0
    }
}

pub fn lines(index: usize) -> String {
    if let Some(colors) = PALETTES.get(index) {
        colors.map(|n| format!("#{n:06X}")).join(" ")
    } else {
        SCHEMES[index - ORIGINAL.len()].4.to_owned()
    }
}

pub fn index(sheet: &Value) -> Option<usize> {
    usize::try_from(sheet["branchbookPalette"].as_u64()?)
        .ok()
        .filter(|&i| i < COUNT)
}

pub fn full(index: usize) -> bool {
    (ORIGINAL.len()..COUNT).contains(&index)
}

fn colors(index: usize) -> [(&'static str, &'static str, &'static str); 7] {
    let (_, paper, ink, main, _) = SCHEMES[index - ORIGINAL.len()];
    let on_ink = if dark(eframe::egui::Color32::from_hex(paper).unwrap()) {
        paper
    } else {
        "#FFFFFF"
    };
    [
        ("map", "svg:fill", paper),
        ("centralTopic", "svg:fill", ink),
        ("centralTopic", "fo:color", on_ink),
        ("centralTopic", "line-color", ink),
        ("mainTopic", "svg:fill", main),
        ("mainTopic", "fo:color", ink),
        ("subTopic", "fo:color", ink),
    ]
}

pub fn dark(c: eframe::egui::Color32) -> bool {
    0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * (c.b() as f32) < 96.0
}

fn writable(v: &Value) -> bool {
    (v.is_null() || v.is_object()) && (v["properties"].is_null() || v["properties"].is_object())
}

// Stage just the affected styles. A malformed imported theme must not leave a
// half-applied palette or create a spurious undo entry.
pub fn prepare(sheet: &Value, choice: Option<usize>, lines: &str) -> Option<(Value, Value)> {
    let old = index(sheet);
    let mut theme = sheet["theme"].clone();
    let mut style = sheet["style"].clone();
    if !writable(&style) || choice.is_some_and(|i| i >= COUNT) {
        return None;
    }
    if let Some(i) = choice.filter(|&i| full(i)) {
        if !theme.is_null() && !theme.is_object() {
            return None;
        }
        for (role, key, value) in colors(i) {
            if !writable(&theme[role]) {
                return None;
            }
            theme[role]["properties"][key] = json!(value);
            if role == "map" && !style["properties"][key].is_null() {
                style["properties"][key] = json!(value);
            }
        }
    } else if let Some(i) = old.filter(|&i| full(i)) {
        // Going back to branch-only schemes, retain any subsequent manual edits.
        for (role, key, value) in colors(i) {
            if let Some(props) = theme
                .get_mut(role)
                .and_then(|v| v.get_mut("properties"))
                .and_then(Value::as_object_mut)
            {
                if props.get(key).and_then(Value::as_str) == Some(value) {
                    props.remove(key);
                }
            }
            if role == "map" && style["properties"][key] == value {
                style["properties"].as_object_mut()?.remove(key);
            }
        }
    }
    if style["id"].is_null() {
        style["id"] = document::topic("")["id"].clone();
    }
    let lines = if lines.is_empty() { "none" } else { lines };
    for key in ["multi-line-colors", "color-list"] {
        style["properties"][key] = json!(lines);
    }
    if sheet["style"] == style && sheet["theme"] == theme && old == choice {
        return None;
    }
    Some((style, theme))
}

pub fn apply(sheet: &mut Value, choice: Option<usize>, (style, theme): (Value, Value)) {
    sheet["style"] = style;
    if !theme.is_null() {
        sheet["theme"] = theme;
    }
    if let Some(i) = choice {
        sheet["branchbookPalette"] = json!(i);
    } else if let Some(obj) = sheet.as_object_mut() {
        obj.remove("branchbookPalette");
    }
}
