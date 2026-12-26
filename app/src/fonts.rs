use eframe::egui::{self, FontData, FontFamily};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

mod metadata;

pub fn generation(ctx: &egui::Context) -> u64 {
    ctx.data(|d| d.get_temp::<u64>(egui::Id::new("mindcraft-font-gen")).unwrap_or(0))
}

#[derive(Clone, Debug)]
pub struct FontEntry {
    pub label: String,
    pub family: String,
    pub path: PathBuf,
    pub index: u32,
    pub cjk: bool,
    pub group: &'static str,
}

#[derive(Default)]
struct LoadedFont {
    data: Arc<FontData>,
    families: BTreeSet<String>,
}

#[derive(Default)]
struct FontRegistry {
    // A face is identified by its file and collection index. Its tweak is
    // determined by the file below, independently of the selected family.
    loaded: HashMap<(PathBuf, u32), LoadedFont>,
    failed: BTreeSet<(PathBuf, u32)>,
}

fn registry() -> &'static Mutex<FontRegistry> {
    static REG: OnceLock<Mutex<FontRegistry>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(FontRegistry::default()))
}

fn index_dir(dir: &Path, depth: u8, map: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if depth > 0 {
                index_dir(&p, depth - 1, map);
            }
            continue;
        }
        let Some(ext) = p.extension().and_then(|s| s.to_str()) else { continue };
        if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc") {
            continue;
        }
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            map.entry(name.to_ascii_lowercase()).or_insert(p);
        }
    }
}

fn system_font_index() -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let mut dirs = vec![
        PathBuf::from("/System/Library/Fonts"),
        PathBuf::from("/Library/Fonts"),
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(h) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(&h).join("Library/Fonts"));
        dirs.push(PathBuf::from(&h).join(".local/share/fonts"));
        dirs.push(PathBuf::from(h).join(".fonts"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
    }
    if cfg!(windows) {
        dirs.push(PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into())).join("Fonts"));
    }
    for dir in dirs {
        index_dir(&dir, 2, &mut map);
    }
    if let Ok(assets) = std::fs::read_dir("/System/Library/AssetsV2") {
        for entry in assets.flatten() {
            let p = entry.path();
            if p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.starts_with("com_apple_MobileAsset_Font"))
            {
                index_dir(&p, 3, &mut map);
            }
        }
    }
    map
}

fn is_non_text_font(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    lower.contains("lastresort")
        || lower.contains("braille")
        || lower.contains("keyboard")
        || lower.contains("emoji")
        || lower == "symbol"
        || lower == "zapfdingbats"
        || lower.starts_with("stixint")
        || lower.starts_with("stixsiz")
        || lower.starts_with("stixvar")
        || lower.starts_with("stixnonuni")
        || lower.contains("adtnumeric")
        || lower.contains("ornaments")
}

const MAX_FONT_BYTES: u64 = 128 * 1024 * 1024;

pub(crate) fn install_fallbacks(defs: &mut egui::FontDefinitions) {
    for path in [
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "C:/Windows/Fonts/msyh.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            let mut face = FontData::from_owned(bytes);
            if path.ends_with("Hiragino Sans GB.ttc") {
                face.tweak.y_offset_factor = 0.24;
            }
            defs.font_data.insert("cjk".into(), Arc::new(face));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                defs.families.get_mut(&family).unwrap().push("cjk".into());
            }
            break;
        }
    }
    for path in [
        "/System/Library/Fonts/Apple Symbols.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "C:/Windows/Fonts/seguisym.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            defs.font_data.insert("symbols".into(), Arc::new(FontData::from_owned(bytes)));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                defs.families.get_mut(&family).unwrap().push("symbols".into());
            }
            break;
        }
    }
}

// Parse the name table rather than exposing Windows filenames such as msyh.
// ttf-parser is built without its optional std conversion helpers.
fn family_names(face: &ttf_parser::Face<'_>) -> Option<(String, String)> {
    let mut localized = None;
    let mut latin = None;
    let mut fallback = None;
    for record in face.names() {
        if record.name_id != ttf_parser::name_id::FAMILY || !record.is_unicode() {continue;}
        let units: Vec<u16> = record.name.chunks_exact(2).map(|b|u16::from_be_bytes([b[0],b[1]])).collect();
        let Ok(name) = String::from_utf16(&units) else {continue};
        if name.trim().is_empty() || name.starts_with('@') {continue;}
        match record.language_id {
            0x0804 => localized=Some(name),
            0x0404 if localized.is_none() => localized=Some(name),
            0x0409 => latin=Some(name),
            _ => {fallback.get_or_insert(name);}
        }
    }
    let family=latin.or_else(|| localized.clone()).or(fallback)?;
    Some((localized.unwrap_or_else(||family.clone()),family))
}

