import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import type {
  LyricsResult,
  MediaCommand,
  MediaSnapshot,
  TimerKind,
  TimerRecord,
} from "../types/island";

interface CreateTimerOptions {
  kind?: TimerKind;
  repeat?: boolean;
}

export function playReminderChime(isReminder: boolean) {
  if (typeof window === "undefined") return;
  const AudioCtx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext?: typeof AudioContext })
      .webkitAudioContext;
  if (!AudioCtx) return;

  try {
    const ctx = new AudioCtx();
    const notes = isReminder ? [587.33, 880, 1174.66] : [523.25, 783.99];
    const start = ctx.currentTime;
    notes.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, start + idx * 0.11);
      gain.gain.setValueAtTime(0.001, start + idx * 0.11);
      gain.gain.exponentialRampToValueAtTime(0.08, start + idx * 0.11 + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.001, start + idx * 0.11 + 0.28);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(start + idx * 0.11);
      osc.stop(start + idx * 0.11 + 0.3);
    });
    window.setTimeout(() => {
      void ctx.close().catch(() => {});
    }, 900);
  } catch {
    // Ignore blocked audio context in headless/muted environments.
  }
}

interface MediaTimerStore {
  media: MediaSnapshot;
  mediaSyncedAtMs: number;
  lyrics: LyricsResult | null;
  lyricsTrackKey: string;
  lyricsLoading: boolean;
  timers: TimerRecord[];
  mediaSubscribed: boolean;
  notice: string | null;
  initMediaAndTimers: () => Promise<() => void>;
  sendMediaCommand: (command: MediaCommand) => Promise<void>;
  seekMedia: (deltaMs?: number, targetMs?: number) => Promise<void>;
  createTimer: (
    label: string,
    totalSeconds: number,
    options?: CreateTimerOptions,
  ) => Promise<void>;
  startTimer: (id: string) => Promise<void>;
  pauseTimer: (id: string) => Promise<void>;
  resetTimer: (id: string) => Promise<void>;
  snoozeTimer: (id: string, extraSeconds?: number) => Promise<void>;
  deleteTimer: (id: string) => Promise<void>;
  clearNotice: () => void;
  refreshLyricsForMedia: (media: MediaSnapshot) => Promise<void>;
}

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const EMPTY_MEDIA: MediaSnapshot = {
  hasSession: false,
  title: "",
  artist: "",
  album: "",
  sourceApp: "",
  status: "none",
  positionMs: 0,
  durationMs: 0,
  thumbnailDataUrl: null,
};

