use std::path::Path;

use crate::engine::{SessionRecord, Settings};

const HISTORY_LIMIT: usize = 100;

pub fn load_settings(dir: &Path) -> Settings {
    read_json(&dir.join("settings.json")).unwrap_or_default()
}

pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), String> {
    write_json(&dir.join("settings.json"), settings)
}

pub fn load_history(dir: &Path) -> Vec<SessionRecord> {
    read_json(&dir.join("history.json")).unwrap_or_default()
}

pub fn append_history(dir: &Path, record: &SessionRecord) -> Result<(), String> {
    let mut history = load_history(dir);
    history.insert(0, record.clone());
    history.truncate(HISTORY_LIMIT);
    write_json(&dir.join("history.json"), &history)
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    std::fs::write(path, json + "\n").map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::SessionRecord;

    #[test]
    fn settings_and_history_roundtrip() {
        let dir = std::env::temp_dir().join(format!("disciplina-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = Settings::default();
        save_settings(&dir, &settings).unwrap();
        assert_eq!(load_settings(&dir), settings);

        let record = SessionRecord {
            started_at: "2026-11-23T10:00:00Z".into(),
            ended_at: "2026-11-23T11:00:00Z".into(),
            pure_work_ms: 1_500_000,
            paused_ms: 60_000,
            break_ms: 300_000,
            completed_pomodoros: 1,
            distractions: Vec::new(),
            apps: Vec::new(),
        };
        append_history(&dir, &record).unwrap();
        assert_eq!(load_history(&dir), vec![record]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
