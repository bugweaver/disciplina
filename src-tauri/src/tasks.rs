use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX_TASKS: usize = 40;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TaskScope {
    Session,
    Day,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Task {
    id: String,
    text: String,
    done: bool,
    scope: TaskScope,
    day: String,
    session: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaskFile {
    #[serde(default)]
    revision: u64,
    #[serde(default)]
    anchor_day: String,
    #[serde(default)]
    anchor_session: u32,
    #[serde(default)]
    tasks: Vec<Task>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskBoard {
    pub revision: u64,
    pub day: String,
    pub session: u32,
    pub session_tasks: Vec<TaskView>,
    pub day_tasks: Vec<TaskView>,
}

pub fn local_day() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn load(dir: &Path) -> TaskFile {
    let Some(text) = std::fs::read_to_string(dir.join("tasks.json")).ok() else {
        return TaskFile::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(dir: &Path, file: &TaskFile) -> Result<(), String> {
    let path = dir.join("tasks.json");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let json = serde_json::to_string_pretty(file).map_err(|err| err.to_string())?;
    std::fs::write(path, json + "\n").map_err(|err| err.to_string())
}

pub fn needs_sync(file: &TaskFile, today: &str, session: u32) -> bool {
    file.anchor_day.is_empty() || file.anchor_day != today || file.anchor_session != session
}

/// Open session tasks follow the cycle on screen. A checked session task stays
/// on the cycle where it was checked and leaves the list when that number changes.
/// An unchecked day task stays on the next local day.
pub fn sync(file: &mut TaskFile, today: &str, session: u32) -> bool {
    if !needs_sync(file, today, session) {
        return false;
    }
    let establishing = file.anchor_day.is_empty();
    let day_changed = !establishing && file.anchor_day != today;
    let session_changed = !establishing && file.anchor_session != session;
    if !establishing {
        file.tasks.retain(|task| match task.scope {
            TaskScope::Session => !(task.done && (session_changed || task.day != today)),
            TaskScope::Day => !(task.done && task.day != today),
        });
    }
    for task in &mut file.tasks {
        if task.done {
            continue;
        }
        if task.scope == TaskScope::Session && (establishing || session_changed || day_changed) {
            task.day = today.to_string();
            task.session = session;
        } else if task.scope == TaskScope::Day && (establishing || day_changed) {
            task.day = today.to_string();
        }
    }
    file.anchor_day = today.to_string();
    file.anchor_session = session;
    file.revision = file.revision.saturating_add(1);
    true
}

pub fn task_board(file: &TaskFile, today: &str, session: u32) -> TaskBoard {
    let mut session_tasks = Vec::new();
    let mut day_tasks = Vec::new();
    for task in &file.tasks {
        if task.day != today {
            continue;
        }
        let view = TaskView {
            id: task.id.clone(),
            text: task.text.clone(),
            done: task.done,
        };
        match task.scope {
            TaskScope::Session if task.session == session => session_tasks.push(view),
            TaskScope::Day => day_tasks.push(view),
            TaskScope::Session => {}
        }
    }
    TaskBoard {
        revision: file.revision,
        day: today.to_string(),
        session,
        session_tasks,
        day_tasks,
    }
}

pub fn insert(
    file: &mut TaskFile,
    scope: TaskScope,
    text: &str,
    today: &str,
    session: u32,
) -> Result<(), String> {
    let text = clean_task_text(text)?;
    let count = file
        .tasks
        .iter()
        .filter(|task| {
            task.scope == scope
                && task.day == today
                && (scope == TaskScope::Day || task.session == session)
        })
        .count();
    if count >= MAX_TASKS {
        return Err(match scope {
            TaskScope::Session => "На сессию можно добавить не больше 40 задач".into(),
            TaskScope::Day => "На день можно добавить не больше 40 задач".into(),
        });
    }
    file.tasks.push(Task {
        id: new_task_id(),
        text,
        done: false,
        scope,
        day: today.to_string(),
        session,
    });
    file.revision = file.revision.saturating_add(1);
    Ok(())
}

pub fn set_done(file: &mut TaskFile, id: &str, done: bool) -> Result<(), String> {
    let Some(task) = file.tasks.iter_mut().find(|task| task.id == id) else {
        return Err("Задача не найдена".into());
    };
    if task.done == done {
        return Ok(());
    }
    task.done = done;
    file.revision = file.revision.saturating_add(1);
    Ok(())
}

pub fn remove(file: &mut TaskFile, id: &str) -> Result<(), String> {
    let before = file.tasks.len();
    file.tasks.retain(|task| task.id != id);
    if file.tasks.len() == before {
        return Err("Задача не найдена".into());
    }
    file.revision = file.revision.saturating_add(1);
    Ok(())
}

fn clean_task_text(text: &str) -> Result<String, String> {
    let visible: String = text.chars().filter(|ch| !ch.is_control()).collect();
    let cleaned = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err("Введите задачу".into());
    }
    if cleaned.chars().count() > 200 {
        return Err("Задача длиннее 200 символов".into());
    }
    Ok(cleaned)
}

fn new_task_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}{seq:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(tasks: &[TaskView]) -> Vec<&str> {
        tasks.iter().map(|task| task.text.as_str()).collect()
    }

    #[test]
    fn open_session_task_moves_and_checked_one_stays_behind() {
        let mut file = TaskFile::default();
        assert!(sync(&mut file, "2026-12-11", 1));
        insert(&mut file, TaskScope::Session, "глава", "2026-12-11", 1).unwrap();
        insert(&mut file, TaskScope::Session, "схема", "2026-12-11", 1).unwrap();
        let done_id = file.tasks[1].id.clone();
        set_done(&mut file, &done_id, true).unwrap();
        insert(&mut file, TaskScope::Day, "отчёт", "2026-12-11", 1).unwrap();

        assert!(!sync(&mut file, "2026-12-11", 1));
        let board = task_board(&file, "2026-12-11", 1);
        assert_eq!(texts(&board.session_tasks), vec!["глава", "схема"]);
        assert!(board.session_tasks[1].done);
        assert_eq!(texts(&board.day_tasks), vec!["отчёт"]);

        assert!(sync(&mut file, "2026-12-11", 2));
        let board = task_board(&file, "2026-12-11", 2);
        assert_eq!(board.session, 2);
        assert_eq!(texts(&board.session_tasks), vec!["глава"]);
        assert!(!board.session_tasks[0].done);
        assert_eq!(
            file.tasks
                .iter()
                .find(|task| task.text == "глава")
                .unwrap()
                .session,
            2
        );
        assert!(!file.tasks.iter().any(|task| task.text == "схема"));
        assert_eq!(texts(&board.day_tasks), vec!["отчёт"]);

        insert(&mut file, TaskScope::Session, "правка", "2026-12-11", 2).unwrap();
        let edit_id = file
            .tasks
            .iter()
            .find(|task| task.text == "правка")
            .unwrap()
            .id
            .clone();
        set_done(&mut file, &edit_id, true).unwrap();
        assert!(sync(&mut file, "2026-12-11", 1));
        let board = task_board(&file, "2026-12-11", 1);
        assert_eq!(texts(&board.session_tasks), vec!["глава"]);
        assert_eq!(
            file.tasks
                .iter()
                .find(|task| task.text == "глава")
                .unwrap()
                .session,
            1
        );
        assert_eq!(texts(&board.day_tasks), vec!["отчёт"]);
    }

    #[test]
    fn unfinished_day_task_moves_to_the_next_day() {
        let mut file = TaskFile::default();
        sync(&mut file, "2026-12-11", 2);
        insert(&mut file, TaskScope::Day, "отчёт", "2026-12-11", 2).unwrap();
        insert(&mut file, TaskScope::Day, "звонок", "2026-12-11", 2).unwrap();
        let call_id = file
            .tasks
            .iter()
            .find(|task| task.text == "звонок")
            .unwrap()
            .id
            .clone();
        set_done(&mut file, &call_id, true).unwrap();
        insert(&mut file, TaskScope::Session, "глава", "2026-12-11", 2).unwrap();
        insert(&mut file, TaskScope::Session, "готово", "2026-12-11", 2).unwrap();
        let done_id = file
            .tasks
            .iter()
            .find(|task| task.text == "готово")
            .unwrap()
            .id
            .clone();
        set_done(&mut file, &done_id, true).unwrap();

        assert!(sync(&mut file, "2026-12-12", 1));
        let board = task_board(&file, "2026-12-12", 1);
        assert_eq!(texts(&board.day_tasks), vec!["отчёт"]);
        assert!(!board.day_tasks[0].done);
        assert_eq!(texts(&board.session_tasks), vec!["глава"]);
        assert_eq!(
            file.tasks
                .iter()
                .find(|task| task.text == "глава")
                .unwrap()
                .session,
            1
        );
    }

    #[test]
    fn first_sync_keeps_a_checked_task() {
        let mut file = TaskFile::default();
        insert(&mut file, TaskScope::Session, "черновик", "2026-12-11", 1).unwrap();
        let id = file.tasks[0].id.clone();
        set_done(&mut file, &id, true).unwrap();
        assert!(sync(&mut file, "2026-12-11", 1));
        assert_eq!(file.anchor_day, "2026-12-11");
        assert_eq!(file.anchor_session, 1);
        assert_eq!(task_board(&file, "2026-12-11", 1).session_tasks.len(), 1);
        assert!(!needs_sync(&file, "2026-12-11", 1));
    }

    #[test]
    fn rejects_blank_long_and_too_many_tasks() {
        let mut file = TaskFile::default();
        assert!(insert(&mut file, TaskScope::Session, "   ", "2026-12-11", 1).is_err());
        assert!(insert(&mut file, TaskScope::Session, "\n\t", "2026-12-11", 1).is_err());
        insert(
            &mut file,
            TaskScope::Session,
            "  одна   две \n три\u{0001}  ",
            "2026-12-11",
            1,
        )
        .unwrap();
        assert_eq!(file.tasks[0].text, "одна две три");
        assert!(
            insert(
                &mut file,
                TaskScope::Session,
                &"я".repeat(200),
                "2026-12-11",
                1
            )
            .is_ok()
        );
        assert!(
            insert(
                &mut file,
                TaskScope::Session,
                &"я".repeat(201),
                "2026-12-11",
                1
            )
            .is_err()
        );
        file.tasks.clear();
        for index in 0..MAX_TASKS {
            insert(
                &mut file,
                TaskScope::Session,
                &format!("задача {index}"),
                "2026-12-11",
                1,
            )
            .unwrap();
        }
        assert!(insert(&mut file, TaskScope::Session, "ещё", "2026-12-11", 1).is_err());
        insert(&mut file, TaskScope::Day, "дневная", "2026-12-11", 1).unwrap();
        assert_eq!(task_board(&file, "2026-12-11", 1).day_tasks.len(), 1);
        let id = file.tasks[0].id.clone();
        remove(&mut file, &id).unwrap();
        assert!(remove(&mut file, &id).is_err());
        assert!(set_done(&mut file, "missing", true).is_err());
        assert!(file.tasks.iter().any(|task| task.text == "дневная"));
    }

    #[test]
    fn task_file_roundtrip() {
        let mut file = TaskFile::default();
        sync(&mut file, "2026-12-11", 1);
        insert(&mut file, TaskScope::Day, "отчёт", "2026-12-11", 1).unwrap();
        let json = serde_json::to_string(&file).unwrap();
        let loaded: TaskFile = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, file);
        let empty: TaskFile = serde_json::from_str("{}").unwrap();
        assert!(empty.tasks.is_empty());
        assert!(empty.anchor_day.is_empty());

        let dir = std::env::temp_dir().join(format!("disciplina-tasks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&dir).tasks.is_empty());
        save(&dir, &file).unwrap();
        assert_eq!(load(&dir), file);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
