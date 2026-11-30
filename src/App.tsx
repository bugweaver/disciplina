import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  continuePhase,
  deleteHistory,
  errorText,
  getHistory,
  getState,
  retry,
  onState,
  onSummary,
  pauseManual,
  resumeManual,
  skipPhase,
  startSession,
  stopSession,
} from "./api";
import { ReminderScreen } from "./ReminderScreen";
import { SettingsScreen } from "./SettingsScreen";
import { SummaryScreen } from "./SummaryScreen";
import { useSessionAudio } from "./sessionAudio";
import { TimerScreen } from "./TimerScreen";
import type { SessionRecord, SessionSnapshot } from "./types";

type View = "timer" | "settings" | "summary";

function windowLabel(): string {
  try {
    return getCurrentWindow().label;
  } catch {
    return "main";
  }
}

export default function App() {
  if (windowLabel() === "reminder") return <ReminderApp />;
  return <MainApp />;
}

function ReminderApp() {
  const [snap, setSnap] = useState<SessionSnapshot | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let alive = true;
    (async () => {
      try {
        const initial = await retry(getState);
        if (alive) setSnap(initial);
        const stop = await onState((next) => setSnap(next));
        if (!alive) stop();
        else unlisten = stop;
      } catch {
        // The reminder has nothing to invoke outside the desktop window.
      }
    })();
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  return <ReminderScreen snap={snap} />;
}

function MainApp() {
  const [snap, setSnap] = useState<SessionSnapshot | null>(null);
  const [view, setView] = useState<View>("timer");
  const [record, setRecord] = useState<SessionRecord | null>(null);
  const [history, setHistory] = useState<SessionRecord[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const { primeWork, primeResume, releaseClip, cuesPlaying, stopCues } = useSessionAudio(snap);

  useEffect(() => {
    let unlistenState: (() => void) | undefined;
    let unlistenSummary: (() => void) | undefined;
    let alive = true;
    (async () => {
      try {
        const [initial, past] = await retry(() => Promise.all([getState(), getHistory()]));
        if (!alive) return;
        setSnap(initial);
        setHistory(past);
        const stopState = await onState((next) => setSnap(next));
        const stopSummary = await onSummary((next) => {
          setRecord(next);
          setView("summary");
          void getHistory().then(setHistory).catch(() => undefined);
        });
        if (!alive) {
          stopState();
          stopSummary();
          return;
        }
        unlistenState = stopState;
        unlistenSummary = stopSummary;
      } catch (err) {
        if (alive) setError(errorText(err));
      }
    })();
    return () => {
      alive = false;
      unlistenState?.();
      unlistenSummary?.();
    };
  }, []);

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main
      className="app"
      data-phase={snap?.phase ?? "ready"}
      data-paused={snap?.pause ?? "none"}
    >
      {view === "timer" && snap && (
        <TimerScreen
          snap={snap}
          busy={busy}
          cuesPlaying={cuesPlaying}
          onStart={() =>
            void run(async () => {
              primeWork();
              await startSession();
            })
          }
          onPause={() => void run(async () => { await pauseManual(); })}
          onResume={() =>
            void run(async () => {
              primeResume();
              await resumeManual();
            })
          }
          onStop={() =>
            void run(async () => {
              const summary = await stopSession();
              setRecord(summary);
              setView("summary");
              setHistory(await getHistory());
            })
          }
          onSkip={() => void run(async () => { await skipPhase(); })}
          onContinue={() => void run(async () => { await continuePhase(); })}
          onSilence={stopCues}
        />
      )}
      {view === "timer" && !snap && <p className="loading">Загрузка…</p>}
      {view === "settings" && <SettingsScreen onReleaseClip={releaseClip} />}
      {view === "summary" && (
        <SummaryScreen
          record={record}
          history={history}
          onSelect={(item) => {
            setRecord(item);
            setView("summary");
          }}
          onDeleteRecord={(startedAt) =>
            void run(async () => {
              const next = await deleteHistory(startedAt, null);
              setHistory(next);
              setRecord((current) => (current?.startedAt === startedAt ? null : current));
            })
          }
          onDeletePeriod={(since) =>
            void run(async () => {
              const next = await deleteHistory(null, since);
              setHistory(next);
              setRecord((current) => {
                if (!current) return current;
                const ended = Date.parse(current.endedAt);
                return Number.isFinite(ended) && ended >= Date.parse(since) ? null : current;
              });
            })
          }
        />
      )}
      {error && <p className="error">{error}</p>}
      <nav className="nav">
        <button
          type="button"
          className={view === "timer" ? "active" : undefined}
          onClick={() => setView("timer")}
        >
          Таймер
        </button>
        <button
          type="button"
          className={view === "settings" ? "active" : undefined}
          onClick={() => setView("settings")}
        >
          Настройки
        </button>
        <button
          type="button"
          className={view === "summary" ? "active" : undefined}
          onClick={() => setView("summary")}
        >
          Итог
        </button>
      </nav>
    </main>
  );
}
