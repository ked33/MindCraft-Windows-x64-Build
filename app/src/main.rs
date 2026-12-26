#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]
mod canvas;
mod canvas_views;
mod document;
mod editor;
mod export;
mod fonts;
mod gantt;
mod import;
mod interface;
mod layouts;
mod library;
mod macos_window;
mod math;
mod md_sync;
mod outliner;
mod palettes;
mod paths;
mod pdf_export;
mod pitch;
mod recovery;
mod rich_text;
mod settings;
mod shortcuts;
mod structures;
mod templates;
mod window_chrome;
#[cfg(windows)]
mod windows_graphics;
mod workspace;
use eframe::egui;
use std::path::PathBuf;

const APP_NAME: &str = "MindCraft";

fn main() -> eframe::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut shot = None;
    let mut document = None;
    let mut panel = None;
    let mut size = None;
    while let Some(arg) = args.next() {
        if arg == "--export-example" {let dest=args.next().expect("示例文件名");document::Document::demo().save(std::path::Path::new(&dest)).expect("写入示例");return Ok(());}
        else if arg == "--screenshot" { shot = args.next().map(PathBuf::from); }
        else if arg == "--panel" { panel = args.next().and_then(|a|a.into_string().ok()); }
        else if arg == "--window-size" {
            size=args.next().and_then(|v|v.into_string().ok()).and_then(|v|{
                let (w,h)=v.split_once('x')?;
                let (w,h)=(w.parse::<u16>().ok()?,h.parse::<u16>().ok()?);
                (w>=760 && h>=460).then_some([f32::from(w),f32::from(h)])
            });
            if size.is_none(){eprintln!("--window-size 需要宽x高（至少 760x460）");std::process::exit(2);}
        }
        else { document = Some(PathBuf::from(arg)); }
    }
    // Parse installed font metadata in parallel with initial window creation.
    let _ = std::thread::Builder::new().name("font-catalog".into()).spawn(|| { fonts::catalog(); });
    let library = library::Library::default();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size.unwrap_or(if document.is_some(){[1180.,760.]}else{[1024.,768.]}))
        .with_min_inner_size([760.,460.]);
    #[cfg(windows)]
    {
        viewport = viewport.with_decorations(!library.settings.custom_title_bar());
    }
    #[cfg(target_os = "macos")]
    {
        viewport = viewport.with_icon(egui::IconData::default());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let icon = std::sync::Arc::new(egui::IconData {
            rgba: include_bytes!("../packaging/icon_128.rgba").to_vec(),
            width: 128,
            height: 128,
        });
        viewport = viewport.with_icon(icon);
    }
    #[cfg(target_os="macos")]
    {viewport=viewport.with_fullsize_content_view(true).with_title_shown(false).with_titlebar_shown(false);}
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)] { viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom); }
    }
    let mut options = eframe::NativeOptions {
        viewport,
        persistence_path: paths::settings_file().map(|p|p.with_file_name("window.ron")),
        ..Default::default()
    };
    #[cfg(target_os="macos")]
    if shot.is_some() {
        options.event_loop_builder=Some(Box::new(|b| {use winit::platform::macos::EventLoopBuilderExtMacOS; b.with_activate_ignoring_other_apps(false);}));
    }
    if shot.is_none() {
        macos_window::install_open_file_handler();
    }
    let create: eframe::AppCreator<'static> = Box::new(move |cc| {
        macos_window::register_repaint_ctx(&cc.egui_ctx);
        interface::style(&cc.egui_ctx);
        let mut app=workspace::Workspace::new(document, shot, library);
        if let Some(panel)=panel {app.open_panel(&panel);}
        Ok(Box::new(app))
    });
    #[cfg(windows)]
    return windows_graphics::run(options, create);
    #[cfg(not(windows))]
    eframe::run_native(APP_NAME, options, create)
}
