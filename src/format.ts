import type { AudioClip, PauseReason, Phase } from "./types";

export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  const mm = String(minutes).padStart(2, "0");
  const ss = String(seconds).padStart(2, "0");
  if (hours > 0) return `${hours}:${mm}:${ss}`;
  return `${mm}:${ss}`;
}

export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  if (hours > 0) return `${hours} ч ${minutes} мин`;
  if (minutes > 0 && seconds > 0) return `${minutes} мин ${seconds} с`;
  if (minutes > 0) return `${minutes} мин`;
  return `${seconds} с`;
}

export function formatWhen(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString("ru-RU");
}

export function phaseTitle(phase: Phase): string {
  switch (phase) {
    case "ready":
      return "Готово";
    case "working":
      return "Работа";
    case "shortBreak":
      return "Короткий перерыв";
    case "longBreak":
      return "Длинный перерыв";
  }
}

export function clipRepeats(clip: Pick<AudioClip, "repeats" | "loop">): number {
  if (typeof clip.repeats === "number" && Number.isFinite(clip.repeats)) {
    if (clip.repeats <= 0) return 0;
    return Math.min(99, Math.max(1, Math.round(clip.repeats)));
  }
  return clip.loop ? 0 : 1;
}

export function pluralSessions(count: number): string {
  const value = Math.abs(Math.trunc(count));
  const mod10 = value % 10;
  const mod100 = value % 100;
  const word =
    mod10 === 1 && mod100 !== 11
      ? "сессия"
      : mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)
        ? "сессии"
        : "сессий";
  return `${value} ${word}`;
}

export function periodStart(kind: "week" | "month" | "year", now = new Date()): string {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  if (kind === "year") start.setMonth(0, 1);
  else if (kind === "month") start.setDate(1);
  else {
    const day = start.getDay();
    const mondayOffset = day === 0 ? 6 : day - 1;
    start.setDate(start.getDate() - mondayOffset);
  }
  start.setHours(0, 0, 0, 0);
  return start.toISOString();
}

export function reasonLabel(reason: PauseReason): string {
  switch (reason) {
    case "idle":
      return "простой";
    case "blacklist":
      return "чёрный список";
    case "manual":
      return "пауза";
  }
}
