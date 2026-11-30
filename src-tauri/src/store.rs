use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::engine::{
    AudioClip, AudioKind, SessionRecord, Settings, clean_audio_name, is_audio_extension,
    is_stored_audio_file,
};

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
    write_json(&dir.join("history.json"), &history)
}

pub fn delete_history(
    dir: &Path,
    started_at: Option<&str>,
    since: Option<&str>,
) -> Result<Vec<SessionRecord>, String> {
    let mut history = load_history(dir);
    if let Some(started_at) = started_at.filter(|value| !value.is_empty()) {
        let before = history.len();
        history.retain(|record| record.started_at != started_at);
        if history.len() == before {
            return Err("Запись не найдена".into());
        }
    } else if let Some(since) = since.filter(|value| !value.is_empty()) {
        let since = parse_history_time(since)?;
        history.retain(|record| match parse_history_time(&record.ended_at) {
            Ok(ended) => ended < since,
            Err(_) => true,
        });
    } else {
        return Err("Не указано, что удалять".into());
    }
    write_json(&dir.join("history.json"), &history)?;
    Ok(history)
}

fn parse_history_time(value: &str) -> Result<chrono::DateTime<chrono::Utc>, String> {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|stamp| stamp.with_timezone(&chrono::Utc))
        .map_err(|_| "Некорректная дата".to_string())
}

pub fn audio_dir(dir: &Path) -> PathBuf {
    dir.join("audio")
}

pub fn clip_path(dir: &Path, file_name: &str) -> Result<PathBuf, String> {
    if !is_stored_audio_file(file_name) {
        return Err("Некорректное имя файла".into());
    }
    Ok(audio_dir(dir).join(file_name))
}

/// Copies the bundled rain track and phase sound when that kind of clip is missing.
/// A library the user already filled is left alone.
pub fn install_default_audio_from(
    dir: &Path,
    settings: &mut Settings,
    music: Option<&Path>,
    sound: Option<&Path>,
) -> bool {
    let mut changed = false;
    let has_music = settings
        .clips
        .iter()
        .any(|clip| clip.kind == AudioKind::Music);
    if !has_music {
        if let Some(music) = music {
            match import_audio_file(dir, music, AudioKind::Music) {
                Ok(mut clip) => {
                    clip.name = "Ночной дождь".into();
                    clip.repeats = 0;
                    clip.loop_playback = true;
                    if settings.work_music_id.is_none() {
                        settings.work_music_id = Some(clip.id.clone());
                    }
                    if settings.break_music_id.is_none() {
                        settings.break_music_id = Some(clip.id.clone());
                    }
                    settings.continuous_music = true;
                    settings.clips.push(clip);
                    changed = true;
                }
                Err(err) => eprintln!("не удалось добавить музыку по умолчанию: {err}"),
            }
        }
    }
    let has_sound = settings
        .clips
        .iter()
        .any(|clip| clip.kind == AudioKind::Sound);
    if !has_sound {
        if let Some(sound) = sound {
            match import_audio_file(dir, sound, AudioKind::Sound) {
                Ok(mut clip) => {
                    clip.name = "sfxmint-ui-app-open-32".into();
                    if settings.phase_end_sound_id.is_none() {
                        settings.phase_end_sound_id = Some(clip.id.clone());
                    }
                    if settings.phase_start_sound_id.is_none() {
                        settings.phase_start_sound_id = Some(clip.id.clone());
                    }
                    settings.clips.push(clip);
                    changed = true;
                }
                Err(err) => eprintln!("не удалось добавить звук по умолчанию: {err}"),
            }
        }
    }
    changed
}

pub fn import_audio_file(dir: &Path, source: &Path, kind: AudioKind) -> Result<AudioClip, String> {
    let meta = std::fs::metadata(source).map_err(|_| "Файл не найден".to_string())?;
    if !meta.is_file() {
        return Err("Нужен файл, а не папка".into());
    }
    if meta.len() == 0 {
        return Err("Файл пустой".into());
    }
    let ext = source
        .extension()
        .and_then(|ext| ext.to_str())
        .filter(|ext| is_audio_extension(ext))
        .ok_or_else(|| "Формат не поддерживается".to_string())?;
    let ext = ext.to_ascii_lowercase();
    let id = new_audio_id();
    let file_name = format!("{id}.{ext}");
    if !is_stored_audio_file(&file_name) {
        return Err("Не удалось сохранить файл".into());
    }
    let dest_dir = audio_dir(dir);
    std::fs::create_dir_all(&dest_dir).map_err(|err| err.to_string())?;
    std::fs::copy(source, dest_dir.join(&file_name)).map_err(|err| err.to_string())?;
    let stem = source
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(AudioClip {
        id,
        name: clean_audio_name(&stem),
        kind,
        file_name,
        repeats: 1,
        loop_playback: false,
    })
}

