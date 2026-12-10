mod engine;
mod monitor;
mod store;
mod tasks;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, Emitter, Manager, State, WebviewWindowBuilder, WindowEvent,
    menu::{Menu, MenuItem},
    path::BaseDirectory,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

#[cfg(target_os = "macos")]
use tauri::menu::{PredefinedMenuItem, Submenu};

use engine::{
    AudioKind, Engine, Phase, SessionRecord, SessionSnapshot, Settings, Tick, normalize_settings,
};

struct Runtime {
    engine: Mutex<Engine>,
    data_dir: PathBuf,
    session_started_at: Mutex<Option<String>>,
    reminder_shown: AtomicBool,
    tasks: Mutex<tasks::TaskFile>,
}

fn lock_engine(runtime: &Runtime) -> std::sync::MutexGuard<'_, Engine> {
    runtime.engine.lock().unwrap_or_else(|err| err.into_inner())
}

fn lock_tasks(runtime: &Runtime) -> std::sync::MutexGuard<'_, tasks::TaskFile> {
    runtime.tasks.lock().unwrap_or_else(|err| err.into_inner())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn sync_reminder(app: &AppHandle, visible: bool) {
    let runtime = app.state::<Runtime>();
    if runtime.reminder_shown.load(Ordering::SeqCst) == visible {
        return;
    }
    let Some(window) = app.get_webview_window("reminder") else {
        return;
    };
    let result = if visible {
        let _ = window.center();
        window.show()
    } else {
        window.hide()
    };
    if result.is_ok() {
        runtime.reminder_shown.store(visible, Ordering::SeqCst);
    }
}

fn sync_saved_tasks(runtime: &Runtime, session: u32) -> Result<Option<tasks::TaskBoard>, String> {
    let mut file = lock_tasks(runtime);
    let today = tasks::local_day();
    if !tasks::needs_sync(&file, &today, session) {
        return Ok(None);
    }
    let backup = file.clone();
    tasks::sync(&mut file, &today, session);
    if let Err(err) = tasks::save(&runtime.data_dir, &file) {
        *file = backup;
        return Err(err);
    }
    Ok(Some(tasks::task_board(&file, &today, session)))
}

fn mutate_tasks<F>(runtime: &Runtime, mutate: F) -> Result<tasks::TaskBoard, String>
where
    F: FnOnce(&mut tasks::TaskFile, &str, u32) -> Result<(), String>,
{
    let engine = lock_engine(runtime);
    let session = engine.snapshot().cycle_index;
    let mut file = lock_tasks(runtime);
    let today = tasks::local_day();
    let backup = file.clone();
    tasks::sync(&mut file, &today, session);
    if let Err(err) = mutate(&mut file, &today, session) {
        *file = backup;
        return Err(err);
    }
    if *file != backup {
        if let Err(err) = tasks::save(&runtime.data_dir, &file) {
            *file = backup;
            return Err(err);
        }
    }
    Ok(tasks::task_board(&file, &today, session))
}

fn publish(app: &AppHandle, snap: &SessionSnapshot) {
    let runtime = app.state::<Runtime>();
    // The live cycle is read under the engine lock so a stale tick cannot
    // move tasks onto a session the timer has already left.
    let rolled = {
        let engine = lock_engine(&runtime);
        let session = engine.snapshot().cycle_index;
        sync_saved_tasks(&runtime, session)
    };
    drop(runtime);
    match rolled {
        Ok(Some(board)) => {
            let _ = app.emit("session://tasks", &board);
        }
        Ok(None) => {}
        Err(err) => eprintln!("не удалось сохранить задачи: {err}"),
    }
    let _ = app.emit("session://state", snap);
    sync_reminder(app, snap.reminder_visible);
}

fn stop_session_inner(app: &AppHandle) -> Result<SessionRecord, String> {
    let runtime = app.state::<Runtime>();
    let record = {
        let mut engine = lock_engine(&runtime);
        let summary = engine.stop()?;
        let started_at = runtime
            .session_started_at
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
            .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
        let record =
            SessionRecord::from_summary(started_at, chrono::Utc::now().to_rfc3339(), summary);
        if let Err(err) = store::append_history(&runtime.data_dir, &record) {
            eprintln!("не удалось сохранить историю: {err}");
        }
        record
    };
    let snap = lock_engine(&runtime).snapshot();
    drop(runtime);
    let _ = app.emit("session://summary", &record);
    publish(app, &snap);
    Ok(record)
}

