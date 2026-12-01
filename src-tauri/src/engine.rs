use serde::{Deserialize, Serialize};

/// Gaps longer than this are sleep or a stalled debugger, so the tick is dropped.
const MAX_TICK_MS: u64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Ready,
    Working,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PauseReason {
    Manual,
    Idle,
    Blacklist,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSample {
    pub exe: String,
    pub title: String,
    pub is_self: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tick {
    pub elapsed_ms: u64,
    pub idle_ms: u64,
    pub foreground: WindowSample,
}

pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "wav", "ogg", "m4a", "aac", "flac", "webm"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AudioKind {
    Music,
    Sound,
}

/// `repeats` is how many times a clip plays. `0` means it plays until stopped.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", from = "AudioClipDe")]
pub struct AudioClip {
    pub id: String,
    pub name: String,
    pub kind: AudioKind,
    pub file_name: String,
    pub repeats: u32,
    #[serde(rename = "loop")]
    pub loop_playback: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AudioClipDe {
    id: String,
    name: String,
    kind: AudioKind,
    file_name: String,
    #[serde(default)]
    repeats: Option<u32>,
    #[serde(default, rename = "loop")]
    loop_playback: bool,
}

impl From<AudioClipDe> for AudioClip {
    fn from(raw: AudioClipDe) -> Self {
        let repeats = match raw.repeats {
            Some(0) => 0,
            Some(count) => count.clamp(1, 99),
            None if raw.loop_playback => 0,
            None => 1,
        };
        Self {
            id: raw.id,
            name: raw.name,
            kind: raw.kind,
            file_name: raw.file_name,
            repeats,
            loop_playback: repeats == 0,
        }
    }
}

fn sync_repeats(repeats: u32) -> (u32, bool) {
    let repeats = repeats.min(99);
    (repeats, repeats == 0)
}

fn default_volume() -> u8 {
    80
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub work_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub cycles_before_long_break: u32,
    pub idle_threshold_seconds: u64,
    #[serde(default = "default_true")]
    pub pause_on_idle: bool,
    pub processes: Vec<String>,
    pub title_keywords: Vec<String>,
    #[serde(default)]
    pub clips: Vec<AudioClip>,
    #[serde(default)]
    pub work_music_id: Option<String>,
    #[serde(default)]
    pub break_music_id: Option<String>,
    #[serde(default)]
    pub phase_end_sound_id: Option<String>,
    #[serde(default)]
    pub phase_start_sound_id: Option<String>,
    #[serde(default)]
    pub reminder_sound_id: Option<String>,
    #[serde(default = "default_volume")]
    pub volume: u8,
    #[serde(default)]
    pub continuous_music: bool,
    #[serde(default = "default_true")]
    pub long_breaks: bool,
    #[serde(default = "default_true")]
    pub auto_advance: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            work_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            cycles_before_long_break: 4,
            idle_threshold_seconds: 180,
            pause_on_idle: true,
            processes: vec![
                "steam.exe".into(),
                "steamwebhelper.exe".into(),
                "epicgameslauncher.exe".into(),
                "discord.exe".into(),
                "telegram.exe".into(),
                "vk.exe".into(),
                "battle.net.exe".into(),
                "riotclientservices.exe".into(),
                "galaxyclient.exe".into(),
            ],
            title_keywords: vec![
                "youtube".into(),
                "twitch".into(),
                "instagram".into(),
                "tiktok".into(),
                "vk.com".into(),
                "twitter".into(),
            ],
            clips: Vec::new(),
            work_music_id: None,
            break_music_id: None,
            phase_end_sound_id: None,
            phase_start_sound_id: None,
            reminder_sound_id: None,
            volume: default_volume(),
            continuous_music: false,
            long_breaks: true,
            auto_advance: true,
        }
    }
}

pub fn is_audio_extension(ext: &str) -> bool {
    let ext = ext.to_ascii_lowercase();
    AUDIO_EXTENSIONS.contains(&ext.as_str())
}

/// Stored names are `{hex id}.{lowercase ext}` so a settings file cannot point outside `audio/`.
pub fn is_stored_audio_file(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && stem.bytes().all(|byte| byte.is_ascii_hexdigit())
        && !ext.bytes().any(|byte| byte.is_ascii_uppercase())
        && is_audio_extension(ext)
        && !name.contains(['/', '\\'])
}

pub fn clean_audio_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|ch| !ch.is_control()).collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "Аудио".to_string()
    } else {
        cleaned.chars().take(120).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Distraction {
    pub reason: PauseReason,
    pub app: String,
    pub title: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppTotal {
    pub app: String,
    pub duration_ms: u64,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub pure_work_ms: u64,
    pub paused_ms: u64,
    pub break_ms: u64,
    pub completed_pomodoros: u32,
    pub distractions: Vec<Distraction>,
    pub apps: Vec<AppTotal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub started_at: String,
    pub ended_at: String,
    pub pure_work_ms: u64,
    pub paused_ms: u64,
    pub break_ms: u64,
    pub completed_pomodoros: u32,
    pub distractions: Vec<Distraction>,
    pub apps: Vec<AppTotal>,
}

impl SessionRecord {
    pub fn from_summary(started_at: String, ended_at: String, summary: SessionSummary) -> Self {
        Self {
            started_at,
            ended_at,
            pure_work_ms: summary.pure_work_ms,
            paused_ms: summary.paused_ms,
            break_ms: summary.break_ms,
            completed_pomodoros: summary.completed_pomodoros,
            distractions: summary.distractions,
            apps: summary.apps,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub phase: Phase,
    pub running: bool,
    pub remaining_ms: u64,
    pub phase_total_ms: u64,
    pub pause: Option<PauseReason>,
    pub pause_app: String,
    pub pause_title: String,
    pub completed_pomodoros: u32,
    pub cycle_index: u32,
    pub cycles_in_set: u32,
    pub pure_work_ms: u64,
    pub paused_ms: u64,
    pub break_ms: u64,
    pub reminder_visible: bool,
    pub awaiting_next: bool,
}

#[derive(Clone, Copy)]
struct Durations {
    work_ms: u64,
    short_ms: u64,
    long_ms: u64,
    cycles: u32,
}

impl Durations {
    fn from_settings(settings: &Settings) -> Self {
        Self {
            work_ms: settings.work_minutes as u64 * 60_000,
            short_ms: settings.short_break_minutes as u64 * 60_000,
            long_ms: settings.long_break_minutes as u64 * 60_000,
            cycles: settings.cycles_before_long_break.max(1),
        }
    }
}

struct ExternalWindow {
    exe: String,
    title: String,
}

struct OpenDistraction {
    reason: PauseReason,
    app: String,
    title: String,
    duration_ms: u64,
}

pub struct Engine {
    settings: Settings,
    durations: Durations,
    phase: Phase,
    remaining_ms: u64,
    completed_work_cycles: u32,
    pause: Option<PauseReason>,
    manual: bool,
    last_external: Option<ExternalWindow>,
    last_tick: Option<Tick>,
    open_distraction: Option<OpenDistraction>,
    distractions: Vec<Distraction>,
    pure_work_ms: u64,
    paused_ms: u64,
    break_ms: u64,
    awaiting_next: bool,
}

impl Engine {
    pub fn new(settings: Settings) -> Self {
        let durations = Durations::from_settings(&settings);
        let remaining_ms = durations.work_ms;
        Self {
            settings,
            durations,
            phase: Phase::Ready,
            remaining_ms,
            completed_work_cycles: 0,
            pause: None,
            manual: false,
            last_external: None,
            last_tick: None,
            open_distraction: None,
            distractions: Vec::new(),
            pure_work_ms: 0,
            paused_ms: 0,
            break_ms: 0,
            awaiting_next: false,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.phase != Phase::Ready {
            return Err("Сессия уже идёт".into());
        }
        self.clear_counters();
        self.phase = Phase::Working;
        self.remaining_ms = self.durations.work_ms;
        self.pause = None;
        self.manual = false;
        self.awaiting_next = false;
        Ok(())
    }

    pub fn stop(&mut self) -> Result<SessionSummary, String> {
        if self.phase == Phase::Ready {
            return Err("Сессия не запущена".into());
        }
        self.close_distraction();
        let summary = self.build_summary();
        self.clear_counters();
        self.phase = Phase::Ready;
        self.pause = None;
        self.manual = false;
        self.awaiting_next = false;
        self.remaining_ms = self.durations.work_ms;
        Ok(summary)
    }

    pub fn pause_manual(&mut self) -> Result<(), String> {
        if self.phase == Phase::Ready {
            return Err("Сессия не запущена".into());
        }
        if self.awaiting_next {
            return Ok(());
        }
        if !self.manual {
            self.close_distraction();
            self.manual = true;
            self.pause = Some(PauseReason::Manual);
        }
        Ok(())
    }

    pub fn resume_manual(&mut self) -> Result<(), String> {
        if self.phase == Phase::Ready {
            return Err("Сессия не запущена".into());
        }
        if self.manual {
            self.manual = false;
            if self.pause == Some(PauseReason::Manual) {
                self.pause = None;
            }
            self.replay_last_sample();
        }
        Ok(())
    }

    pub fn skip_phase(&mut self) -> Result<(), String> {
        if self.phase == Phase::Ready {
            return Err("Сессия не запущена".into());
        }
        self.close_distraction();
        self.manual = false;
        self.pause = None;
        if self.awaiting_next {
            return self.continue_phase();
        }
        match self.phase {
            Phase::Working => self.finish_work(true),
            Phase::ShortBreak | Phase::LongBreak => self.begin_work(),
            Phase::Ready => unreachable!(),
        }
        Ok(())
    }

    pub fn continue_phase(&mut self) -> Result<(), String> {
        if self.phase == Phase::Ready {
            return Err("Сессия не запущена".into());
        }
        if !self.awaiting_next {
            return Err("Фаза ещё идёт".into());
        }
        self.close_distraction();
        self.manual = false;
        self.pause = None;
        match self.phase {
            Phase::Working => self.begin_break(),
            Phase::ShortBreak | Phase::LongBreak => self.begin_work(),
            Phase::Ready => unreachable!(),
        }
        Ok(())
    }

    /// Blacklist and idle threshold apply immediately. Durations apply on the next phase.
    pub fn apply_settings(&mut self, settings: Settings) {
        self.durations = Durations::from_settings(&settings);
        self.settings = settings;
        if self.phase == Phase::Ready {
            self.remaining_ms = self.durations.work_ms;
            return;
        }
        self.replay_last_sample();
    }

    pub fn on_tick(&mut self, tick: Tick) {
        if self.phase == Phase::Ready {
            return;
        }
        if !tick.foreground.is_self {
            self.last_external = Some(ExternalWindow {
                exe: tick.foreground.exe.clone(),
                title: tick.foreground.title.clone(),
            });
        }
        self.last_tick = Some(tick.clone());
        if tick.elapsed_ms > MAX_TICK_MS {
            return;
        }
        let dt = tick.elapsed_ms;
        if self.manual {
            self.pause = Some(PauseReason::Manual);
            self.paused_ms += dt;
            return;
        }
        match self.phase {
            Phase::Ready => {}
            Phase::Working => self.tick_work(dt, &tick),
            Phase::ShortBreak | Phase::LongBreak => self.tick_break(dt),
        }
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let (pause_app, pause_title) = if let Some(open) = &self.open_distraction {
            (open.app.clone(), open.title.clone())
        } else if matches!(self.pause, Some(PauseReason::Idle | PauseReason::Blacklist)) {
            self.external_names()
        } else {
            (String::new(), String::new())
        };
        SessionSnapshot {
            phase: self.phase,
            running: self.phase != Phase::Ready,
            remaining_ms: if self.phase == Phase::Ready {
                self.durations.work_ms
            } else {
                self.remaining_ms
            },
            phase_total_ms: self.phase_total_ms(),
            pause: self.pause,
            pause_app,
            pause_title,
            completed_pomodoros: self.completed_work_cycles,
            cycle_index: self.cycle_index(),
            cycles_in_set: self.durations.cycles.max(1),
            pure_work_ms: self.pure_work_ms,
            paused_ms: self.paused_ms,
            break_ms: self.break_ms,
            reminder_visible: self.phase == Phase::Working
                && !self.awaiting_next
                && matches!(self.pause, Some(PauseReason::Idle | PauseReason::Blacklist)),
            awaiting_next: self.awaiting_next,
        }
    }

    fn replay_last_sample(&mut self) {
        if let Some(mut tick) = self.last_tick.clone() {
            tick.elapsed_ms = 0;
            self.on_tick(tick);
        }
    }

    fn tick_work(&mut self, dt: u64, tick: &Tick) {
        if self.awaiting_next {
            self.pause = None;
            self.close_distraction();
            return;
        }
        if self.external_is_blacklisted() {
            let (app, title) = self.external_names();
            self.enter_distraction(PauseReason::Blacklist, app, title, dt);
            return;
        }
        if self.settings.pause_on_idle && tick.idle_ms > self.idle_threshold_ms() {
            let (app, title) = self.external_names();
            self.enter_distraction(PauseReason::Idle, app, title, dt);
            return;
        }
        // Idle already ended, but our own window is still in front. A click on the
        // reminder is not a return to the task.
        if self.settings.pause_on_idle
            && self.pause == Some(PauseReason::Idle)
            && tick.foreground.is_self
        {
            let (app, title) = if let Some(open) = &self.open_distraction {
                (open.app.clone(), open.title.clone())
            } else {
                self.external_names()
            };
            self.enter_distraction(PauseReason::Idle, app, title, dt);
            return;
        }
        self.pause = None;
        self.close_distraction();
        self.add_work(dt);
    }

    fn tick_break(&mut self, dt: u64) {
        self.close_distraction();
        self.pause = None;
        if self.awaiting_next {
            return;
        }
        let step = dt.min(self.remaining_ms);
        self.remaining_ms -= step;
        self.break_ms += step;
        if self.remaining_ms == 0 {
            if self.settings.auto_advance {
                self.begin_work();
            } else {
                self.awaiting_next = true;
                self.remaining_ms = 0;
            }
        }
    }

    fn add_work(&mut self, dt: u64) {
        let step = dt.min(self.remaining_ms);
        self.remaining_ms -= step;
        self.pure_work_ms += step;
        if self.remaining_ms == 0 {
            self.finish_work(self.settings.auto_advance);
        }
    }

    fn finish_work(&mut self, advance: bool) {
        self.completed_work_cycles += 1;
        self.pause = None;
        self.manual = false;
        if advance {
            self.begin_break();
        } else {
            self.awaiting_next = true;
            self.remaining_ms = 0;
        }
    }

    fn begin_break(&mut self) {
        self.awaiting_next = false;
        self.pause = None;
        self.manual = false;
        let cycles = self.durations.cycles.max(1);
        if self.settings.long_breaks && self.completed_work_cycles.is_multiple_of(cycles) {
            self.phase = Phase::LongBreak;
            self.remaining_ms = self.durations.long_ms;
        } else {
            self.phase = Phase::ShortBreak;
            self.remaining_ms = self.durations.short_ms;
        }
    }

    fn begin_work(&mut self) {
        self.awaiting_next = false;
        self.phase = Phase::Working;
        self.remaining_ms = self.durations.work_ms;
        self.pause = None;
        self.manual = false;
    }

    fn enter_distraction(&mut self, reason: PauseReason, app: String, title: String, dt: u64) {
        self.pause = Some(reason);
        self.paused_ms += dt;
        let same = self
            .open_distraction
            .as_ref()
            .is_some_and(|open| open.reason == reason && open.app == app);
        if !same {
            self.close_distraction();
            self.open_distraction = Some(OpenDistraction {
                reason,
                app,
                title,
                duration_ms: 0,
            });
        }
        if let Some(open) = self.open_distraction.as_mut() {
            open.duration_ms += dt;
        }
    }

    fn close_distraction(&mut self) {
        if let Some(open) = self.open_distraction.take() {
            if open.duration_ms > 0 {
                self.distractions.push(Distraction {
                    reason: open.reason,
                    app: open.app,
                    title: open.title,
                    duration_ms: open.duration_ms,
                });
            }
        }
    }

    fn idle_threshold_ms(&self) -> u64 {
        self.settings.idle_threshold_seconds.saturating_mul(1_000)
    }

    fn external_is_blacklisted(&self) -> bool {
        let Some(window) = &self.last_external else {
            return false;
        };
        is_blacklisted(&self.settings, &window.exe, &window.title)
    }

    fn external_names(&self) -> (String, String) {
        match &self.last_external {
            Some(window) => (
                display_app(&window.exe, &window.title),
                window.title.clone(),
            ),
            None => ("неизвестно".into(), String::new()),
        }
    }

    fn phase_total_ms(&self) -> u64 {
        match self.phase {
            Phase::Ready | Phase::Working => self.durations.work_ms,
            Phase::ShortBreak => self.durations.short_ms,
            Phase::LongBreak => self.durations.long_ms,
        }
    }

    fn cycle_index(&self) -> u32 {
        let current = matches!(self.phase, Phase::Ready | Phase::Working) && !self.awaiting_next;
        if current {
            self.completed_work_cycles.saturating_add(1)
        } else {
            self.completed_work_cycles.max(1)
        }
    }

    fn build_summary(&self) -> SessionSummary {
        SessionSummary {
            pure_work_ms: self.pure_work_ms,
            paused_ms: self.paused_ms,
            break_ms: self.break_ms,
            completed_pomodoros: self.completed_work_cycles,
            distractions: self.distractions.clone(),
            apps: aggregate(&self.distractions),
        }
    }

    fn clear_counters(&mut self) {
        self.completed_work_cycles = 0;
        self.open_distraction = None;
        self.distractions.clear();
        self.pure_work_ms = 0;
        self.paused_ms = 0;
        self.break_ms = 0;
        self.last_external = None;
        self.last_tick = None;
    }
}

pub fn normalize_settings(mut settings: Settings) -> Result<Settings, String> {
    if !(1..=180).contains(&settings.work_minutes) {
        return Err("Работа: от 1 до 180 минут".into());
    }
    if !(1..=180).contains(&settings.short_break_minutes) {
        return Err("Короткий перерыв: от 1 до 180 минут".into());
    }
    if !(1..=180).contains(&settings.long_break_minutes) {
        return Err("Длинный перерыв: от 1 до 180 минут".into());
    }
    if !(1..=12).contains(&settings.cycles_before_long_break) {
        return Err("Циклов до длинного перерыва: от 1 до 12".into());
    }
    if !(10..=3_600).contains(&settings.idle_threshold_seconds) {
        return Err("Порог простоя: от 10 до 3600 секунд".into());
    }
    settings.processes = unique_strings(
        settings
            .processes
            .into_iter()
            .map(|item| item.trim().to_ascii_lowercase()),
    );
    settings.title_keywords = unique_strings(
        settings
            .title_keywords
            .into_iter()
            .map(|item| item.trim().to_lowercase())
            .filter(|item| item.chars().count() >= 2),
    );
    settings.clips = normalize_clips(settings.clips);
    settings.volume = settings.volume.min(100);
    settings.work_music_id = assigned_id(settings.work_music_id, &settings.clips, AudioKind::Music);
    settings.break_music_id =
        assigned_id(settings.break_music_id, &settings.clips, AudioKind::Music);
    settings.phase_end_sound_id = assigned_id(
        settings.phase_end_sound_id,
        &settings.clips,
        AudioKind::Sound,
    );
    settings.phase_start_sound_id = assigned_id(
        settings.phase_start_sound_id,
        &settings.clips,
        AudioKind::Sound,
    );
    settings.reminder_sound_id = assigned_id(
        settings.reminder_sound_id,
        &settings.clips,
        AudioKind::Sound,
    );
    Ok(settings)
}

fn normalize_clips(clips: Vec<AudioClip>) -> Vec<AudioClip> {
    let mut seen = std::collections::HashSet::new();
    let mut kept = Vec::new();
    for mut clip in clips {
        let id = clip.id.trim().to_string();
        if id.is_empty() || id.contains(['/', '\\']) || !seen.insert(id.clone()) {
            continue;
        }
        if !is_stored_audio_file(&clip.file_name) {
            continue;
        }
        clip.id = id;
        clip.name = clean_audio_name(&clip.name);
        let (repeats, loop_playback) = sync_repeats(clip.repeats);
        clip.repeats = repeats;
        clip.loop_playback = loop_playback;
        kept.push(clip);
    }
    kept
}

fn assigned_id(id: Option<String>, clips: &[AudioClip], kind: AudioKind) -> Option<String> {
    id.filter(|value| {
        clips
            .iter()
            .any(|clip| clip.id == *value && clip.kind == kind)
    })
}

/// Compares process names across platforms. `discord.exe` and `Discord` are the same app.
fn process_key(name: &str) -> String {
    let name = name.trim().to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    name.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect()
}

fn is_blacklisted(settings: &Settings, exe: &str, title: &str) -> bool {
    let exe = process_key(exe);
    if !exe.is_empty()
        && settings
            .processes
            .iter()
            .any(|process| process_key(process) == exe)
    {
        return true;
    }
    let title = title.to_lowercase();
    settings
        .title_keywords
        .iter()
        .any(|keyword| !keyword.is_empty() && title.contains(keyword))
}

fn display_app(exe: &str, title: &str) -> String {
    let exe = exe.trim();
    if !exe.is_empty() {
        return exe.to_ascii_lowercase();
    }
    let title = title.trim();
    if !title.is_empty() {
        title.to_string()
    } else {
        "неизвестно".into()
    }
}

fn unique_strings<I>(items: I) -> Vec<String>
where
    I: Iterator<Item = String>,
{
    let mut out = Vec::new();
    for item in items {
        if item.is_empty() || out.iter().any(|existing| existing == &item) {
            continue;
        }
        out.push(item);
    }
    out
}

fn aggregate(distractions: &[Distraction]) -> Vec<AppTotal> {
    let mut apps = Vec::<AppTotal>::new();
    for distraction in distractions {
        if let Some(existing) = apps.iter_mut().find(|app| app.app == distraction.app) {
            existing.duration_ms += distraction.duration_ms;
            existing.count += 1;
        } else {
            apps.push(AppTotal {
                app: distraction.app.clone(),
                duration_ms: distraction.duration_ms,
                count: 1,
            });
        }
    }
    apps.sort_by(|left, right| {
        right
            .duration_ms
            .cmp(&left.duration_ms)
            .then(left.app.cmp(&right.app))
    });
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_settings() -> Settings {
        Settings {
            work_minutes: 1,
            short_break_minutes: 1,
            long_break_minutes: 1,
            cycles_before_long_break: 4,
            idle_threshold_seconds: 180,
            processes: vec!["discord.exe".into(), "steam.exe".into()],
            title_keywords: vec!["youtube".into(), "vk.com".into()],
            ..Settings::default()
        }
    }

    fn engine() -> Engine {
        Engine::new(test_settings())
    }

    fn started() -> Engine {
        let mut engine = engine();
        engine.start().unwrap();
        engine
    }

    fn sample(exe: &str, title: &str, is_self: bool) -> WindowSample {
        WindowSample {
            exe: exe.into(),
            title: title.into(),
            is_self,
        }
    }

    fn tick(
        engine: &mut Engine,
        elapsed: u64,
        idle_ms: u64,
        exe: &str,
        title: &str,
        is_self: bool,
    ) {
        engine.on_tick(Tick {
            elapsed_ms: elapsed,
            idle_ms,
            foreground: sample(exe, title, is_self),
        });
    }

    fn finish_current(engine: &mut Engine) {
        engine.remaining_ms = 1_000;
        tick(engine, 1_000, 0, "code.exe", "notes", false);
    }

    #[test]
    fn default_settings_match_the_plan() {
        let settings = Settings::default();
        assert_eq!(settings.work_minutes, 25);
        assert_eq!(settings.short_break_minutes, 5);
        assert_eq!(settings.long_break_minutes, 15);
        assert_eq!(settings.cycles_before_long_break, 4);
        assert_eq!(settings.idle_threshold_seconds, 180);
        for process in [
            "steam.exe",
            "epicgameslauncher.exe",
            "discord.exe",
            "telegram.exe",
        ] {
            assert!(settings.processes.iter().any(|item| item == process));
        }
        for keyword in [
            "youtube",
            "twitch",
            "instagram",
            "tiktok",
            "vk.com",
            "twitter",
        ] {
            assert!(settings.title_keywords.iter().any(|item| item == keyword));
        }
        assert!(!settings.processes.iter().any(|item| item == "chrome.exe"));
        assert!(!settings.processes.iter().any(|item| item == "msedge.exe"));
        assert!(!settings.processes.iter().any(|item| item == "firefox.exe"));
    }

    #[test]
    fn work_tick_reduces_remaining_and_adds_pure_time() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "code.exe", "notes", false);
        let snap = engine.snapshot();
        assert_eq!(snap.phase, Phase::Working);
        assert_eq!(snap.remaining_ms, 59_000);
        assert_eq!(snap.pure_work_ms, 1_000);
        assert_eq!(snap.pause, None);
        assert!(!snap.reminder_visible);
        assert_eq!(snap.cycle_index, 1);
    }

    #[test]
    fn our_window_does_not_pause_an_active_session() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "code.exe", "notes", false);
        tick(&mut engine, 1_000, 0, "disciplina.exe", "Disciplina", true);
        let snap = engine.snapshot();
        assert_eq!(snap.pause, None);
        assert_eq!(snap.pure_work_ms, 2_000);
        assert_eq!(snap.remaining_ms, 58_000);
    }

    #[test]
    fn gap_over_two_seconds_is_ignored_and_two_seconds_count() {
        let mut engine = started();
        tick(&mut engine, 2_001, 0, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pure_work_ms, 0);
        assert_eq!(engine.snapshot().remaining_ms, 60_000);
        tick(&mut engine, 2_000, 0, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pure_work_ms, 2_000);
        assert_eq!(engine.snapshot().remaining_ms, 58_000);
    }

    #[test]
    fn blacklist_matches_macos_app_names() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "Discord", "friends", false);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Blacklist));
        assert_eq!(engine.snapshot().pause_app, "discord");

        let mut engine = started();
        tick(&mut engine, 1_000, 0, "steamwebhelper", "store", false);
        assert_eq!(engine.snapshot().pause, None);

        let mut settings = test_settings();
        settings.processes = vec!["battle.net.exe".into(), "epicgameslauncher.exe".into()];
        let mut engine = Engine::new(settings);
        engine.start().unwrap();
        tick(&mut engine, 1_000, 0, "Battle.net", "shop", false);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Blacklist));
        tick(
            &mut engine,
            1_000,
            0,
            "Epic Games Launcher",
            "library",
            false,
        );
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Blacklist));
        assert_eq!(engine.snapshot().pause_app, "epic games launcher");
    }

    #[test]
    fn blacklist_process_pauses_and_self_window_does_not_resume() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "Discord.exe", "friends", false);
        let snap = engine.snapshot();
        assert_eq!(snap.pause, Some(PauseReason::Blacklist));
        assert_eq!(snap.pause_app, "discord.exe");
        assert!(snap.reminder_visible);
        assert_eq!(snap.pure_work_ms, 0);
        assert_eq!(snap.remaining_ms, 60_000);
        tick(
            &mut engine,
            1_000,
            0,
            "disciplina.exe",
            "YouTube — Disciplina",
            true,
        );
        let snap = engine.snapshot();
        assert_eq!(snap.pause, Some(PauseReason::Blacklist));
        assert_eq!(snap.pause_app, "discord.exe");
        assert_eq!(snap.remaining_ms, 60_000);
        assert_eq!(snap.paused_ms, 2_000);
    }

    #[test]
    fn title_keyword_pauses_case_insensitive() {
        let mut engine = started();
        tick(
            &mut engine,
            1_000,
            0,
            "chrome.exe",
            "Rust tutorial - YouTube",
            false,
        );
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Blacklist));
        assert_eq!(engine.snapshot().pause_app, "chrome.exe");
        tick(&mut engine, 1_000, 0, "chrome.exe", "Wikipedia", false);
        assert_eq!(engine.snapshot().pause, None);
        assert_eq!(engine.snapshot().pure_work_ms, 1_000);
    }

    #[test]
    fn idle_pauses_only_above_threshold_and_click_on_reminder_does_not_resume() {
        let mut engine = started();
        tick(&mut engine, 1_000, 180_000, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, None);
        tick(&mut engine, 1_000, 180_001, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Idle));
        assert_eq!(engine.snapshot().pause_app, "code.exe");
        assert!(engine.snapshot().reminder_visible);
        tick(
            &mut engine,
            1_000,
            0,
            "disciplina.exe",
            "Вернись к задаче",
            true,
        );
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Idle));
        assert_eq!(engine.snapshot().pure_work_ms, 1_000);
        tick(&mut engine, 1_000, 0, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, None);
        assert_eq!(engine.snapshot().pure_work_ms, 2_000);
        assert!(!engine.snapshot().reminder_visible);
    }

    #[test]
    fn blacklist_wins_over_idle_then_idle_takes_over_on_a_clean_window() {
        let mut engine = started();
        tick(&mut engine, 1_000, 500_000, "discord.exe", "chat", false);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Blacklist));
        tick(&mut engine, 1_000, 500_000, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Idle));
        assert_eq!(engine.snapshot().pause_app, "code.exe");
        let summary = engine.stop().unwrap();
        assert_eq!(summary.distractions.len(), 2);
        assert_eq!(summary.distractions[0].reason, PauseReason::Blacklist);
        assert_eq!(summary.distractions[1].reason, PauseReason::Idle);
    }

    #[test]
    fn break_ignores_blacklist_and_idle() {
        let mut engine = started();
        finish_current(&mut engine);
        assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
        assert_eq!(engine.snapshot().completed_pomodoros, 1);
        tick(&mut engine, 1_000, 500_000, "discord.exe", "YouTube", false);
        let snap = engine.snapshot();
        assert_eq!(snap.phase, Phase::ShortBreak);
        assert_eq!(snap.pause, None);
        assert!(!snap.reminder_visible);
        assert_eq!(snap.break_ms, 1_000);
        assert_eq!(snap.paused_ms, 0);
        assert!(engine.distractions.is_empty());
    }

    #[test]
    fn fourth_cycle_enters_long_break_then_returns_to_work() {
        let mut engine = started();
        for expected in 1..=3 {
            finish_current(&mut engine);
            assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
            assert_eq!(engine.snapshot().completed_pomodoros, expected);
            finish_current(&mut engine);
            assert_eq!(engine.snapshot().phase, Phase::Working);
        }
        finish_current(&mut engine);
        assert_eq!(engine.snapshot().phase, Phase::LongBreak);
        assert_eq!(engine.snapshot().completed_pomodoros, 4);
        assert_eq!(engine.snapshot().cycle_index, 4);
        finish_current(&mut engine);
        assert_eq!(engine.snapshot().phase, Phase::Working);
        assert_eq!(engine.snapshot().cycle_index, 5);
        assert_eq!(engine.snapshot().completed_pomodoros, 4);
    }

    #[test]
    fn skip_does_not_count_remaining_as_pure_work() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "code.exe", "notes", false);
        engine.skip_phase().unwrap();
        let snap = engine.snapshot();
        assert_eq!(snap.phase, Phase::ShortBreak);
        assert_eq!(snap.pure_work_ms, 1_000);
        assert_eq!(snap.completed_pomodoros, 1);
        assert_eq!(snap.remaining_ms, 60_000);
        engine.skip_phase().unwrap();
        assert_eq!(engine.snapshot().phase, Phase::Working);
        assert_eq!(engine.snapshot().completed_pomodoros, 1);
        assert_eq!(engine.snapshot().remaining_ms, 60_000);
    }

    #[test]
    fn manual_pause_does_not_record_distraction() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "discord.exe", "chat", false);
        engine.pause_manual().unwrap();
        tick(&mut engine, 5_000, 0, "discord.exe", "chat", false);
        tick(&mut engine, 1_000, 0, "code.exe", "notes", false);
        let summary = engine.stop().unwrap();
        assert_eq!(summary.distractions.len(), 1);
        assert_eq!(summary.distractions[0].duration_ms, 1_000);
        assert_eq!(summary.paused_ms, 2_000);
        assert_eq!(summary.pure_work_ms, 0);
    }

    #[test]
    fn resume_manual_reapplies_blacklist_without_a_fake_return() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "discord.exe", "chat", false);
        engine.pause_manual().unwrap();
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Manual));
        assert!(!engine.snapshot().reminder_visible);
        engine.resume_manual().unwrap();
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Blacklist));
        assert!(engine.snapshot().reminder_visible);
    }

    #[test]
    fn partial_tick_does_not_spill_into_the_next_phase() {
        let mut engine = started();
        engine.remaining_ms = 500;
        tick(&mut engine, 2_000, 0, "code.exe", "notes", false);
        let snap = engine.snapshot();
        assert_eq!(snap.phase, Phase::ShortBreak);
        assert_eq!(snap.pure_work_ms, 500);
        assert_eq!(snap.break_ms, 0);
        assert_eq!(snap.remaining_ms, 60_000);
    }

    #[test]
    fn distractions_merge_by_app_and_split_when_the_app_changes() {
        let mut engine = started();
        tick(&mut engine, 1_000, 400_000, "code.exe", "Chapter 1", false);
        tick(&mut engine, 1_000, 400_000, "CODE.EXE", "Chapter 2", false);
        tick(&mut engine, 1_000, 0, "code.exe", "Chapter 2", false);
        tick(&mut engine, 1_000, 0, "discord.exe", "chat", false);
        tick(&mut engine, 1_000, 0, "steam.exe", "store", false);
        let summary = engine.stop().unwrap();
        assert_eq!(summary.pure_work_ms, 1_000);
        assert_eq!(summary.distractions.len(), 3);
        assert_eq!(summary.distractions[0].app, "code.exe");
        assert_eq!(summary.distractions[0].title, "Chapter 1");
        assert_eq!(summary.distractions[0].duration_ms, 2_000);
        assert_eq!(summary.apps.len(), 3);
        assert_eq!(summary.apps[0].app, "code.exe");
        assert_eq!(summary.apps[0].duration_ms, 2_000);
        assert_eq!(summary.apps[0].count, 1);
        assert_eq!(summary.apps[1].app, "discord.exe");
        assert_eq!(summary.apps[2].app, "steam.exe");
        assert!(!engine.snapshot().running);
        assert!(engine.stop().is_err());
    }

    #[test]
    fn repeated_visits_to_the_same_app_stay_separate_events() {
        let mut engine = started();
        tick(&mut engine, 1_000, 0, "discord.exe", "a", false);
        tick(&mut engine, 1_000, 0, "code.exe", "notes", false);
        tick(&mut engine, 1_000, 0, "discord.exe", "b", false);
        let summary = engine.stop().unwrap();
        assert_eq!(summary.distractions.len(), 2);
        let discord = summary
            .apps
            .iter()
            .find(|app| app.app == "discord.exe")
            .unwrap();
        assert_eq!(discord.duration_ms, 2_000);
        assert_eq!(discord.count, 2);
    }

    #[test]
    fn durations_apply_on_the_next_phase_and_threshold_applies_now() {
        let mut engine = started();
        let mut settings = engine.settings();
        settings.work_minutes = 10;
        settings.short_break_minutes = 2;
        engine.apply_settings(settings);
        assert_eq!(engine.snapshot().remaining_ms, 60_000);
        finish_current(&mut engine);
        assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
        assert_eq!(engine.snapshot().remaining_ms, 120_000);
        finish_current(&mut engine);
        assert_eq!(engine.snapshot().phase, Phase::Working);
        assert_eq!(engine.snapshot().remaining_ms, 600_000);

        let mut engine = started();
        tick(&mut engine, 1_000, 15_000, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, None);
        let mut settings = engine.settings();
        settings.idle_threshold_seconds = 10;
        engine.apply_settings(settings);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Idle));
    }

    #[test]
    fn disabled_idle_does_not_pause_and_clears_an_open_idle_pause() {
        let mut engine = started();
        let mut settings = engine.settings();
        settings.pause_on_idle = false;
        engine.apply_settings(settings);
        tick(&mut engine, 1_000, 500_000, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, None);
        assert_eq!(engine.snapshot().pure_work_ms, 1_000);
        assert!(!engine.snapshot().reminder_visible);

        let mut engine = started();
        tick(&mut engine, 1_000, 180_001, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().pause, Some(PauseReason::Idle));
        let mut settings = engine.settings();
        settings.pause_on_idle = false;
        engine.apply_settings(settings);
        assert_eq!(engine.snapshot().pause, None);
        assert!(!engine.snapshot().reminder_visible);
    }

    #[test]
    fn normalize_settings_rejects_zero_and_canonicalizes_lists() {
        let mut settings = Settings::default();
        settings.work_minutes = 0;
        assert!(normalize_settings(settings).is_err());

        let mut settings = Settings::default();
        settings.idle_threshold_seconds = 9;
        assert!(normalize_settings(settings).is_err());

        let mut settings = Settings::default();
        settings.processes = vec![" Discord.EXE ".into(), "discord.exe".into(), " ".into()];
        settings.title_keywords = vec![" YouTube ".into(), "a".into(), "youtube".into()];
        let settings = normalize_settings(settings).unwrap();
        assert_eq!(settings.processes, vec!["discord.exe".to_string()]);
        assert_eq!(settings.title_keywords, vec!["youtube".to_string()]);
    }

    #[test]
    fn settings_without_audio_fields_use_defaults() {
        let json = r#"{
            "workMinutes": 25,
            "shortBreakMinutes": 5,
            "longBreakMinutes": 15,
            "cyclesBeforeLongBreak": 4,
            "idleThresholdSeconds": 180,
            "processes": [],
            "titleKeywords": []
        }"#;
        let settings: Settings = serde_json::from_str(json).unwrap();
        assert!(settings.clips.is_empty());
        assert_eq!(settings.volume, 80);
        assert_eq!(settings.work_music_id, None);
        assert_eq!(settings.break_music_id, None);
        assert_eq!(settings.phase_end_sound_id, None);
        assert_eq!(settings.phase_start_sound_id, None);
        assert_eq!(settings.reminder_sound_id, None);
        assert!(settings.pause_on_idle);
        assert!(!settings.continuous_music);
        assert!(settings.long_breaks);
        assert!(settings.auto_advance);
    }

    #[test]
    fn normalize_audio_drops_bad_clips_and_dangling_ids() {
        let mut settings = Settings::default();
        settings.volume = 140;
        settings.clips = vec![
            AudioClip {
                id: "a1".into(),
                name: "  Focus  ".into(),
                kind: AudioKind::Music,
                file_name: "a1.mp3".into(),
                repeats: 0,
                loop_playback: true,
            },
            AudioClip {
                id: "bad".into(),
                name: "x".into(),
                kind: AudioKind::Sound,
                file_name: "../no.mp3".into(),
                repeats: 1,
                loop_playback: false,
            },
            AudioClip {
                id: "a1".into(),
                name: "dup".into(),
                kind: AudioKind::Music,
                file_name: "b2.mp3".into(),
                repeats: 1,
                loop_playback: false,
            },
        ];
        settings.work_music_id = Some("missing".into());
        settings.break_music_id = Some("a1".into());
        settings.phase_end_sound_id = Some("a1".into());
        settings.reminder_sound_id = Some(String::new());
        let settings = normalize_settings(settings).unwrap();
        assert_eq!(settings.volume, 100);
        assert_eq!(settings.clips.len(), 1);
        assert_eq!(settings.clips[0].name, "Focus");
        assert!(settings.clips[0].loop_playback);
        assert_eq!(settings.clips[0].repeats, 0);
        let json = serde_json::to_value(&settings.clips[0]).unwrap();
        assert_eq!(json["loop"], true);
        assert_eq!(json["repeats"], 0);
        assert_eq!(json["fileName"], "a1.mp3");
        assert_eq!(settings.work_music_id, None);
        assert_eq!(settings.break_music_id.as_deref(), Some("a1"));
        assert_eq!(settings.phase_end_sound_id, None);
        assert_eq!(settings.reminder_sound_id, None);
    }

    #[test]
    fn start_twice_is_rejected() {
        let mut engine = started();
        assert!(engine.start().is_err());
    }

    #[test]
    fn disabled_long_breaks_always_use_the_short_break() {
        let mut engine = started();
        let mut settings = engine.settings();
        settings.long_breaks = false;
        engine.apply_settings(settings);
        for expected in 1..=5 {
            finish_current(&mut engine);
            assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
            assert_eq!(engine.snapshot().completed_pomodoros, expected);
            assert_eq!(engine.snapshot().cycle_index, expected);
            finish_current(&mut engine);
            assert_eq!(engine.snapshot().phase, Phase::Working);
            assert_eq!(engine.snapshot().cycle_index, expected + 1);
        }
    }

    #[test]
    fn manual_advance_holds_at_zero_until_continue() {
        let mut engine = started();
        let mut settings = engine.settings();
        settings.auto_advance = false;
        engine.apply_settings(settings);
        finish_current(&mut engine);
        let snap = engine.snapshot();
        assert_eq!(snap.phase, Phase::Working);
        assert!(snap.awaiting_next);
        assert_eq!(snap.remaining_ms, 0);
        assert_eq!(snap.completed_pomodoros, 1);
        assert_eq!(snap.cycle_index, 1);
        assert_eq!(snap.pure_work_ms, 1_000);
        tick(&mut engine, 5_000, 500_000, "discord.exe", "chat", false);
        let held = engine.snapshot();
        assert_eq!(held.phase, Phase::Working);
        assert!(held.awaiting_next);
        assert_eq!(held.pure_work_ms, 1_000);
        assert_eq!(held.paused_ms, 0);
        assert!(held.pause.is_none());
        engine.continue_phase().unwrap();
        assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
        assert!(!engine.snapshot().awaiting_next);
        assert_eq!(engine.snapshot().remaining_ms, 60_000);
        finish_current(&mut engine);
        assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
        assert!(engine.snapshot().awaiting_next);
        assert_eq!(engine.snapshot().break_ms, 1_000);
        tick(&mut engine, 5_000, 0, "code.exe", "notes", false);
        assert_eq!(engine.snapshot().break_ms, 1_000);
        engine.continue_phase().unwrap();
        assert_eq!(engine.snapshot().phase, Phase::Working);
        assert_eq!(engine.snapshot().cycle_index, 2);
        assert!(engine.continue_phase().is_err());
    }

    #[test]
    fn skip_still_advances_when_auto_advance_is_off() {
        let mut engine = started();
        let mut settings = engine.settings();
        settings.auto_advance = false;
        engine.apply_settings(settings);
        engine.skip_phase().unwrap();
        assert_eq!(engine.snapshot().phase, Phase::ShortBreak);
        assert!(!engine.snapshot().awaiting_next);
        engine.skip_phase().unwrap();
        assert_eq!(engine.snapshot().phase, Phase::Working);
        assert_eq!(engine.snapshot().cycle_index, 2);
    }

    #[test]
    fn legacy_loop_flag_becomes_repeats() {
        let forever: AudioClip = serde_json::from_str(
            r#"{"id":"aa","name":"bell","kind":"sound","fileName":"aa.mp3","loop":true}"#,
        )
        .unwrap();
        assert_eq!(forever.repeats, 0);
        assert!(forever.loop_playback);
        let once: AudioClip = serde_json::from_str(
            r#"{"id":"aa","name":"bell","kind":"sound","fileName":"aa.mp3","loop":false}"#,
        )
        .unwrap();
        assert_eq!(once.repeats, 1);
        assert!(!once.loop_playback);
        let counted: AudioClip = serde_json::from_str(
            r#"{"id":"aa","name":"bell","kind":"sound","fileName":"aa.mp3","repeats":3,"loop":true}"#,
        )
        .unwrap();
        assert_eq!(counted.repeats, 3);
        assert!(!counted.loop_playback);
    }
}