fn other_fonts(index: &HashMap<String,PathBuf>, seen: &BTreeSet<String>) -> Vec<FontEntry> {
    let mut families = std::collections::BTreeMap::<String,(u8,FontEntry)>::new();
    let mut paths:Vec<_> = index.values().collect();
    paths.sort();
    for path in paths {
        if path.file_stem().and_then(|s|s.to_str()).is_some_and(is_non_text_font) {continue;}
        metadata::visit(path, |index, face| {
            let Some((label,family))=family_names(face) else {return};
            let key = family.to_lowercase();
            if seen.contains(&key) || is_non_text_font(&key) {return;}
            let cjk = ['中','国','漢','あ','한'].iter().any(|&c|face.glyph_index(c).is_some());
            if !cjk && !['A','a','0','А','א','ا','अ','ก'].iter().any(|&c|face.glyph_index(c).is_some()) {return;}
            let rank = if face.is_regular() && !face.is_bold() {0} else if !face.is_italic() {1} else {2};
            if families.get(&key).is_some_and(|(best,_)| *best <= rank) {return;}
            families.insert(key,(rank,FontEntry {label,family,path:path.clone(),index,cjk,group:"用户字体"}));
        });
    }
    let mut entries: Vec<_> = families.into_values().map(|(_,entry)|entry).collect();
    entries.sort_by(|a,b| b.cjk.cmp(&a.cjk).then_with(||a.label.cmp(&b.label)));
    entries
}