fn toggle_pause(app: &AppHandle) {
    let runtime = app.state::<Runtime>();
    let snap = {
        let mut engine = lock_engine(&runtime);
        if engine.snapshot().phase == Phase::Ready {
            return;
        }
        if engine.snapshot().pause == Some(engine::PauseReason::Manual) {
            let _ = engine.resume_manual();
        } else {
            let _ = engine.pause_manual();
        }
        engine.snapshot()
    };
    drop(runtime);
    publish(app, &snap);
}

#[tauri::command]
fn get_state(state: State<Runtime>) -> SessionSnapshot {
    lock_engine(&state).snapshot()
}

#[tauri::command]
fn get_tasks(state: State<Runtime>) -> Result<tasks::TaskBoard, String> {
    let engine = lock_engine(&state);
    let session = engine.snapshot().cycle_index;
    if let Some(board) = sync_saved_tasks(&state, session)? {
        return Ok(board);
    }
    let file = lock_tasks(&state);
    Ok(tasks::task_board(&file, &tasks::local_day(), session))
}

#[tauri::command]
fn add_task(
    app: AppHandle,
    scope: tasks::TaskScope,
    text: String,
) -> Result<tasks::TaskBoard, String> {
    let runtime = app.state::<Runtime>();
    let board = mutate_tasks(&runtime, |file, today, session| {
        tasks::insert(file, scope, &text, today, session)
    })?;
    drop(runtime);
    let _ = app.emit("session://tasks", &board);
    Ok(board)
}

#[tauri::command]
fn set_task_done(app: AppHandle, id: String, done: bool) -> Result<tasks::TaskBoard, String> {
    let runtime = app.state::<Runtime>();
    let board = mutate_tasks(&runtime, |file, _, _| tasks::set_done(file, &id, done))?;
    drop(runtime);
    let _ = app.emit("session://tasks", &board);
    Ok(board)
}

#[tauri::command]
fn delete_task(app: AppHandle, id: String) -> Result<tasks::TaskBoard, String> {
    let runtime = app.state::<Runtime>();
    let board = mutate_tasks(&runtime, |file, _, _| tasks::remove(file, &id))?;
    drop(runtime);
    let _ = app.emit("session://tasks", &board);
    Ok(board)
}

#[tauri::command]
fn get_settings(state: State<Runtime>) -> Settings {
    lock_engine(&state).settings()
}

#[tauri::command]
fn get_history(state: State<Runtime>) -> Vec<SessionRecord> {
    store::load_history(&state.data_dir)
}

#[tauri::command]
fn delete_history(
    state: State<Runtime>,
    started_at: Option<String>,
    since: Option<String>,
) -> Result<Vec<SessionRecord>, String> {
    store::delete_history(&state.data_dir, started_at.as_deref(), since.as_deref())
}

