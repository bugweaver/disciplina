export type Phase = "ready" | "working" | "shortBreak" | "longBreak";

export type PauseReason = "manual" | "idle" | "blacklist";

export type AudioKind = "music" | "sound";

export interface AudioClip {
  id: string;
  name: string;
  kind: AudioKind;
  fileName: string;
  /** 0 plays until stopped. 1 plays once. */
  repeats: number;
  loop: boolean;
}

export interface Settings {
  workMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  cyclesBeforeLongBreak: number;
  idleThresholdSeconds: number;
  pauseOnIdle: boolean;
  processes: string[];
  titleKeywords: string[];
  clips: AudioClip[];
  workMusicId: string | null;
  breakMusicId: string | null;
  phaseEndSoundId: string | null;
  phaseStartSoundId: string | null;
  reminderSoundId: string | null;
  volume: number;
  continuousMusic: boolean;
  longBreaks: boolean;
  autoAdvance: boolean;
}

export interface Distraction {
  reason: PauseReason;
  app: string;
  title: string;
  durationMs: number;
}

export interface AppTotal {
  app: string;
  durationMs: number;
  count: number;
}

export interface SessionSnapshot {
  phase: Phase;
  running: boolean;
  remainingMs: number;
  phaseTotalMs: number;
  pause: PauseReason | null;
  pauseApp: string;
  pauseTitle: string;
  completedPomodoros: number;
  cycleIndex: number;
  cyclesInSet: number;
  pureWorkMs: number;
  pausedMs: number;
  breakMs: number;
  reminderVisible: boolean;
  awaitingNext: boolean;
}

export interface SessionRecord {
  startedAt: string;
  endedAt: string;
  pureWorkMs: number;
  pausedMs: number;
  breakMs: number;
  completedPomodoros: number;
  distractions: Distraction[];
  apps: AppTotal[];
}

export type TaskScope = "session" | "day";

export interface Task {
  id: string;
  text: string;
  done: boolean;
}

export interface TaskBoard {
  revision: number;
  day: string;
  session: number;
  sessionTasks: Task[];
  dayTasks: Task[];
}