export const useMediaTimerStore = create<MediaTimerStore>((set, get) => ({
  media: EMPTY_MEDIA,
  mediaSyncedAtMs: typeof performance !== "undefined" ? performance.now() : 0,
  lyrics: null,
  lyricsTrackKey: "",
  lyricsLoading: false,
  timers: [],
  mediaSubscribed: false,
  notice: null,

  initMediaAndTimers: async () => {
    if (!isTauriRuntime()) {
      return () => {};
    }

    try {
      const [media, timers] = await Promise.all([
        invoke<MediaSnapshot>("subscribe_media"),
        invoke<TimerRecord[]>("list_timers"),
      ]);
      set({
        media,
        mediaSyncedAtMs: performance.now(),
        timers,
        mediaSubscribed: true,
      });
      void get().refreshLyricsForMedia(media);
    } catch (err) {
      set({ notice: err instanceof Error ? err.message : String(err) });
    }

    const unlistenMedia = await listen<MediaSnapshot>("media://updated", (event) => {
      set({ media: event.payload, mediaSyncedAtMs: performance.now() });
      void get().refreshLyricsForMedia(event.payload);
    });

    const unlistenTimers = await listen<TimerRecord[]>("timer://updated", (event) => {
      set({ timers: event.payload });
    });

    const unlistenCompleted = await listen<TimerRecord>("timer://completed", (event) => {
      const isReminder = event.payload.kind === "reminder";
      playReminderChime(isReminder);
      set({
        notice: isReminder
          ? `Reminder: ${event.payload.label}`
          : `Timer finished: ${event.payload.label}`,
      });
    });

    return () => {
      unlistenMedia();
      unlistenTimers();
      unlistenCompleted();
      if (get().mediaSubscribed) {
        void invoke("unsubscribe_media");
        set({ mediaSubscribed: false });
      }
    };
  },

  sendMediaCommand: async (command) => {
    if (!isTauriRuntime()) return;
    try {
      const media = await invoke<MediaSnapshot>("media_control", { command });
      set({ media, mediaSyncedAtMs: performance.now(), notice: null });
    } catch (err) {
      set({ notice: err instanceof Error ? err.message : String(err) });
    }
  },

  seekMedia: async (deltaMs, targetMs) => {
    if (!isTauriRuntime()) return;
    try {
      const media = await invoke<MediaSnapshot>("media_seek", {
        deltaMs: deltaMs ?? null,
        targetMs: targetMs ?? null,
      });
      set({ media, mediaSyncedAtMs: performance.now(), notice: null });
    } catch (err) {
      set({ notice: err instanceof Error ? err.message : String(err) });
    }
  },

  createTimer: async (label, totalSeconds, options) => {
    const kind: TimerKind = options?.kind ?? "timer";
    const repeat = Boolean(options?.repeat);
    if (!isTauriRuntime()) {
      const next: TimerRecord = {
        id: `preview-${Date.now()}`,
        label,
        totalSeconds,
        remainingSeconds: totalSeconds,
        status: "running",
        kind,
        repeat,
      };
      set((s) => ({ timers: [...s.timers, next] }));
      return;
    }

    try {
      const timers = await invoke<TimerRecord[]>("create_timer", {
        label,
        totalSeconds,
        autoStart: true,
        kind,
        repeat,
      });
      set({ timers, notice: null });
    } catch (err) {
      set({ notice: err instanceof Error ? err.message : String(err) });
    }
  },

  startTimer: async (id) => {
    if (!isTauriRuntime()) return;
    const timers = await invoke<TimerRecord[]>("start_timer", { id });
    set({ timers });
  },

  pauseTimer: async (id) => {
    if (!isTauriRuntime()) return;
    const timers = await invoke<TimerRecord[]>("pause_timer", { id });
    set({ timers });
  },

  resetTimer: async (id) => {
    if (!isTauriRuntime()) return;
    const timers = await invoke<TimerRecord[]>("reset_timer", { id });
    set({ timers });
  },

  snoozeTimer: async (id, extraSeconds = 300) => {
    if (!isTauriRuntime()) {
      set((s) => ({
        timers: s.timers.map((t) =>
          t.id === id
            ? {
                ...t,
                remainingSeconds: t.remainingSeconds + extraSeconds,
                totalSeconds: Math.max(t.totalSeconds, t.remainingSeconds + extraSeconds),
                status: "running",
              }
            : t,
        ),
      }));
      return;
    }
    const timers = await invoke<TimerRecord[]>("snooze_timer", {
      id,
      extraSeconds,
    });
    set({ timers });
  },

  deleteTimer: async (id) => {
    if (!isTauriRuntime()) {
      set((s) => ({ timers: s.timers.filter((t) => t.id !== id) }));
      return;
    }
    const timers = await invoke<TimerRecord[]>("delete_timer", { id });
    set({ timers });
  },

  clearNotice: () => set({ notice: null }),

  refreshLyricsForMedia: async (media: MediaSnapshot) => {
    const trackKey = `${media.title}|${media.artist}`;
    if (!media.hasSession || !media.title.trim()) {
      set({ lyrics: null, lyricsTrackKey: "", lyricsLoading: false });
      return;
    }
    if (get().lyricsTrackKey === trackKey) {
      return;
    }
    set({ lyricsTrackKey: trackKey, lyricsLoading: true, lyrics: null });
    if (!isTauriRuntime()) {
      set({ lyricsLoading: false });
      return;
    }
    try {
      const lyrics = await invoke<LyricsResult>("fetch_lyrics", {
        title: media.title,
        artist: media.artist,
      });
      if (get().lyricsTrackKey === trackKey) {
        set({ lyrics, lyricsLoading: false });
      }
    } catch {
      if (get().lyricsTrackKey === trackKey) {
        set({ lyrics: null, lyricsLoading: false });
      }
    }
  },
}));

export function formatDuration(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  const hrs = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}