#[tauri::command]
fn start_session(app: AppHandle) -> Result<SessionSnapshot, String> {
    let runtime = app.state::<Runtime>();
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.start()?;
        *runtime
            .session_started_at
            .lock()
            .unwrap_or_else(|err| err.into_inner()) = Some(chrono::Utc::now().to_rfc3339());
        engine.snapshot()
    };
    drop(runtime);
    publish(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn stop_session(app: AppHandle) -> Result<SessionRecord, String> {
    stop_session_inner(&app)
}

#[tauri::command]
fn pause_manual(app: AppHandle) -> Result<SessionSnapshot, String> {
    let runtime = app.state::<Runtime>();
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.pause_manual()?;
        engine.snapshot()
    };
    drop(runtime);
    publish(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn resume_manual(app: AppHandle) -> Result<SessionSnapshot, String> {
    let runtime = app.state::<Runtime>();
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.resume_manual()?;
        engine.snapshot()
    };
    drop(runtime);
    publish(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn skip_phase(app: AppHandle) -> Result<SessionSnapshot, String> {
    let runtime = app.state::<Runtime>();
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.skip_phase()?;
        engine.snapshot()
    };
    drop(runtime);
    publish(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn continue_phase(app: AppHandle) -> Result<SessionSnapshot, String> {
    let runtime = app.state::<Runtime>();
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.continue_phase()?;
        engine.snapshot()
    };
    drop(runtime);
    publish(&app, &snap);
    Ok(snap)
}

fn commit_settings(app: &AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = normalize_settings(settings)?;
    let runtime = app.state::<Runtime>();
    store::save_settings(&runtime.data_dir, &settings)?;
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.apply_settings(settings.clone());
        engine.snapshot()
    };
    drop(runtime);
    let _ = app.emit("session://settings", &settings);
    publish(app, &snap);
    Ok(settings)
}

fn clear_audio_id(slot: &mut Option<String>, id: &str) {
    if slot.as_deref() == Some(id) {
        *slot = None;
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    commit_settings(&app, settings)
}

#[tauri::command]
fn import_audio(app: AppHandle, path: String, kind: AudioKind) -> Result<Settings, String> {
    let (mut settings, clip) = {
        let runtime = app.state::<Runtime>();
        let settings = lock_engine(&runtime).settings();
        let source = PathBuf::from(&path);
        let clip = store::import_audio_file(&runtime.data_dir, &source, kind)?;
        (settings, clip)
    };
    settings.clips.push(clip.clone());
    match commit_settings(&app, settings) {
        Ok(settings) => Ok(settings),
        Err(err) => {
            let runtime = app.state::<Runtime>();
            let _ = store::delete_audio_file(&runtime.data_dir, &clip.file_name);
            Err(err)
        }
    }
}

#[tauri::command]
fn delete_audio(app: AppHandle, id: String) -> Result<Settings, String> {
    let (settings, file_name) = {
        let runtime = app.state::<Runtime>();
        let mut settings = lock_engine(&runtime).settings();
        let Some(index) = settings.clips.iter().position(|clip| clip.id == id) else {
            return Err("Запись не найдена".into());
        };
        let clip = settings.clips.remove(index);
        clear_audio_id(&mut settings.work_music_id, &id);
        clear_audio_id(&mut settings.break_music_id, &id);
        clear_audio_id(&mut settings.phase_end_sound_id, &id);
        clear_audio_id(&mut settings.phase_start_sound_id, &id);
        clear_audio_id(&mut settings.reminder_sound_id, &id);
        (settings, clip.file_name)
    };
    {
        let runtime = app.state::<Runtime>();
        store::delete_audio_file(&runtime.data_dir, &file_name)?;
    }
    commit_settings(&app, settings)
}

#[tauri::command]
fn audio_path(state: State<Runtime>, file_name: String) -> Result<String, String> {
    let settings = lock_engine(&state).settings();
    if !settings
        .clips
        .iter()
        .any(|clip| clip.file_name == file_name)
    {
        return Err("Файл не найден".into());
    }
    let path = store::clip_path(&state.data_dir, &file_name)?;
    if !path.is_file() {
        return Err("Файл не найден".into());
    }
    Ok(path.to_string_lossy().into_owned())
}

fn install_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Открыть", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Пауза / Продолжить", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Стоп", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &stop, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main-tray")
        .tooltip("Disciplina")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "toggle" => toggle_pause(app),
            "stop" => {
                let _ = stop_session_inner(app);
                show_main(app);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn install_window_behavior(app: &tauri::App) {
    if let Some(window) = app.get_webview_window("main") {
        let handle = app.handle().clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(main) = handle.get_webview_window("main") {
                    let _ = main.hide();
                }
            }
        });
    }
    if let Some(window) = app.get_webview_window("reminder") {
        let handle = app.handle().clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                handle
                    .state::<Runtime>()
                    .reminder_shown
                    .store(false, Ordering::SeqCst);
                if let Some(reminder) = handle.get_webview_window("reminder") {
                    let _ = reminder.hide();
                }
            }
        });
    }
}

fn bundled_audio(app: &tauri::App, file_name: &str) -> Option<PathBuf> {
    let root = app.path().resource_dir().ok()?;
    let candidates = [
        root.join("defaults").join(file_name),
        root.join("resources").join(file_name),
        root.join(file_name),
    ];
    if let Some(path) = candidates.iter().find(|path| path.is_file()) {
        return Some(path.clone());
    }
    if let Ok(path) = app
        .path()
        .resolve(format!("resources/{file_name}"), BaseDirectory::Resource)
    {
        if path.is_file() {
            return Some(path);
        }
    }
    eprintln!(
        "файл по умолчанию не найден: {}",
        root.join(file_name).display()
    );
    None
}

