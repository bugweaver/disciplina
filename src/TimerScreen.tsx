import type { SessionSnapshot } from "./types";
import { formatClock, formatDuration, phaseTitle } from "./format";

export function TimerScreen({
  snap,
  busy,
  onStart,
  onPause,
  onResume,
  onStop,
  onSkip,
}: {
  snap: SessionSnapshot;
  busy: boolean;
  onStart: () => void;
  onPause: () => void;
  onResume: () => void;
  onStop: () => void;
  onSkip: () => void;
}) {
  const progress =
    snap.phaseTotalMs > 0
      ? Math.min(1, Math.max(0, 1 - snap.remainingMs / snap.phaseTotalMs))
      : 0;
  const autoPaused = snap.pause === "idle" || snap.pause === "blacklist";

  return (
    <>
      <header className="top">
        <h1 className="brand">Дисциплина</h1>
        <p className="phase">{phaseTitle(snap.phase)}</p>
      </header>
      <p className="time">{formatClock(snap.remainingMs)}</p>
      <div className="bar" aria-hidden="true">
        <span style={{ width: `${progress * 100}%` }} />
      </div>
      <p className="status">{statusText(snap)}</p>
      <p className="stats">
        <span>
          Помидор <strong>{snap.cycleIndex}</strong> из {snap.cyclesInSet}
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
        {snap.running && snap.pause === "manual" && (
          <button className="btn primary" type="button" disabled={busy} onClick={onResume}>
            Продолжить
          </button>
        )}
        {snap.running && !autoPaused && snap.pause !== "manual" && (
          <button className="btn" type="button" disabled={busy} onClick={onPause}>
            Пауза
          </button>
        )}
        {snap.running && (
          <>
            <button className="btn" type="button" disabled={busy} onClick={onStop}>
              Стоп
            </button>
            <button className="btn" type="button" disabled={busy} onClick={onSkip}>
              Пропустить
            </button>
          </>
        )}
      </div>
      <p className="hint">
        Игра, соцсеть или простой дольше порога ставят работу на паузу. Перерыв не
        проверяется.
      </p>
    </>
  );
}

function statusText(snap: SessionSnapshot): string {
  if (!snap.running) return "Нажмите «Старт», чтобы начать помидор";
  if (snap.pause === "manual") return "Пауза";
  if (snap.pause === "blacklist") {
    return `Пауза: ${snap.pauseApp || "приложение из чёрного списка"}`;
  }
  if (snap.pause === "idle") return "Пауза: нет активности";
  if (snap.phase === "shortBreak") return "Короткий перерыв";
  if (snap.phase === "longBreak") return "Длинный перерыв";
  return "Работа идёт";
}
