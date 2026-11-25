import type { PauseReason, Phase } from "./types";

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
