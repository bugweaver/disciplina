import { useEffect, useState, type FormEvent } from "react";
import { errorText, getSettings, saveSettings } from "./api";
import type { Settings } from "./types";

export function SettingsScreen() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [processes, setProcesses] = useState("");
  const [keywords, setKeywords] = useState("");
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);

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

  if (!settings) {
    return <p className="loading">{error || "Загрузка настроек…"}</p>;
  }

  function update(patch: Partial<Settings>) {
    setSettings((current) => (current ? { ...current, ...patch } : current));
    setSaved(false);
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
      <NumberField
        label="Порог простоя, секунды"
        min={10}
        max={3600}
        value={settings.idleThresholdSeconds}
        onChange={(value) => update({ idleThresholdSeconds: value })}
      />
      <p className="hint">
        Длительности применяются со следующей фазы. Чёрный список и порог простоя —
        сразу. Пока вы читаете и не трогаете мышь, таймер не должен срываться: по
        умолчанию порог 3 минуты.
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
