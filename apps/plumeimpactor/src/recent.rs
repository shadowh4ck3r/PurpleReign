//! History of successful installs, newest first.

use std::path::PathBuf;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub name: String,
    pub bundle_id: String,
    pub version: String,
    pub device: String,
    pub when: chrono::DateTime<chrono::Utc>,
}

impl Entry {
    pub fn date(&self) -> String {
        self.when
            .with_timezone(&chrono::Local)
            .format("%b %d, %H:%M")
            .to_string()
    }
}

fn path() -> PathBuf {
    crate::defaults::get_data_path().join("recent.json")
}

pub fn load() -> Vec<Entry> {
    std::fs::read(path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn record(entry: Entry) {
    let mut all = load();
    all.retain(|e| e.bundle_id != entry.bundle_id || e.device != entry.device);
    all.insert(0, entry);
    all.truncate(30);
    if let Ok(json) = serde_json::to_vec_pretty(&all) {
        let _ = std::fs::write(path(), json);
    }
}
