import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { audioPath, getSettings, onSettings, retry } from "./api";
import type { AudioClip, AudioKind, Phase, SessionSnapshot, Settings } from "./types";

const SILENT_WAV =
  "data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEARKwAAIhYAQACABAAZGF0YQAAAAA=";

function timed(phase: Phase): boolean {
  return phase === "working" || phase === "shortBreak" || phase === "longBreak";
}

function musicId(settings: Settings, phase: Phase): string | null {
  if (phase !== "working" && phase !== "shortBreak" && phase !== "longBreak") return null;
  if (settings.continuousMusic || phase === "working") return settings.workMusicId;
  return settings.breakMusicId;
}

function findClip(
  settings: Settings,
  id: string | null,
  kind: AudioKind,
): AudioClip | null {
  if (!id) return null;
  return settings.clips.find((clip) => clip.id === id && clip.kind === kind) ?? null;
}

function element(
  ref: { current: HTMLAudioElement | null },
  onEnded?: (audio: HTMLAudioElement) => void,
): HTMLAudioElement {
  if (!ref.current) {
    const audio = new Audio();
    audio.preload = "auto";
    if (onEnded) audio.addEventListener("ended", () => onEnded(audio));
    ref.current = audio;
  }
  return ref.current;
}

function unlockElement(audio: HTMLAudioElement) {
  if (audio.dataset.clipId) return;
  audio.src = SILENT_WAV;
  void audio
    .play()
    .then(() => {
      audio.pause();
      if (audio.dataset.clipId) return;
      audio.removeAttribute("src");
      audio.load();
    })
    .catch(() => undefined);
}

function releaseElement(audio: HTMLAudioElement) {
  audio.pause();
  audio.removeAttribute("src");
  audio.load();
  delete audio.dataset.clipId;
  delete audio.dataset.ended;
}

export function useSessionAudio(snap: SessionSnapshot | null) {
  const snapRef = useRef(snap);
  snapRef.current = snap;
  const settingsRef = useRef<Settings | null>(null);
  const urlsRef = useRef<Map<string, string>>(new Map());
  const musicRef = useRef<HTMLAudioElement | null>(null);
  const phaseRef = useRef<HTMLAudioElement | null>(null);
  const reminderRef = useRef<HTMLAudioElement | null>(null);
  const prevRef = useRef<SessionSnapshot | null>(null);
  const ticketRef = useRef(0);
  const [settings, setSettings] = useState<Settings | null>(null);

  const musicElement = useCallback(
    () =>
      element(musicRef, (audio) => {
        audio.dataset.ended = "1";
      }),
    [],
  );

  const playClip = useCallback((audio: HTMLAudioElement, clip: AudioClip, restart: boolean) => {
    const url = urlsRef.current.get(clip.id);
    const settingsNow = settingsRef.current;
    if (!url || !settingsNow) return;
    audio.loop = clip.loop;
    audio.volume = settingsNow.volume / 100;
    if (audio.dataset.clipId !== clip.id) {
      audio.src = url;
      audio.dataset.clipId = clip.id;
      delete audio.dataset.ended;
    } else if (restart) {
      delete audio.dataset.ended;
      try {
        audio.currentTime = 0;
      } catch {
        // A source that has not loaded yet already starts at the beginning.
      }
    }
    if (audio.dataset.ended === "1") return;
    if (audio.paused) void audio.play().catch(() => undefined);
  }, []);

  const primeWork = useCallback(() => {
    unlockElement(element(phaseRef));
    unlockElement(element(reminderRef));
    const current = settingsRef.current;
    if (!current) return;
    const clip = findClip(current, current.workMusicId, "music");
    if (!clip) return;
    playClip(musicElement(), clip, true);
  }, [musicElement, playClip]);

  const primeResume = useCallback(() => {
    unlockElement(element(phaseRef));
    unlockElement(element(reminderRef));
    const current = settingsRef.current;
    const currentSnap = snapRef.current;
    if (!current || !currentSnap) return;
    const clip = findClip(current, musicId(current, currentSnap.phase), "music");
    if (!clip) return;
    playClip(musicElement(), clip, false);
  }, [musicElement, playClip]);

  const releaseClip = useCallback((id: string) => {
    for (const audio of [musicRef.current, phaseRef.current, reminderRef.current]) {
      if (audio?.dataset.clipId === id) releaseElement(audio);
    }
    urlsRef.current.delete(id);
  }, []);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;

    const apply = (next: Settings) => {
      const ticket = ++ticketRef.current;
      void Promise.all(
        next.clips.map(async (clip) => {
          try {
            const path = await audioPath(clip.fileName);
            return [clip.id, convertFileSrc(path)] as const;
          } catch {
            return [clip.id, ""] as const;
          }
        }),
      ).then((pairs) => {
        if (!alive || ticketRef.current !== ticket) return;
        urlsRef.current = new Map(pairs.filter(([, url]) => url));
        settingsRef.current = next;
        setSettings(next);
      });
    };

    void retry(getSettings)
      .then(apply)
      .catch(() => undefined);
    void onSettings((next) => apply(next)).then((stop) => {
      if (!alive) stop();
      else unlisten = stop;
    });

    return () => {
      alive = false;
      unlisten?.();
      for (const audio of [musicRef.current, phaseRef.current, reminderRef.current]) {
        if (audio) releaseElement(audio);
      }
    };
  }, []);

  useEffect(() => {
    if (!snap || !settings) return;
    const prev = prevRef.current;
    const music = musicElement();
    const phaseAudio = element(phaseRef);
    const reminderAudio = element(reminderRef);
    const volume = settings.volume / 100;
    music.volume = volume;
    phaseAudio.volume = volume;
    reminderAudio.volume = volume;

    const active =
      snap.running && snap.pause === null
        ? findClip(settings, musicId(settings, snap.phase), "music")
        : null;
    if (!active) {
      music.pause();
    } else {
      const clipChanged = music.dataset.clipId !== active.id;
      const becameRunning = !prev?.running;
      const phaseChanged = prev !== null && prev.phase !== snap.phase;
      const restartForPhase = phaseChanged && !settings.continuousMusic;
      playClip(music, active, clipChanged || becameRunning || restartForPhase);
    }

    const phaseClip = findClip(settings, settings.phaseEndSoundId, "sound");
    if (phaseClip && phaseAudio.dataset.clipId === phaseClip.id) {
      phaseAudio.loop = phaseClip.loop;
    }
    if (
      prev?.running &&
      snap.running &&
      prev.phase !== snap.phase &&
      timed(prev.phase) &&
      timed(snap.phase)
    ) {
      if (phaseClip) playClip(phaseAudio, phaseClip, true);
      else phaseAudio.pause();
    }

    const reminderClip = findClip(settings, settings.reminderSoundId, "sound");
    if (reminderClip && reminderAudio.dataset.clipId === reminderClip.id) {
      reminderAudio.loop = reminderClip.loop;
    }
    if (prev && !prev.reminderVisible && snap.reminderVisible && reminderClip) {
      playClip(reminderAudio, reminderClip, true);
    }
    if (!snap.reminderVisible && (!reminderClip || reminderClip.loop)) {
      reminderAudio.pause();
    }
    if (!snap.running) {
      phaseAudio.pause();
      reminderAudio.pause();
    }

    prevRef.current = snap;
  }, [musicElement, playClip, settings, snap]);

  return { primeWork, primeResume, releaseClip };
}