fn monitor_loop(app: AppHandle) {
    let mut last = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(1_000));
        let elapsed = u64::try_from(last.elapsed().as_millis()).unwrap_or(u64::MAX);
        last = Instant::now();
        let captured = monitor::capture(std::process::id());
        let snap = {
            let runtime = app.state::<Runtime>();
            let mut engine = lock_engine(&runtime);
            engine.on_tick(Tick {
                elapsed_ms: elapsed,
                idle_ms: captured.idle_ms,
                foreground: captured.foreground,
            });
            engine.snapshot()
        };
        publish(&app, &snap);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let mut settings = store::load_settings(&dir);
            let music = bundled_audio(app, "default-rain.mp3");
            let sound = bundled_audio(app, "default-phase.wav");
            if store::install_default_audio_from(
                &dir,
                &mut settings,
                music.as_deref(),
                sound.as_deref(),
            ) {
                if let Err(err) = store::save_settings(&dir, &settings) {
                    eprintln!("не удалось сохранить звуки по умолчанию: {err}");
                }
            }
            app.manage(Runtime {
                engine: Mutex::new(Engine::new(settings)),
                data_dir: dir.clone(),
                session_started_at: Mutex::new(None),
                reminder_shown: AtomicBool::new(false),
                tasks: Mutex::new(tasks::load(&dir)),
            });
            install_tray(app)?;
            #[cfg(target_os = "macos")]
            install_macos_menu(app)?;
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("disciplina-monitor".into())
                .spawn(move || monitor_loop(handle))?;
            // Windows are created after state is registered. Tauri otherwise opens
            // them first, and the page can call get_state before manage().
            let windows = app.config().app.windows.clone();
            for config in &windows {
                WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
            }
            install_window_behavior(app);
            monitor::prepare();
            let snap = lock_engine(&app.state::<Runtime>()).snapshot();
            publish(app.handle(), &snap);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_tasks,
            add_task,
            set_task_done,
            delete_task,
            get_settings,
            get_history,
            delete_history,
            start_session,
            stop_session,
            pause_manual,
            resume_manual,
            skip_phase,
            continue_phase,
            save_settings,
            import_audio,
            delete_audio,
            audio_path
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show_main(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

#[cfg(target_os = "macos")]
fn install_macos_menu(app: &tauri::App) -> tauri::Result<()> {
    let handle = app.handle();
    let about = PredefinedMenuItem::about(handle, Some("О программе"), None)?;
    let hide = PredefinedMenuItem::hide(handle, Some("Скрыть"))?;
    let hide_others = PredefinedMenuItem::hide_others(handle, Some("Скрыть остальные"))?;
    let show_all = PredefinedMenuItem::show_all(handle, Some("Показать все"))?;
    let quit = PredefinedMenuItem::quit(handle, Some("Выход"))?;
    let app_sep_a = PredefinedMenuItem::separator(handle)?;
    let app_sep_b = PredefinedMenuItem::separator(handle)?;
    let app_menu = Submenu::with_items(
        handle,
        "Disciplina",
        true,
        &[
            &about,
            &app_sep_a,
            &hide,
            &hide_others,
            &show_all,
            &app_sep_b,
            &quit,
        ],
    )?;
    let undo = PredefinedMenuItem::undo(handle, Some("Отменить"))?;
    let redo = PredefinedMenuItem::redo(handle, Some("Повторить"))?;
    let cut = PredefinedMenuItem::cut(handle, Some("Вырезать"))?;
    let copy = PredefinedMenuItem::copy(handle, Some("Скопировать"))?;
    let paste = PredefinedMenuItem::paste(handle, Some("Вставить"))?;
    let select_all = PredefinedMenuItem::select_all(handle, Some("Выделить всё"))?;
    let edit_sep_a = PredefinedMenuItem::separator(handle)?;
    let edit_sep_b = PredefinedMenuItem::separator(handle)?;
    let edit = Submenu::with_items(
        handle,
        "Правка",
        true,
        &[
            &undo,
            &redo,
            &edit_sep_a,
            &cut,
            &copy,
            &paste,
            &edit_sep_b,
            &select_all,
        ],
    )?;
    let minimize = PredefinedMenuItem::minimize(handle, Some("Свернуть"))?;
    let close_window = PredefinedMenuItem::close_window(handle, Some("Закрыть"))?;
    let bring_front =
        PredefinedMenuItem::bring_all_to_front(handle, Some("Все окна на передний план"))?;
    let window_sep = PredefinedMenuItem::separator(handle)?;
    let window = Submenu::with_items(
        handle,
        "Окно",
        true,
        &[&minimize, &close_window, &window_sep, &bring_front],
    )?;
    app.set_menu(Menu::with_items(handle, &[&app_menu, &edit, &window])?)?;
    Ok(())
}