pub fn delete_audio_file(dir: &Path, file_name: &str) -> Result<(), String> {
    let path = clip_path(dir, file_name)?;
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

fn new_audio_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}{seq:x}")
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
        assert_eq!(load_history(&dir), vec![record.clone()]);

        let older = SessionRecord {
            started_at: "2026-10-01T10:00:00Z".into(),
            ended_at: "2026-10-01T11:00:00Z".into(),
            ..record.clone()
        };
        append_history(&dir, &older).unwrap();
        let kept = delete_history(&dir, None, Some("2026-11-01T00:00:00Z")).unwrap();
        assert_eq!(kept, vec![older.clone()]);
        append_history(&dir, &record).unwrap();
        let kept = delete_history(&dir, Some(&record.started_at), None).unwrap();
        assert_eq!(kept, vec![older]);
        assert!(delete_history(&dir, Some("missing"), None).is_err());
        assert!(delete_history(&dir, None, None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_copies_audio_and_delete_removes_it() {
        let dir = std::env::temp_dir().join(format!("disciplina-audio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let src_dir = dir.join("src");
        std::fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("rain.MP3");
        std::fs::write(&src, b"not-really").unwrap();
        let clip = import_audio_file(&dir, &src, AudioKind::Music).unwrap();
        assert_eq!(clip.kind, AudioKind::Music);
        assert_eq!(clip.name, "rain");
        assert!(!clip.loop_playback);
        assert_eq!(clip.repeats, 1);
        assert!(clip.file_name.ends_with(".mp3"));
        let stored = clip_path(&dir, &clip.file_name).unwrap();
        assert_eq!(std::fs::read(&stored).unwrap(), b"not-really");
        delete_audio_file(&dir, &clip.file_name).unwrap();
        assert!(!stored.exists());
        delete_audio_file(&dir, &clip.file_name).unwrap();

        let notes = src_dir.join("notes.txt");
        std::fs::write(&notes, b"x").unwrap();
        assert!(import_audio_file(&dir, &notes, AudioKind::Sound).is_err());
        assert!(clip_path(&dir, "../settings.json").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_library_receives_default_music_and_sound_once() {
        let dir = std::env::temp_dir().join(format!("disciplina-defaults-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        let music = src.join("rain.mp3");
        let sound = src.join("sfxmint-ui-app-open-32.wav");
        std::fs::write(&music, b"music").unwrap();
        std::fs::write(&sound, b"sound").unwrap();

        let mut settings = Settings::default();
        assert!(install_default_audio_from(
            &dir,
            &mut settings,
            Some(&music),
            Some(&sound)
        ));
        assert!(settings.continuous_music);
        assert_eq!(settings.clips.len(), 2);
        let music_clip = settings
            .clips
            .iter()
            .find(|clip| clip.kind == AudioKind::Music)
            .unwrap();
        assert!(music_clip.loop_playback);
        assert_eq!(music_clip.repeats, 0);
        assert_eq!(
            settings.work_music_id.as_deref(),
            Some(music_clip.id.as_str())
        );
        assert_eq!(
            settings.break_music_id.as_deref(),
            Some(music_clip.id.as_str())
        );
        let sound_clip = settings
            .clips
            .iter()
            .find(|clip| clip.kind == AudioKind::Sound)
            .unwrap();
        assert_eq!(sound_clip.repeats, 1);
        assert_eq!(
            settings.phase_end_sound_id.as_deref(),
            Some(sound_clip.id.as_str())
        );
        assert_eq!(
            settings.phase_start_sound_id.as_deref(),
            Some(sound_clip.id.as_str())
        );

        assert!(!install_default_audio_from(
            &dir,
            &mut settings,
            Some(&music),
            Some(&sound)
        ));
        assert_eq!(settings.clips.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
