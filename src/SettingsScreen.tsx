import { useEffect, useRef, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { convertFileSrc } from "@tauri-apps/api/core";
import { audioPath, deleteAudio, errorText, getSettings, importAudio, saveSettings } from "./api";
import { clipRepeats } from "./format";
import type { AudioClip, AudioKind, Settings } from "./types";

const AUDIO_EXTENSIONS = ["mp3", "wav", "ogg", "m4a", "aac", "flac", "webm"];

const MACOS =
  typeof navigator !== "undefined" &&
  (/Mac/.test(navigator.platform) || /Macintosh/.test(navigator.userAgent));

export function SettingsScreen({ onReleaseClip }: { onReleaseClip: (id: string) => void }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [processes, setProcesses] = useState("");
  const [keywords, setKeywords] = useState("");
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [urls, setUrls] = useState<Record<string, string>>({});
  const [previewId, setPreviewId] = useState<string | null>(null);
  const previewRef = useRef<HTMLAudioElement | null>(null);

  useEffect(() => {
    let alive = true;
    getSettings()
      .then((loaded) => {
        if (!alive) return;
        setSettings(loaded);
        setProcesses(loaded.processes.join("\n"));
        setKeywords(loaded.titleKeywords.join("\n"));
      })
      .catch((err: unknown) => {
        if (alive) setError(errorText(err));
      });
    return () => {
      alive = false;
    };
  }, []);

  const clipKey = settings?.clips.map((clip) => `${clip.id}:${clip.fileName}`).join("|") ?? "";
  const clipsRef = useRef<AudioClip[]>([]);
  clipsRef.current = settings?.clips ?? [];

  useEffect(() => {
    const clips = clipsRef.current;
    if (clips.length === 0) return;
    let alive = true;
    void Promise.all(
      clips.map(async (clip) => {
        try {
          const path = await audioPath(clip.fileName);
          return [clip.id, convertFileSrc(path)] as const;
        } catch {
          return [clip.id, ""] as const;
        }
      }),
    )
      .then((pairs) => {
        if (alive) setUrls(Object.fromEntries(pairs.filter(([, url]) => url)));
      })
      .catch((err: unknown) => {
        if (alive) setError(errorText(err));
      });
    return () => {
      alive = false;
    };
  }, [clipKey]);

  useEffect(() => {
    return () => {
      const audio = previewRef.current;
      if (!audio) return;
      audio.pause();
      audio.src = "";
    };
  }, []);

  if (!settings) {
    return <p className="loading">{error || "Загрузка настроек…"}</p>;
  }

  function update(patch: Partial<Settings>) {
    setSettings((current) => (current ? { ...current, ...patch } : current));
    setSaved(false);
  }

  function setRepeats(id: string, repeats: number) {
    if (!Number.isFinite(repeats)) return;
    const next = repeats === 0 ? 0 : Math.min(99, Math.max(1, Math.round(repeats)));
    setSettings((current) =>
      current
        ? {
            ...current,
            clips: current.clips.map((clip) =>
              clip.id === id ? { ...clip, repeats: next, loop: next === 0 } : clip,
            ),
          }
        : current,
    );
    const preview = previewRef.current;
    if (preview?.dataset.clipId === id) {
      preview.loop = next === 0;
      preview.dataset.repeats = String(next);
    }
    setSaved(false);
  }

  function playPreview(id: string, url: string, repeats: number) {
    let audio = previewRef.current;
    if (!audio) {
      audio = new Audio();
      audio.preload = "auto";
      previewRef.current = audio;
    }
    if (previewId === id && !audio.paused) {
      audio.pause();
      setPreviewId(null);
      return;
    }
    audio.loop = repeats === 0;
    audio.dataset.repeats = String(repeats);
    audio.dataset.played = "0";
    audio.onended = () => {
      const target = Number(audio.dataset.repeats ?? "1");
      if (target === 0) return;
      const played = Number(audio.dataset.played ?? "0") + 1;
      audio.dataset.played = String(played);
      if (played < target) {
        audio.currentTime = 0;
        void audio.play().catch((err: unknown) => setError(errorText(err)));
        return;
      }
      setPreviewId(null);
    };
    audio.volume = (settings?.volume ?? 80) / 100;
    if (audio.dataset.clipId !== id) {
      audio.src = url;
      audio.dataset.clipId = id;
    }
    audio.currentTime = 0;
    void audio.play().catch((err: unknown) => setError(errorText(err)));
    setPreviewId(id);
  }

  function listen(clip: AudioClip) {
    const url = urls[clip.id];
    if (!url) return;
    playPreview(clip.id, url, clipRepeats(clip));
  }

  function musicForTest(): AudioClip | null {
    if (!settings) return null;
    const music = settings.clips.filter((clip) => clip.kind === "music");
    return music.find((clip) => clip.id === settings.workMusicId) ?? music[0] ?? null;
  }

  function fallbackSound(): { id: string; url: string; repeats: number } | null {
    const sounds = settings?.clips.filter((clip) => clip.kind === "sound") ?? [];
    const named = sounds.find((clip) => clip.name.toLowerCase().includes("sfxmint"));
    const clip = named ?? sounds[0];
    if (!clip || !urls[clip.id]) return null;
    return { id: clip.id, url: urls[clip.id], repeats: clipRepeats(clip) };
  }

  function onTest() {
    const music = musicForTest();
    if (music && urls[music.id]) {
      listen(music);
      return;
    }
    const sound = fallbackSound();
    if (!sound) {
      setError("Нет звука для проверки");
      return;
    }
    playPreview(sound.id, sound.url, sound.repeats);
  }

  async function addClip(kind: AudioKind) {
    setError("");
    const picked = await open({
      multiple: false,
      filters: [{ name: "Аудио", extensions: AUDIO_EXTENSIONS }],
    });
    if (typeof picked !== "string") return;
    setBusy(true);
    try {
      const savedSettings = await importAudio(picked, kind);
      setSettings((current) => {
        if (!current) return savedSettings;
        const added = savedSettings.clips.find(
          (clip) => !current.clips.some((item) => item.id === clip.id),
        );
        if (!added) return current;
        return { ...current, clips: [...current.clips, added] };
      });
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function removeClip(id: string) {
    const audio = previewRef.current;
    if (audio?.dataset.clipId === id) {
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
      delete audio.dataset.clipId;
      setPreviewId(null);
    }
    onReleaseClip(id);
    setBusy(true);
    setError("");
    try {
      await deleteAudio(id);
      setSettings((current) => {
        if (!current) return current;
        const clear = (value: string | null) => (value === id ? null : value);
        return {
          ...current,
          clips: current.clips.filter((clip) => clip.id !== id),
          workMusicId: clear(current.workMusicId),
          breakMusicId: clear(current.breakMusicId),
          phaseEndSoundId: clear(current.phaseEndSoundId),
          phaseStartSoundId: clear(current.phaseStartSoundId),
          reminderSoundId: clear(current.reminderSoundId),
        };
      });
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    if (!settings) return;
    setBusy(true);
    setError("");
    setSaved(false);
    try {
      const next = await saveSettings({
        ...settings,
        processes: lines(processes),
        titleKeywords: lines(keywords),
      });
      setSettings(next);
      setProcesses(next.processes.join("\n"));
      setKeywords(next.titleKeywords.join("\n"));
      setSaved(true);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  const music = settings.clips.filter((clip) => clip.kind === "music");
  const sounds = settings.clips.filter((clip) => clip.kind === "sound");

  return (
    <form className="form" onSubmit={onSubmit}>
      <h2>Настройки</h2>
      <NumberField
        label="Работа, минуты"
        min={1}
        max={180}
        value={settings.workMinutes}
        onChange={(value) => update({ workMinutes: value })}
      />
      <NumberField
        label={settings.longBreaks ? "Короткий перерыв, минуты" : "Перерыв, минуты"}
        min={1}
        max={180}
        value={settings.shortBreakMinutes}
        onChange={(value) => update({ shortBreakMinutes: value })}
      />
      <label className="check">
        <input
          type="checkbox"
          checked={settings.longBreaks}
          onChange={(event) => update({ longBreaks: event.target.checked })}
        />
        Длинные перерывы
      </label>
      {settings.longBreaks && (
        <>
          <NumberField
            label="Длинный перерыв, минуты"
            min={1}
            max={180}
            value={settings.longBreakMinutes}
            onChange={(value) => update({ longBreakMinutes: value })}
          />
          <NumberField
            label="Циклов до длинного перерыва"
            min={1}
            max={12}
            value={settings.cyclesBeforeLongBreak}
            onChange={(value) => update({ cyclesBeforeLongBreak: value })}
          />
        </>
      )}
      <label className="check">
        <input
          type="checkbox"
          checked={settings.autoAdvance}
          onChange={(event) => update({ autoAdvance: event.target.checked })}
        />
        Следующая фаза начинается сама
      </label>
      <label className="check">
        <input
          type="checkbox"
          checked={settings.pauseOnIdle}
          onChange={(event) => update({ pauseOnIdle: event.target.checked })}
        />
        Пауза при простое
      </label>
      {settings.pauseOnIdle && (
        <NumberField
          label="Порог простоя, секунды"
          min={10}
          max={3600}
          value={settings.idleThresholdSeconds}
          onChange={(value) => update({ idleThresholdSeconds: value })}
        />
      )}
      <p className="hint">
        Длительности применяются со следующей фазы. Чёрный список — сразу. Пауза при
        простое тоже, если она включена. По умолчанию порог 3 минуты, чтобы чтение без
        мыши не срывало таймер.
      </p>
      <label>
        Процессы, по одному в строке
        <textarea
          value={processes}
          spellCheck={false}
          onChange={(event) => {
            setProcesses(event.target.value);
            setSaved(false);
          }}
        />
      </label>
      <label>
        Ключевые слова заголовка
        <textarea
          value={keywords}
          spellCheck={false}
          onChange={(event) => {
            setKeywords(event.target.value);
            setSaved(false);
          }}
        />
      </label>
      <p className="hint">
        Браузер целиком не блокируется — только заголовки из списка. Имена процессов
        пишите как discord.exe. На macOS Discord и discord.exe — одно приложение.
        {MACOS &&
          " Заголовки окон доступны после разрешения в разделе «Универсальный доступ»."}
      </p>

      <h3>Музыка и звуки</h3>
      <div className="row">
        <button className="btn" type="button" disabled={busy} onClick={() => void addClip("music")}>
          Добавить музыку
        </button>
        <button className="btn" type="button" disabled={busy} onClick={() => void addClip("sound")}>
          Добавить звук
        </button>
      </div>
      {settings.clips.length > 0 && (
        <ul className="list">
          {settings.clips.map((clip) => (
            <li key={clip.id}>
              <div className="item-title">
                <span>{clip.name}</span>
                <span className="muted">{clip.kind === "music" ? "Музыка" : "Звук"}</span>
              </div>
              <label>
                Повторов
                <input
                  type="number"
                  min={1}
                  max={99}
                  disabled={clipRepeats(clip) === 0}
                  value={clipRepeats(clip) === 0 ? 1 : clipRepeats(clip)}
                  onChange={(event) => {
                    const value = Number(event.target.value);
                    if (value >= 1) setRepeats(clip.id, value);
                  }}
                />
              </label>
              <label className="check">
                <input
                  type="checkbox"
                  checked={clipRepeats(clip) === 0}
                  onChange={(event) => setRepeats(clip.id, event.target.checked ? 0 : 1)}
                />
                Бесконечно
              </label>
              <div className="row">
                <button
                  className="btn"
                  type="button"
                  disabled={!urls[clip.id]}
                  onClick={() => listen(clip)}
                >
                  {previewId === clip.id ? "Остановить" : "Прослушать"}
                </button>
                <button
                  className="btn"
                  type="button"
                  disabled={busy}
                  onClick={() => void removeClip(clip.id)}
                >
                  Удалить
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
      <label className="check">
        <input
          type="checkbox"
          checked={settings.continuousMusic}
          onChange={(event) => update({ continuousMusic: event.target.checked })}
        />
        Одна музыка на всю сессию
      </label>
      <ClipSelect
        label={settings.continuousMusic ? "Музыка" : "Музыка работы"}
        value={settings.workMusicId}
        clips={music}
        onChange={(workMusicId) => update({ workMusicId })}
      />
      {!settings.continuousMusic && (
        <ClipSelect
          label="Музыка перерыва"
          value={settings.breakMusicId}
          clips={music}
          onChange={(breakMusicId) => update({ breakMusicId })}
        />
      )}
      <ClipSelect
        label="Звук конца фазы"
        value={settings.phaseEndSoundId}
        clips={sounds}
        onChange={(phaseEndSoundId) => update({ phaseEndSoundId })}
      />
      <ClipSelect
        label="Звук начала фазы"
        value={settings.phaseStartSoundId}
        clips={sounds}
        onChange={(phaseStartSoundId) => update({ phaseStartSoundId })}
      />
      <ClipSelect
        label="Звук напоминания"
        value={settings.reminderSoundId}
        clips={sounds}
        onChange={(reminderSoundId) => update({ reminderSoundId })}
      />
      <label>
        Громкость
        <span className="volume-row">
          <input
            type="range"
            min={0}
            max={100}
            value={settings.volume}
            onChange={(event) => {
              const volume = clampVolume(Number(event.target.value));
              update({ volume });
              if (previewRef.current) previewRef.current.volume = volume / 100;
            }}
          />
          <button className="btn" type="button" onClick={onTest}>
            {previewId != null && previewId === (musicForTest()?.id ?? fallbackSound()?.id)
              ? "Остановить"
              : "Тест"}
          </button>
        </span>
      </label>
      <p className="hint">
        Файлы сохраняются сразу. Повторы, назначение и громкость — кнопкой «Сохранить».
        Одна музыка на всю сессию играет и на перерыве с того же места. «Бесконечно»
        крутит дорожку без остановки. Звук начала фазы играет, когда после перерыва
        начинается работа. Звук начала и конца можно выключить кнопкой на таймере.
        Пауза таймера ставит музыку на паузу. «Тест» играет добавленную музыку.
        Если музыки нет, играет sfxmint-ui-app-open-32.
      </p>

      {error && <p className="error">{error}</p>}
      {saved && <p className="saved">Сохранено</p>}
      <div className="row">
        <button className="btn primary" type="submit" disabled={busy}>
          Сохранить
        </button>
      </div>
    </form>
  );
}

function ClipSelect({
  label,
  value,
  clips,
  onChange,
}: {
  label: string;
  value: string | null;
  clips: AudioClip[];
  onChange: (value: string | null) => void;
}) {
  return (
    <label>
      {label}
      <select value={value ?? ""} onChange={(event) => onChange(event.target.value || null)}>
        <option value="">Тишина</option>
        {clips.map((clip) => (
          <option key={clip.id} value={clip.id}>
            {clip.name}
          </option>
        ))}
      </select>
    </label>
  );
}

function NumberField({
  label,
  value,
  min,
  max,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  const editing = useRef(false);
  const keepSelection = useRef(false);

  useEffect(() => {
    if (!editing.current) setText(String(value));
  }, [value]);

  function commit(raw: string) {
    if (!/^\d+$/.test(raw)) return;
    const next = Number(raw);
    if (next < min || next > max || next === value) return;
    onChange(next);
  }

  return (
    <label>
      {label}
      <input
        type="text"
        inputMode="numeric"
        autoComplete="off"
        spellCheck={false}
        value={text}
        onFocus={(event) => {
          editing.current = true;
          keepSelection.current = true;
          event.currentTarget.select();
        }}
        onMouseUp={(event) => {
          if (!keepSelection.current) return;
          event.preventDefault();
          keepSelection.current = false;
        }}
        onChange={(event) => {
          const raw = event.target.value;
          if (raw !== "" && !/^\d+$/.test(raw)) return;
          setText(raw);
          commit(raw);
        }}
        onBlur={() => {
          editing.current = false;
          const next = Number(text);
          if (!/^\d+$/.test(text) || next < min || next > max) {
            setText(String(value));
            return;
          }
          setText(String(next));
          if (next !== value) onChange(next);
        }}
      />
    </label>
  );
}

function lines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

function clampVolume(value: number): number {
  if (!Number.isFinite(value)) return 80;
  return Math.min(100, Math.max(0, Math.round(value)));
}

