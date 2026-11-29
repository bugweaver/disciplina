import { useEffect, useRef, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { convertFileSrc } from "@tauri-apps/api/core";
import { audioPath, deleteAudio, errorText, getSettings, importAudio, saveSettings } from "./api";
import type { AudioClip, AudioKind, Settings } from "./types";

const AUDIO_EXTENSIONS = ["mp3", "wav", "ogg", "m4a", "aac", "flac", "webm"];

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

  function setLoop(id: string, value: boolean) {
    setSettings((current) =>
      current
        ? {
            ...current,
            clips: current.clips.map((clip) => (clip.id === id ? { ...clip, loop: value } : clip)),
          }
        : current,
    );
    if (previewRef.current?.dataset.clipId === id) previewRef.current.loop = value;
    setSaved(false);
  }

  function listen(clip: AudioClip) {
    const url = urls[clip.id];
    if (!url) return;
    let audio = previewRef.current;
    if (!audio) {
      audio = new Audio();
      audio.preload = "auto";
      audio.addEventListener("ended", () => setPreviewId(null));
      previewRef.current = audio;
    }
    if (previewId === clip.id && !audio.paused) {
      audio.pause();
      setPreviewId(null);
      return;
    }
    audio.loop = clip.loop;
    audio.volume = (settings?.volume ?? 80) / 100;
    if (audio.dataset.clipId !== clip.id) {
      audio.src = url;
      audio.dataset.clipId = clip.id;
    }
    audio.currentTime = 0;
    void audio.play().catch((err: unknown) => setError(errorText(err)));
    setPreviewId(clip.id);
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
        label="Короткий перерыв, минуты"
        min={1}
        max={180}
        value={settings.shortBreakMinutes}
        onChange={(value) => update({ shortBreakMinutes: value })}
      />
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
        пишите как discord.exe.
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
              <label className="check">
                <input
                  type="checkbox"
                  checked={clip.loop}
                  onChange={(event) => setLoop(clip.id, event.target.checked)}
                />
                Зациклить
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
        label="Звук напоминания"
        value={settings.reminderSoundId}
        clips={sounds}
        onChange={(reminderSoundId) => update({ reminderSoundId })}
      />
      <label>
        Громкость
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
      </label>
      <p className="hint">
        Файлы сохраняются сразу. Цикл, назначение и громкость — кнопкой «Сохранить».
        Одна музыка на всю сессию играет и на перерыве с того же места. Включите
        «Зациклить» у дорожки, чтобы она не заканчивалась. Пауза таймера ставит музыку
        на паузу.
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
  return (
    <label>
      {label}
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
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
