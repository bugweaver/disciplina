import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  addTask,
  continuePhase,
  deleteHistory,
  deleteTask,
  errorText,
  getHistory,
  getState,
  getTasks,
  retry,
  onState,
  onSummary,
  onTasks,
  pauseManual,
  resumeManual,
  setTaskDone,
  skipPhase,
  startSession,
  stopSession,
} from "./api";
import { ReminderScreen } from "./ReminderScreen";
import { SettingsScreen } from "./SettingsScreen";
import { SummaryScreen } from "./SummaryScreen";
import { TaskPanel } from "./TaskPanel";
import { useSessionAudio } from "./sessionAudio";
import { TimerScreen } from "./TimerScreen";
import type { SessionRecord, SessionSnapshot, Task, TaskBoard, TaskScope } from "./types";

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
  const [tasks, setTasks] = useState<TaskBoard | null>(null);
  const [tasksLoaded, setTasksLoaded] = useState(false);
  const { primeWork, primeResume, releaseClip, cuesPlaying, stopCues } = useSessionAudio(snap);

  useEffect(() => {
    let unlistenState: (() => void) | undefined;
    let unlistenSummary: (() => void) | undefined;
    let unlistenTasks: (() => void) | undefined;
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
        const stopTasks = await onTasks((next) => {
          if (!alive) return;
          setTasks((current) => (current && next.revision < current.revision ? current : next));
          setTasksLoaded(true);
        });
        if (!alive) {
          stopState();
          stopSummary();
          stopTasks();
          return;
        }
        unlistenState = stopState;
        unlistenSummary = stopSummary;
        unlistenTasks = stopTasks;
        try {
          const board = await getTasks();
          if (!alive) return;
          setTasks((current) => (current && board.revision < current.revision ? current : board));
        } catch (err) {
          if (alive) setError(errorText(err));
        } finally {
          if (alive) setTasksLoaded(true);
        }
      } catch (err) {
        if (alive) setError(errorText(err));
      }
    })();
    return () => {
      alive = false;
      unlistenState?.();
      unlistenSummary?.();
      unlistenTasks?.();
    };
  }, []);

  function takeTasks(next: TaskBoard) {
    setTasks((current) => (current && next.revision < current.revision ? current : next));
  }

  function mapTasks(change: (task: Task) => Task | null) {
    setTasks((current) => {
      if (!current) return current;
      const apply = (list: Task[]) =>
        list.flatMap((task) => {
          const next = change(task);
          return next ? [next] : [];
        });
      return {
        ...current,
        sessionTasks: apply(current.sessionTasks),
        dayTasks: apply(current.dayTasks),
      };
    });
  }

  function onAddTask(scope: TaskScope, text: string) {
    setError("");
    return addTask(scope, text)
      .then((board) => {
        takeTasks(board);
      })
      .catch((err: unknown) => {
        setError(errorText(err));
        throw err;
      });
  }

  function onToggleTask(id: string, done: boolean) {
    setError("");
    mapTasks((task) => (task.id === id ? { ...task, done } : task));
    void setTaskDone(id, done)
      .then(takeTasks)
      .catch((err: unknown) => {
        setError(errorText(err));
        void getTasks().then(takeTasks).catch(() => undefined);
      });
  }

  function onDeleteTask(id: string) {
    setError("");
    mapTasks((task) => (task.id === id ? null : task));
    void deleteTask(id)
      .then(takeTasks)
      .catch((err: unknown) => {
        setError(errorText(err));
        void getTasks().then(takeTasks).catch(() => undefined);
      });
  }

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
      <div className={view === "timer" ? "screen timer" : "screen"}>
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
      {view === "timer" && snap && tasksLoaded && (
        <TaskPanel
          sessionTasks={tasks?.sessionTasks ?? []}
          dayTasks={tasks?.dayTasks ?? []}
          onAdd={onAddTask}
          onToggle={onToggleTask}
          onDelete={onDeleteTask}
        />
      )}
      {view === "timer" && snap && !tasksLoaded && (
        <p className="hint tasks">Загрузка задач…</p>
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
      </div>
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
