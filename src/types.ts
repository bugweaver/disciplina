export type Phase = "ready" | "working" | "shortBreak" | "longBreak";

export type PauseReason = "manual" | "idle" | "blacklist";

export interface Settings {
  workMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  cyclesBeforeLongBreak: number;
  idleThresholdSeconds: number;
  processes: string[];
  titleKeywords: string[];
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