pub fn catalog() -> &'static [FontEntry] {
    static CATALOG: OnceLock<Vec<FontEntry>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let index = system_font_index();
        let mut out = Vec::new();
        let mut seen_families = BTreeSet::new();

        let curated: &[(&str, &str, &str, bool, &[&str])] = &[
            // 中文字体
            ("苹方", "PingFang SC", "中文字体", true, &["PingFang.ttc"]),
            ("冬青黑体", "Hiragino Sans GB", "中文字体", true, &["Hiragino Sans GB.ttc"]),
            ("华文黑体", "Heiti SC", "中文字体", true, &["STHeiti Medium.ttc", "STHEITI.ttf"]),
            ("华文细黑", "Heiti Light", "中文字体", true, &["STHeiti Light.ttc"]),
            ("宋体", "Songti SC", "中文字体", true, &["Songti.ttc"]),
            ("楷体", "Kaiti SC", "中文字体", true, &["Kaiti.ttc"]),
            ("圆体", "Yuanti SC", "中文字体", true, &["Yuanti.ttc", "ヒラギノ丸ゴ ProN W4.ttc"]),
            ("明朝体", "Hiragino Mincho", "中文字体", true, &["ヒラギノ明朝 ProN.ttc"]),
            // 无衬线
            ("SF Pro", "SF Pro", "无衬线", false, &["SFNS.ttf"]),
            ("SF Rounded", "SF Rounded", "无衬线", false, &["SFNSRounded.ttf"]),
            ("Helvetica Neue", "Helvetica Neue", "无衬线", false, &["HelveticaNeue.ttc"]),
            ("Avenir Next", "Avenir Next", "无衬线", false, &["Avenir Next.ttc"]),
            ("Futura", "Futura", "无衬线", false, &["Futura.ttc"]),
            ("Optima", "Optima", "无衬线", false, &["Optima.ttc"]),
            ("Gill Sans", "Gill Sans", "无衬线", false, &["GillSans.ttc"]),
            ("Arial", "Arial", "无衬线", false, &["Arial.ttf", "arial.ttf"]),
            ("Verdana", "Verdana", "无衬线", false, &["Verdana.ttf", "verdana.ttf"]),
            ("Trebuchet MS", "Trebuchet MS", "无衬线", false, &["Trebuchet MS.ttf"]),
            // 衬线
            ("New York", "New York", "衬线", false, &["NewYork.ttf"]),
            ("Georgia", "Georgia", "衬线", false, &["Georgia.ttf", "georgia.ttf"]),
            ("Times New Roman", "Times New Roman", "衬线", false, &["Times New Roman.ttf", "times.ttf"]),
            ("Palatino", "Palatino", "衬线", false, &["Palatino.ttc"]),
            ("Baskerville", "Baskerville", "衬线", false, &["Baskerville.ttc"]),
            ("Didot", "Didot", "衬线", false, &["Didot.ttc"]),
            ("Charter", "Charter", "衬线", false, &["Charter.ttc"]),
            ("Iowan Old Style", "Iowan Old Style", "衬线", false, &["Iowan Old Style.ttc"]),
            ("American Typewriter", "American Typewriter", "衬线", false, &["AmericanTypewriter.ttc"]),
            // 手写与展示
            ("Marker Felt", "Marker Felt", "手写与展示", false, &["MarkerFelt.ttc"]),
            ("Noteworthy", "Noteworthy", "手写与展示", false, &["Noteworthy.ttc"]),
            ("Chalkboard SE", "Chalkboard SE", "手写与展示", false, &["ChalkboardSE.ttc"]),
            ("Bradley Hand", "Bradley Hand", "手写与展示", false, &["Bradley Hand Bold.ttf"]),
            ("Apple Chancery", "Apple Chancery", "手写与展示", false, &["Apple Chancery.ttf"]),
            ("Comic Sans MS", "Comic Sans MS", "手写与展示", false, &["Comic Sans MS.ttf"]),
            ("Copperplate", "Copperplate", "手写与展示", false, &["Copperplate.ttc"]),
            // 等宽代码
            ("SF Mono", "SF Mono", "等宽代码", false, &["SFNSMono.ttf"]),
            ("Menlo", "Menlo", "等宽代码", false, &["Menlo.ttc"]),
            ("Monaco", "Monaco", "等宽代码", false, &["Monaco.ttf"]),
            ("Courier New", "Courier New", "等宽代码", false, &["Courier New.ttf", "cour.ttf"]),
            ("Andale Mono", "Andale Mono", "等宽代码", false, &["Andale Mono.ttf"]),
        ];

        for &(label, family, group, cjk, files) in curated {
            for &file in files {
                if let Some(path) = index.get(&file.to_ascii_lowercase()) {
                    seen_families.insert(family.to_ascii_lowercase());
                    out.push(FontEntry {
                        label: label.to_owned(),
                        family: family.to_owned(),
                        path: path.clone(),
                        index: 0,
                        cjk,
                        group,
                    });
                    break;
                }
            }
        }

        out.extend(other_fonts(&index, &seen_families));
        out
    })
}

#[cfg(test)]
pub fn cjk_entries() -> Vec<&'static FontEntry> {
    catalog().iter().filter(|e| e.cjk).collect()
}

pub fn find_entry(family: &str) -> Option<&'static FontEntry> {
    let q = family.trim();
    if q.is_empty() {
        return None;
    }
    catalog()
        .iter()
        .find(|e| e.family.eq_ignore_ascii_case(q) || e.label.eq_ignore_ascii_case(q))
        .or_else(|| {
            // Resolve family aliases used in older Windows workbooks.
            let alias = match q {
                "PingFang SC" => "Microsoft YaHei",
                "Heiti SC" => "SimHei",
                "Songti SC" => "SimSun",
                "Kaiti SC" => "KaiTi",
                _ => return None,
            };
            catalog().iter().find(|e|e.family.eq_ignore_ascii_case(alias))
        })
}

pub fn display_label(family: &str) -> String {
    match family.trim() {
        "" | "NeverMind" => "默认".to_owned(),
        "sans-serif" => "无衬线".to_owned(),
        "monospace" => "等宽".to_owned(),
        other => find_entry(other)
            .map(|e| e.label.clone())
            .unwrap_or_else(|| other.to_owned()),
    }
}

