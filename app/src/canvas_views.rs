//! Local view state is independent of the workbook contents and document autosave.
use eframe::egui::{vec2, Vec2};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_millis(125);
const LIMIT: u64 = 1024 * 1024;

#[derive(Default, Clone)]
struct State {
    active: String,
    format_tab: Option<usize>,
    sheets: BTreeMap<String, [f32; 3]>,
}

impl State {
    fn load(path: &Path) -> Option<Self> {
        let file = fs::File::open(path).ok()?;
        if file.metadata().ok()?.len() > LIMIT {
            return None;
        }
        let mut data: Value = serde_json::from_reader(file.take(LIMIT)).ok()?;
        if data["version"] != 1 {
            return None;
        }
        Some(Self {
            active: data["active"].as_str()?.to_owned(),
            format_tab: data["formatTab"].as_u64().filter(|v| *v <= 1).map(|v| v as usize),
            sheets: serde_json::from_value(data["sheets"].take()).ok()?,
        })
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let bytes = serde_json::to_vec(&json!({
            "version": 1, "active": self.active, "formatTab": self.format_tab, "sheets": self.sheets,
        }))?;
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, path)
    }
}

fn cache_file(source: &Path) -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let path = source.canonicalize().unwrap_or_else(|_| source.to_path_buf());
    // Stable FNV-1a filename across launches, even when two maps share a basename.
    let hash = crate::paths::stored(&path).to_str()?.bytes().fold(0xcbf29ce484222325_u64, |h, byte| {
        (h ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    Some(crate::paths::subdir("canvas-views")?.join(format!("{hash:016x}.json")))
}

struct Writer {
    signal: mpsc::SyncSender<()>,
    handle: thread::JoinHandle<()>,
}

impl Writer {
    fn start(path: PathBuf, state: Arc<Mutex<State>>) -> io::Result<Self> {
        // One pending signal is enough. Copy the latest values only when writing,
        // and never hold the UI's lock during serialization or disk I/O.
        let (signal, rx) = mpsc::sync_channel(1);
        let handle = thread::Builder::new().name("canvas-views".into()).spawn(move || {
            let mut next = Instant::now();
            while rx.recv().is_ok() {
                while let Some(wait) = next.checked_duration_since(Instant::now()) {
                    if rx.recv_timeout(wait).is_err() {
                        break;
                    }
                }
                let snapshot = state.lock().unwrap().clone();
                if let Err(err) = snapshot.write(&path) {
                    eprintln!("无法保存画布视图: {err}");
                }
                next = Instant::now() + INTERVAL;
            }
        })?;
        Ok(Self { signal, handle })
    }
}

#[derive(Default)]
pub(crate) struct Views {
    path: Option<PathBuf>,
    markdown: bool,
    state: Arc<Mutex<State>>,
    writer: Option<Writer>,
}

impl Views {
    pub(crate) fn open(source: Option<&Path>) -> Self {
        let path = source.and_then(cache_file);
        let markdown = source.and_then(Path::extension).and_then(|v| v.to_str())
            .is_some_and(|v| v.eq_ignore_ascii_case("md") || v.eq_ignore_ascii_case("markdown"));
        Self::open_at(path, markdown)
    }

    fn open_at(path: Option<PathBuf>, markdown: bool) -> Self {
        let state = path.as_deref().and_then(State::load).unwrap_or_default();
        Self { path, markdown, state: Arc::new(Mutex::new(state)), writer: None }
    }

    pub(crate) fn save_as(&mut self, source: &Path) {
        let path = cache_file(source);
        if self.path != path {
            self.finish();
            self.path = path;
            self.markdown = false;
            self.schedule();
        }
    }

    pub(crate) fn format_tab(&self) -> Option<usize> {
        self.state.lock().unwrap().format_tab
    }

    pub(crate) fn last_sheet(&self, sheets: &[Value]) -> usize {
        let state = self.state.lock().unwrap();
        sheets.iter().position(|s| {
            s["id"].as_str().or_else(|| s["rootTopic"]["id"].as_str()) == Some(state.active.as_str())
        }).unwrap_or(0)
    }

    pub(crate) fn get(&self, id: &str) -> Option<(Vec2, f32)> {
        // The Markdown importer generates fresh topic and sheet IDs on each load.
        let key = if self.markdown { "markdown" } else { id };
        let [x, y, zoom] = *self.state.lock().unwrap().sheets.get(key)?;
        (x.is_finite() && y.is_finite() && zoom.is_finite() && zoom > 0.)
            .then_some((vec2(x, y), zoom))
    }

    pub(crate) fn remember(&mut self, id: &str, pan: Vec2, zoom: f32, format_tab: Option<usize>) {
        let key = if self.markdown { "markdown" } else { id };
        let view = [pan.x, pan.y, zoom];
        if key.is_empty() || !view.iter().all(|v| v.is_finite()) || zoom <= 0. {
            return;
        }
        {
            let mut state = self.state.lock().unwrap();
            if state.active == key && state.format_tab == format_tab && state.sheets.get(key) == Some(&view) {
                return;
            }
            state.format_tab = format_tab;
            state.active = key.to_owned();
            state.sheets.insert(key.to_owned(), view);
        }
        self.schedule();
    }

    fn schedule(&mut self) {
        if self.writer.is_none() {
            let Some(path) = &self.path else { return };
            self.writer = Writer::start(path.clone(), self.state.clone()).ok();
        }
        if let Some(writer) = &self.writer {
            let _ = writer.signal.try_send(());
        }
    }

    pub(crate) fn finish(&mut self) {
        if let Some(writer) = self.writer.take() {
            drop(writer.signal);
            let _ = writer.handle.join();
        }
    }
}

impl Drop for Views {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_survives_process_kill_and_partial_temp_file() {
        const CHILD_PATH: &str = "MINDCRAFT_TEST_VIEW_CHILD_PATH";
        if let Some(path) = std::env::var_os(CHILD_PATH) {
            let mut views = Views::open_at(Some(path.into()), false);
            views.remember("one", vec2(12., -34.), 1.5, None);
            for step in 1..=100 {
                views.remember("two", vec2(step as f32, 5.), 0.75, Some(1));
            }
            // The parent terminates this process without running Views::drop.
            thread::sleep(Duration::from_secs(30));
            panic!("parent did not terminate the writer");
        }

        let dir = std::env::temp_dir().join(format!("mindcraft-views-{}", std::process::id()));
        let path = dir.join("state.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, b"{").unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "canvas_views::tests::view_survives_process_kill_and_partial_temp_file"])
            .env(CHILD_PATH, &path)
            .spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if State::load(&path).is_some_and(|s| s.sheets.get("two") == Some(&[100., 5., 0.75])) {
                break;
            }
            if let Some(status) = child.try_wait().unwrap() {
                panic!("view writer exited early: {status}");
            }
            thread::sleep(Duration::from_millis(20));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        let tmp = path.with_extension(format!("{}.tmp", child.id()));
        fs::write(&tmp, b"{").unwrap();
        let views = Views::open_at(Some(path.clone()), false);
        assert_eq!(views.last_sheet(&[json!({"id":"one"}), json!({"id":"two"})]), 1);
        assert_eq!(views.get("one"), Some((vec2(12., -34.), 1.5)));
        assert_eq!(views.get("two"), Some((vec2(100., 5.), 0.75)));
        assert_eq!(views.format_tab(), Some(1));
        assert_eq!(views.get("missing"), None);
        fs::remove_file(tmp).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn markdown_views_ignore_regenerated_ids_and_reject_invalid_values() {
        let mut views = Views::open_at(None, true);
        views.remember("first", vec2(-50., 14.), 2., None);
        views.remember("second", vec2(f32::NAN, 0.), 3., None);
        views.remember("second", Vec2::ZERO, 0., None);
        assert_eq!(views.get("reimported"), Some((vec2(-50., 14.), 2.)));
    }
}
