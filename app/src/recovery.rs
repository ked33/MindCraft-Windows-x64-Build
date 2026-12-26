use crate::document::Document;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::paths::subdir("recovery")
}

pub const ARCHIVE: &str = "autosave.xmind";

#[derive(Clone)]
pub struct Snapshot {
    pub doc: Document,
    pub source: Option<PathBuf>,
    pub title: String,
    pub owner: String,
}

pub fn write_snapshot(dir: &Path, doc: &Document, source: Option<&Path>) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let archive = dir.join(ARCHIVE);
    doc.save(&archive)?;
    let owner = format!("{}-{}", std::process::id(), doc.resource_id);
    let meta = json!({
        "owner": owner,
        "source": source.and_then(|p| crate::paths::stored(p).to_str()),
        "title": doc.sheets.first().and_then(|s| s["rootTopic"]["title"].as_str()).unwrap_or("未命名导图"),
    });
    let meta_path = dir.join("meta.json");
    let data = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
    fs::write(meta_path, data).map_err(|e| e.to_string())?;
    Ok(owner)
}

fn metadata(dir: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(dir.join("meta.json")).ok()?).ok()
}

pub fn read_snapshot(dir: &Path) -> Option<Snapshot> {
    let archive = dir.join(ARCHIVE);
    if !archive.is_file() {
        return None;
    }
    let doc = Document::open(&archive).ok()?;
    let meta = metadata(dir).unwrap_or_default();
    let owner = meta["owner"].as_str().unwrap_or_default().to_owned();
    let source = meta["source"].as_str().and_then(crate::paths::resolve);
    let title = meta["title"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("未命名导图")
        .to_owned();
    Some(Snapshot { doc, source, title, owner })
}

/// Several tabs share one recovery slot. Never discard a different tab's snapshot.
pub fn clear_owned_snapshot(dir: &Path, owner: &str) {
    if metadata(dir).is_some_and(|m| m["owner"].as_str().unwrap_or_default() == owner) {
        clear_snapshot(dir);
    }
}

pub fn clear_snapshot(dir: &Path) {
    let _ = fs::remove_file(dir.join(ARCHIVE));
    let _ = fs::remove_file(dir.join("meta.json"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_write_read_and_clear() {
        let dir = std::env::temp_dir().join(format!("mindcraft-recovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut doc = Document::blank();
        doc.sheets[0]["rootTopic"]["title"] = json!("自动恢复测试");
        let src = PathBuf::from("/tmp/example.xmind");
        let token = write_snapshot(&dir, &doc, Some(&src)).unwrap();
        clear_owned_snapshot(&dir, "other-tab");
        let Snapshot { doc: loaded, source, title, owner } = read_snapshot(&dir).unwrap();
        assert_eq!(owner, token);
        assert_eq!(title, "自动恢复测试");
        assert_eq!(source.as_deref(), Some(src.as_path()));
        assert_eq!(loaded.sheets[0]["rootTopic"]["title"], "自动恢复测试");
        clear_owned_snapshot(&dir, &owner);
        assert!(read_snapshot(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