fn load_font_data(path: &Path, index: u32) -> Option<Arc<FontData>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mut face = FontData::from_owned(bytes);
    face.index = index;
    if path
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("Hiragino Sans GB.ttc"))
    {
        face.tweak.y_offset_factor = 0.24;
    }
    let arc = Arc::new(face);
    let probe_data = arc.clone();
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let mut defs = egui::FontDefinitions::empty();
        defs.font_data.insert("probe".into(), probe_data);
        defs.families
            .insert(FontFamily::Proportional, vec!["probe".into()]);
        let probe_ctx = egui::Context::default();
        probe_ctx.set_fonts(defs);
        let _ = probe_ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|f| {
                let _ = f.layout_no_wrap(
                    "A中".into(),
                    egui::FontId::proportional(14.0),
                    egui::Color32::WHITE,
                );
            });
        });
    }))
    .is_ok();
    ok.then_some(arc)
}

fn load_registered_font(reg: &mut FontRegistry, entry: &FontEntry) -> Option<Arc<FontData>> {
    let key = (entry.path.clone(), entry.index);
    if let Some(loaded) = reg.loaded.get_mut(&key) {
        loaded.families.insert(entry.family.clone());
        return Some(loaded.data.clone());
    }
    if reg.failed.contains(&key) {
        return None;
    }
    let Some(data) = load_font_data(&entry.path, entry.index) else {
        reg.failed.insert(key);
        return None;
    };
    let mut families = BTreeSet::new();
    families.insert(entry.family.clone());
    reg.loaded.insert(key, LoadedFont { data: data.clone(), families });
    Some(data)
}

fn rebuild_fonts(ctx: &egui::Context, reg: &FontRegistry) {
    let mut defs = crate::interface::font_definitions();
    let prop_defaults = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some((name,data)) = ctx.data(|d| d.get_temp::<(String, Arc<FontData>)>(egui::Id::new("ui-font-data"))) {
        defs.families.insert(FontFamily::Name("document-default".into()), prop_defaults.clone());
        let key = format!("global:{name}");
        defs.font_data.insert(key.clone(), data.clone());
        if let Some(fam) = defs.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, key);
        }
    }

    for loaded in reg.loaded.values() {
        for family_name in &loaded.families {
            let key = format!("custom:{family_name}");
            defs.font_data.insert(key.clone(), loaded.data.clone());
            let mut chain = Vec::with_capacity(prop_defaults.len() + 1);
            chain.push(key);
            chain.extend(prop_defaults.iter().cloned());
            defs.families
                .insert(FontFamily::Name(family_name.clone().into()), chain);
        }
    }

    ctx.data_mut(|d| {
        let next = d.get_temp::<u64>(egui::Id::new("mindcraft-font-gen")).unwrap_or(0) + 1;
        d.insert_temp(egui::Id::new("mindcraft-font-gen"), next);
    });
    ctx.set_fonts(defs);
    ctx.request_repaint();
}

pub fn font_data_for_family(family: &str) -> Option<Arc<FontData>> {
    let entry = find_entry(family)?;
    let mut reg = registry().lock().unwrap();
    load_registered_font(&mut reg, entry)
}

pub fn ensure_family(ctx: &egui::Context, family: &str) -> Option<FontFamily> {
    match family.trim() {
        "" | "NeverMind" | "sans-serif" => None,
        "monospace" => Some(FontFamily::Monospace),
        other => {
            let entry = find_entry(other)?;
            let fam = FontFamily::Name(entry.family.clone().into());
            if ctx.fonts(|f| f.families().contains(&fam)) {
                return Some(fam);
            }
            let pending_id = egui::Id::new(("font-pending", entry.family.as_str()));
            if ctx.data(|d| d.get_temp::<bool>(pending_id).unwrap_or(false)) {
                ctx.request_repaint();
                return None;
            }
            let mut reg = registry().lock().unwrap();
            load_registered_font(&mut reg, entry)?;
            ctx.data_mut(|d| d.insert_temp(pending_id, true));
            rebuild_fonts(ctx, &reg);
            None
        }
    }
}

pub fn sync_ui_font(ctx: &egui::Context, name: &str) {
    let id = egui::Id::new("ui-font-selection");
    if ctx.data(|d| d.get_temp::<String>(id).unwrap_or_default() == name) { return; }
    let data = if name.is_empty() {None} else {font_data_for_family(name)};
    ctx.data_mut(|d| {
        d.insert_temp(id, name.to_owned());
        let key=egui::Id::new("ui-font-data");
        d.insert_temp(egui::Id::new("has-ui-font"),data.is_some());
        if let Some(font) = data {d.insert_temp(key,(name.to_owned(),font));}
        else {d.remove::<(String,Arc<FontData>)>(key);}
    });
    rebuild_fonts(ctx, &registry().lock().unwrap());
}

