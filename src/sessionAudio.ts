import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { audioPath, getSettings, onSettings, retry } from "./api";
import { clipRepeats } from "./format";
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

function cueActive(audio: HTMLAudioElement | null): boolean {
  return !!audio && audio.dataset.playing === "1" && audio.dataset.ended !== "1";
}

function element(
  ref: { current: HTMLAudioElement | null },
  onEnded: (audio: HTMLAudioElement) => void,
): HTMLAudioElement {
  if (!ref.current) {
    const audio = new Audio();
    audio.preload = "auto";
    audio.addEventListener("ended", () => onEnded(audio));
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
  delete audio.dataset.playing;
  delete audio.dataset.repeats;
  delete audio.dataset.played;
}

function finishPlayback(audio: HTMLAudioElement) {
  audio.pause();
  audio.dataset.ended = "1";
  audio.dataset.playing = "0";
}

export function useSessionAudio(snap: SessionSnapshot | null) {
  const snapRef = useRef(snap);
  snapRef.current = snap;
  const settingsRef = useRef<Settings | null>(null);
  const urlsRef = useRef<Map<string, string>>(new Map());
  const musicRef = useRef<HTMLAudioElement | null>(null);
  const phaseRef = useRef<HTMLAudioElement | null>(null);
  const phaseStartRef = useRef<HTMLAudioElement | null>(null);
  const reminderRef = useRef<HTMLAudioElement | null>(null);
  const prevRef = useRef<SessionSnapshot | null>(null);
  const ticketRef = useRef(0);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [cuesPlaying, setCuesPlaying] = useState(false);

  const refreshCues = useCallback(() => {
    setCuesPlaying(cueActive(phaseRef.current) || cueActive(phaseStartRef.current));
  }, []);

  const handleEnded = useCallback(
    (audio: HTMLAudioElement) => {
      const repeats = Number(audio.dataset.repeats ?? "1");
      if (repeats === 0) return;
      const played = Number(audio.dataset.played ?? "0") + 1;
      audio.dataset.played = String(played);
      if (played < repeats) {
        try {
          audio.currentTime = 0;
        } catch {
          // A source that has not loaded yet already starts at the beginning.
        }
        void audio.play().catch(() => {
          audio.dataset.playing = "0";
          refreshCues();
        });
        return;
      }
      audio.dataset.ended = "1";
      audio.dataset.playing = "0";
      refreshCues();
    },
    [refreshCues],
  );

  const musicElement = useCallback(() => element(musicRef, handleEnded), [handleEnded]);

  const playClip = useCallback(
    (audio: HTMLAudioElement, clip: AudioClip, restart: boolean) => {
      const url = urlsRef.current.get(clip.id);
      const settingsNow = settingsRef.current;
      if (!url || !settingsNow) return;
      const repeats = clipRepeats(clip);
      audio.loop = repeats === 0;
      audio.dataset.repeats = String(repeats);
      audio.volume = settingsNow.volume / 100;
      const clipChanged = audio.dataset.clipId !== clip.id;
      if (clipChanged) {
        audio.src = url;
        audio.dataset.clipId = clip.id;
        delete audio.dataset.ended;
        audio.dataset.played = "0";
      } else if (restart) {
        delete audio.dataset.ended;
        audio.dataset.played = "0";
        try {
          audio.currentTime = 0;
        } catch {
          // A source that has not loaded yet already starts at the beginning.
        }
      }
      if (audio.dataset.ended === "1") return;
      audio.dataset.playing = "1";
      if (audio.paused) {
        void audio.play().catch(() => {
          audio.dataset.playing = "0";
          refreshCues();
        });
      }
      refreshCues();
    },
    [refreshCues],
  );

  const primeWork = useCallback(() => {
    unlockElement(element(phaseRef, handleEnded));
    unlockElement(element(phaseStartRef, handleEnded));
    unlockElement(element(reminderRef, handleEnded));
    const current = settingsRef.current;
    if (!current) return;
    const clip = findClip(current, current.workMusicId, "music");
    if (!clip) return;
    playClip(musicElement(), clip, true);
  }, [handleEnded, musicElement, playClip]);

  const primeResume = useCallback(() => {
    unlockElement(element(phaseRef, handleEnded));
    unlockElement(element(phaseStartRef, handleEnded));
    unlockElement(element(reminderRef, handleEnded));
    const current = settingsRef.current;
    const currentSnap = snapRef.current;
    if (!current || !currentSnap) return;
    const clip = findClip(current, musicId(current, currentSnap.phase), "music");
    if (!clip) return;
    playClip(musicElement(), clip, false);
  }, [handleEnded, musicElement, playClip]);

  const releaseClip = useCallback(
    (id: string) => {
      for (const audio of [
        musicRef.current,
        phaseRef.current,
        phaseStartRef.current,
        reminderRef.current,
      ]) {
        if (audio?.dataset.clipId === id) releaseElement(audio);
      }
      urlsRef.current.delete(id);
      refreshCues();
    },
    [refreshCues],
  );

  const stopCues = useCallback(() => {
    for (const audio of [phaseRef.current, phaseStartRef.current]) {
      if (audio) finishPlayback(audio);
    }
    setCuesPlaying(false);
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
      for (const audio of [
        musicRef.current,
        phaseRef.current,
        phaseStartRef.current,
        reminderRef.current,
      ]) {
        if (audio) releaseElement(audio);
      }
    };
  }, []);

  useEffect(() => {
    if (!snap || !settings) return;
    const prev = prevRef.current;
    const music = musicElement();
    const phaseAudio = element(phaseRef, handleEnded);
    const phaseStartAudio = element(phaseStartRef, handleEnded);
    const reminderAudio = element(reminderRef, handleEnded);
    const volume = settings.volume / 100;
    music.volume = volume;
    phaseAudio.volume = volume;
    phaseStartAudio.volume = volume;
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

    const syncRepeats = (audio: HTMLAudioElement, clip: AudioClip | null) => {
      if (!clip || audio.dataset.clipId !== clip.id) return;
      const repeats = clipRepeats(clip);
      audio.loop = repeats === 0;
      audio.dataset.repeats = String(repeats);
    };
    const phaseClip = findClip(settings, settings.phaseEndSoundId, "sound");
    const phaseStartClip = findClip(settings, settings.phaseStartSoundId, "sound");
    syncRepeats(phaseAudio, phaseClip);
    syncRepeats(phaseStartAudio, phaseStartClip);

    const becameWaiting =
      !!prev?.running && snap.running && !prev.awaitingNext && snap.awaitingNext;
    const phaseChanged =
      !!prev?.running &&
      snap.running &&
      prev.phase !== snap.phase &&
      timed(prev.phase) &&
      timed(snap.phase) &&
      !prev.awaitingNext;
    if ((becameWaiting || phaseChanged) && phaseClip) playClip(phaseAudio, phaseClip, true);
    else if (!phaseClip) {
      phaseAudio.pause();
      phaseAudio.dataset.playing = "0";
    }

    const workAfterBreak =
      snap.running &&
      !snap.awaitingNext &&
      snap.phase === "working" &&
      !!prev &&
      (prev.phase === "shortBreak" || prev.phase === "longBreak");
    if (workAfterBreak && phaseStartClip) playClip(phaseStartAudio, phaseStartClip, true);
    else if (!phaseStartClip) {
      phaseStartAudio.pause();
      phaseStartAudio.dataset.playing = "0";
    }

    const reminderClip = findClip(settings, settings.reminderSoundId, "sound");
    syncRepeats(reminderAudio, reminderClip);
    if (prev && !prev.reminderVisible && snap.reminderVisible && reminderClip) {
      playClip(reminderAudio, reminderClip, true);
    }
    if (!snap.reminderVisible && (!reminderClip || clipRepeats(reminderClip) === 0)) {
      reminderAudio.pause();
      reminderAudio.dataset.playing = "0";
    }
    if (!snap.running) {
      finishPlayback(phaseAudio);
      finishPlayback(phaseStartAudio);
      reminderAudio.pause();
      reminderAudio.dataset.playing = "0";
    }
    refreshCues();

    prevRef.current = snap;
  }, [handleEnded, musicElement, playClip, refreshCues, settings, snap]);

  return { primeWork, primeResume, releaseClip, cuesPlaying, stopCues };
}
