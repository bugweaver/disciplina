import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AudioKind,
  SessionRecord,
  SessionSnapshot,
  Settings,
  TaskBoard,
  TaskScope,
} from "./types";

export function getState(): Promise<SessionSnapshot> {
  return invoke("get_state");
}

export function getTasks(): Promise<TaskBoard> {
  return invoke("get_tasks");
}

export function addTask(scope: TaskScope, text: string): Promise<TaskBoard> {
  return invoke("add_task", { scope, text });
}

export function setTaskDone(id: string, done: boolean): Promise<TaskBoard> {
  return invoke("set_task_done", { id, done });
}

export function deleteTask(id: string): Promise<TaskBoard> {
  return invoke("delete_task", { id });
}

export function getSettings(): Promise<Settings> {
  return invoke("get_settings");
}

export function getHistory(): Promise<SessionRecord[]> {
  return invoke("get_history");
}

export function deleteHistory(
  startedAt: string | null,
  since: string | null,
): Promise<SessionRecord[]> {
  return invoke("delete_history", { startedAt, since });
}

export function startSession(): Promise<SessionSnapshot> {
  return invoke("start_session");
}

export function stopSession(): Promise<SessionRecord> {
  return invoke("stop_session");
}

export function pauseManual(): Promise<SessionSnapshot> {
  return invoke("pause_manual");
}

export function resumeManual(): Promise<SessionSnapshot> {
  return invoke("resume_manual");
}

export function skipPhase(): Promise<SessionSnapshot> {
  return invoke("skip_phase");
}

export function continuePhase(): Promise<SessionSnapshot> {
  return invoke("continue_phase");
}

export function saveSettings(settings: Settings): Promise<Settings> {
  return invoke("save_settings", { settings });
}

export function importAudio(path: string, kind: AudioKind): Promise<Settings> {
  return invoke("import_audio", { path, kind });
}

export function deleteAudio(id: string): Promise<Settings> {
  return invoke("delete_audio", { id });
}

export function audioPath(fileName: string): Promise<string> {
  return invoke("audio_path", { fileName });
}

export function onState(
  handler: (snapshot: SessionSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<SessionSnapshot>("session://state", (event) => {
    handler(event.payload);
  });
}

export function onTasks(handler: (board: TaskBoard) => void): Promise<UnlistenFn> {
  return listen<TaskBoard>("session://tasks", (event) => {
    handler(event.payload);
  });
}

export function onSummary(
  handler: (record: SessionRecord) => void,
): Promise<UnlistenFn> {
  return listen<SessionRecord>("session://summary", (event) => {
    handler(event.payload);
  });
}

export function onSettings(handler: (settings: Settings) => void): Promise<UnlistenFn> {
  return listen<Settings>("session://settings", (event) => {
    handler(event.payload);
  });
}

export async function retry<T>(action: () => Promise<T>, attempts = 8): Promise<T> {
  let last: unknown;
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    try {
      return await action();
    } catch (error) {
      last = error;
      await new Promise((resolve) => setTimeout(resolve, 40 * (attempt + 1)));
    }
  }
  throw last;
}

export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error && error.message) return error.message;
  return "Не удалось выполнить команду";
}
