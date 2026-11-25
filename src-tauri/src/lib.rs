mod engine;
mod monitor;
mod store;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};

use engine::{
    normalize_settings, Engine, Phase, SessionRecord, SessionSnapshot, Settings, Tick,
};

struct Runtime {
    engine: Mutex<Engine>,
    data_dir: PathBuf,
    session_started_at: Mutex<Option<String>>,
    reminder_shown: AtomicBool,
}

fn lock_engine(runtime: &Runtime) -> std::sync::MutexGuard<'_, Engine> {
    runtime.engine.lock().unwrap_or_else(|err| err.into_inner())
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

fn publish(app: &AppHandle, snap: &SessionSnapshot) {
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
fn get_settings(state: State<Runtime>) -> Settings {
    lock_engine(&state).settings()
}

#[tauri::command]
fn get_history(state: State<Runtime>) -> Vec<SessionRecord> {
    store::load_history(&state.data_dir)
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
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = normalize_settings(settings)?;
    let runtime = app.state::<Runtime>();
    store::save_settings(&runtime.data_dir, &settings)?;
    let snap = {
        let mut engine = lock_engine(&runtime);
        engine.apply_settings(settings.clone());
        engine.snapshot()
    };
    drop(runtime);
    publish(&app, &snap);
    Ok(settings)
}

fn install_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Открыть", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Пауза / Продолжить", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Стоп", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &stop, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main-tray")
        .tooltip("Дисциплина")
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
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let settings = store::load_settings(&dir);
            app.manage(Runtime {
                engine: Mutex::new(Engine::new(settings)),
                data_dir: dir,
                session_started_at: Mutex::new(None),
                reminder_shown: AtomicBool::new(false),
            });
            install_tray(app)?;
            install_window_behavior(app);
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("disciplina-monitor".into())
                .spawn(move || monitor_loop(handle))?;
            let snap = lock_engine(&app.state::<Runtime>()).snapshot();
            publish(app.handle(), &snap);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_settings,
            get_history,
            start_session,
            stop_session,
            pause_manual,
            resume_manual,
            skip_phase,
            save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
