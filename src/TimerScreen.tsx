import type { SessionSnapshot } from "./types";
import { formatClock, formatDuration, phaseTitle } from "./format";

export function TimerScreen({
  snap,
  busy,
  cuesPlaying,
  onStart,
  onPause,
  onResume,
  onStop,
  onSkip,
  onContinue,
  onSilence,
}: {
  snap: SessionSnapshot;
  busy: boolean;
  cuesPlaying: boolean;
  onStart: () => void;
  onPause: () => void;
  onResume: () => void;
  onStop: () => void;
  onSkip: () => void;
  onContinue: () => void;
  onSilence: () => void;
}) {
  const progress =
    snap.phaseTotalMs > 0
      ? Math.min(1, Math.max(0, 1 - snap.remainingMs / snap.phaseTotalMs))
      : 0;
  const autoPaused = snap.pause === "idle" || snap.pause === "blacklist";
  const awaiting = snap.awaitingNext;

  return (
    <div className="timer-main">
      <header className="top">
        <h1 className="brand">Disciplina</h1>
        <p className="phase">{phaseTitle(snap.phase)}</p>
      </header>
      <p className="time">{formatClock(snap.remainingMs)}</p>
      <div className="bar" aria-hidden="true">
        <span style={{ width: `${progress * 100}%` }} />
      </div>
      <p className="status">{statusText(snap)}</p>
      <p className="stats">
        <span>
          Сессия <strong>{snap.cycleIndex}</strong>
        </span>
        <span>
          Чистое <strong>{formatDuration(snap.pureWorkMs)}</strong>
        </span>
      </p>
      <div className="row">
        {!snap.running && (
          <button className="btn primary" type="button" disabled={busy} onClick={onStart}>
            Старт
          </button>
        )}
        {snap.running && awaiting && (
          <button className="btn primary" type="button" disabled={busy} onClick={onContinue}>
            Дальше
          </button>
        )}
        {snap.running && !awaiting && snap.pause === "manual" && (
          <button className="btn primary" type="button" disabled={busy} onClick={onResume}>
            Продолжить
          </button>
        )}
        {snap.running && !awaiting && !autoPaused && snap.pause !== "manual" && (
          <button className="btn" type="button" disabled={busy} onClick={onPause}>
            Пауза
          </button>
        )}
        {snap.running && (
          <button className="btn" type="button" disabled={busy} onClick={onStop}>
            Стоп
          </button>
        )}
        {snap.running && !awaiting && (
          <button className="btn" type="button" disabled={busy} onClick={onSkip}>
            Пропустить
          </button>
        )}
        {cuesPlaying && (
          <button className="btn" type="button" onClick={onSilence}>
            Выключить звук
          </button>
        )}
      </div>
    </div>
  );
}

function statusText(snap: SessionSnapshot): string {
  if (!snap.running) return "Нажмите «Старт», чтобы начать сессию";
  if (snap.awaitingNext) return "Нажмите «Дальше», чтобы начать следующую фазу";
  if (snap.pause === "manual") return "Пауза";
  if (snap.pause === "blacklist") {
    return `Пауза: ${snap.pauseApp || "приложение из чёрного списка"}`;
  }
  if (snap.pause === "idle") return "Пауза: нет активности";
  if (snap.phase === "shortBreak") return "Короткий перерыв";
  if (snap.phase === "longBreak") return "Длинный перерыв";
  return "Работа идёт";
}