pub fn document_default(ctx: &egui::Context) -> FontFamily {
    if !ctx.data(|d| d.get_temp::<bool>(egui::Id::new("has-ui-font")).unwrap_or(false)) {
        return FontFamily::Proportional;
    }
    let family = FontFamily::Name("document-default".into());
    if ctx.fonts(|f|f.families().contains(&family)) {family} else {FontFamily::Proportional}
}

/// Shared picker for UI, document, topic and CJK fonts. Prioritize faces with
/// actual CJK coverage, but allow any family and preserve glyph fallbacks.
pub fn picker(ui: &mut egui::Ui, id: &str, width:f32, current:&str, default_val:&str, generic:bool) -> Option<String> {
    let mut result=None;
    let selected=display_label(if current.is_empty(){default_val}else{current});
    egui::ComboBox::from_id_salt(id).width(width).height(310.).truncate()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(selected)
        .show_ui(ui,|ui| {
            ui.set_min_width(185.);
            let search_id = ui.id().with("font-search");
            let mut filter=ui.data(|d|d.get_temp::<String>(search_id)).unwrap_or_default();
            if ui.add(egui::TextEdit::singleline(&mut filter).desired_width(180.).hint_text("搜索字体名称")).changed() {
                ui.data_mut(|d|d.insert_temp(search_id,filter.clone()));
            }
            let query=filter.trim().to_lowercase();
            let mut row=|ui:&mut egui::Ui,label:&str,value:&str| {
                let active = current.eq_ignore_ascii_case(value) || current==label || (current.is_empty() && value==default_val);
                if ui.selectable_label(active,label).on_hover_text(value).clicked() {
                    if generic && matches!(value,""|"NeverMind"|"sans-serif"|"monospace") || value.is_empty() || font_data_for_family(value).is_some() {
                        result=Some(value.to_owned());
                        ui.data_mut(|d|d.remove::<String>(search_id));
                        ui.memory_mut(|m|m.close_popup());
                    } else {
                        ui.colored_label(ui.visuals().error_fg_color,"此字体无法加载");
                    }
                }
            };
            row(ui,"默认",default_val);
            if generic {row(ui,"无衬线","sans-serif");row(ui,"等宽","monospace");}
            for cjk in [true,false] {
                let mut last="";
                for entry in catalog().iter().filter(|e|e.cjk==cjk) {
                    if !query.is_empty() && !entry.label.to_lowercase().contains(&query) && !entry.family.to_lowercase().contains(&query) {continue;}
                    let group = if cjk {"中日韩字体"} else if entry.group=="用户字体" {"其他已安装字体"} else {entry.group};
                    if group!=last {ui.separator();ui.weak(group);last=group;}
                    row(ui,&entry.label,&entry.family);
                }
            }
        });
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, FontId};

    #[test]
    fn catalog_discovers_curated_fonts_and_excludes_non_text_fonts() {
        let list = catalog();
        if cfg!(target_os = "macos") {
            assert!(list.len() >= 15, "expected >= 15 curated fonts, got {}", list.len());
            assert!(cjk_entries().len() >= 4, "expected >= 4 CJK fonts");
            assert!(find_entry("Georgia").is_some());
            assert!(find_entry("Songti SC").is_some());
            assert!(find_entry("Menlo").is_some());
        }
        assert!(!list.iter().any(|e| e.family.to_ascii_lowercase().contains("lastresort")));
        assert!(!list.iter().any(|e| e.family.to_ascii_lowercase().contains("braille")));
    }

    #[cfg(windows)]
    #[test]
    fn windows_catalog_uses_real_face_names_and_scoped_ui_fallbacks() {
        let list = catalog();
        let entry = list.iter().find(|e|e.family.eq_ignore_ascii_case("Segoe UI")).expect("Windows UI font");
        let data = font_data_for_family(&entry.family).expect("load Segoe UI");
        let face = ttf_parser::Face::parse(&data.font, data.index).unwrap();
        assert_eq!(family_names(&face).unwrap().1,entry.family);
        assert_eq!(data.index,entry.index);
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let before = generation(&ctx);
        sync_ui_font(&ctx,&entry.family);
        assert!(generation(&ctx)>before);
        let _ = ctx.run(Default::default(),|ctx| {
            assert_ne!(document_default(ctx),FontFamily::Proportional);
            assert!(ctx.fonts(|f|f.families().contains(&FontFamily::Name("lucide".into()))));
        });
        sync_ui_font(&ctx,"");
        let _ = ctx.run(Default::default(),|ctx|assert_eq!(document_default(ctx),FontFamily::Proportional));
    }

    #[test]
    fn ensure_family_and_global_font_preserve_icons_cjk_and_symbols() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});

        let georgia = ensure_family(&ctx, "Georgia");
        assert!(georgia.is_none(), "first frame must defer FontFamily::Name until set_fonts takes effect");
        let songti = ensure_family(&ctx, "Songti SC");
        assert!(songti.is_none());

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let georgia = ensure_family(ctx, "Georgia").expect("Georgia font family active on next frame");
            let songti = ensure_family(ctx, "Songti SC").expect("Songti SC font family active on next frame");
            assert!(ctx.fonts(|f| f.families().contains(&georgia)));
            assert!(ctx.fonts(|f| f.families().contains(&songti)));
            ctx.fonts(|f| {
                let fid = FontId::new(14.0, georgia.clone());
                let missing = f.layout_no_wrap("\u{10FFFE}".into(), fid.clone(), Color32::WHITE).rows[0].glyphs[0].uv_rect;
                for ch in ["中", "⇧", "⌘"] {
                    let g = f.layout_no_wrap(ch.into(), fid.clone(), Color32::WHITE);
                    assert_ne!(g.rows[0].glyphs[0].uv_rect, missing, "missing fallback glyph for {ch}");
                }
                let icon_fid = FontId::new(14.0, FontFamily::Name("lucide".into()));
                let icon_g = f.layout_no_wrap("\u{e0f8}".into(), icon_fid, Color32::WHITE);
                assert!(!icon_g.rows[0].glyphs.is_empty());
            });
        });

        let entry = find_entry("Georgia").unwrap();
        assert!(font_data_for_family(&entry.family).is_some());
        sync_ui_font(&ctx,&entry.family);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|f| {
                let fid = FontId::proportional(14.0);
                let missing = f.layout_no_wrap("\u{10FFFE}".into(), fid.clone(), Color32::WHITE).rows[0].glyphs[0].uv_rect;
                for ch in ["中", "⇧", "⌘"] {
                    let g = f.layout_no_wrap(ch.into(), fid.clone(), Color32::WHITE);
                    assert_ne!(g.rows[0].glyphs[0].uv_rect, missing, "missing global fallback glyph for {ch}");
                }
            });
        });
        sync_ui_font(&ctx,"");
    }

    #[test]
    fn switching_font_mid_frame_never_panics_and_renders_on_next_frame() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut doc = crate::document::Document::demo();
        doc.sheets[0]["style"]["properties"]["cjk-font-family"] = serde_json::json!("Songti SC");
        doc.sheets[0]["rootTopic"]["style"]["properties"]["fo:font-family"] = serde_json::json!("Georgia");
        let mut canvas = crate::canvas::Canvas::default();
        let selected = doc.sheets[0]["rootTopic"]["id"].as_str().unwrap().to_owned();
        let mut edit = None;

        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    canvas.show(ui, &doc.sheets[0], &selected, &mut edit, &doc);
                });
            });
        }
        assert!(ensure_family(&ctx, "Georgia").is_some());
        assert!(ensure_family(&ctx, "Songti SC").is_some());
    }

    #[test]
    fn all_curated_catalog_fonts_load_and_render_without_panic() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});

        for entry in catalog().iter().filter(|e| e.group != "用户字体") {
            assert!(
                load_font_data(&entry.path, entry.index).is_some(),
                "curated font failed validation: {} ({:?})",
                entry.family,
                entry.path
            );
            let _ = ensure_family(&ctx, &entry.family);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                if let Some(fam) = ensure_family(ctx, &entry.family) {
                    ctx.fonts(|f| {
                        let _ = f.layout_no_wrap(
                            "MindCraft 导图 123".into(),
                            FontId::new(14.0, fam),
                            Color32::WHITE,
                        );
                    });
                }
            });
        }
    }
}
