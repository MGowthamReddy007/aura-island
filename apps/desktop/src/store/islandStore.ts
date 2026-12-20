import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import type { IslandSnapshot, IslandState, IslandTab, UiMode } from "../types/island";

interface IslandStore extends IslandSnapshot {
  initialized: boolean;
  reduceMotion: boolean;
  reduceTransparency: boolean;
  error: string | null;
  init: () => Promise<() => void>;
  setIslandState: (state: IslandState) => Promise<void>;
  setMode: (mode: UiMode) => Promise<void>;
  setActiveTab: (tab: IslandTab) => Promise<void>;
  toggleReduceMotion: () => void;
  toggleReduceTransparency: () => void;
}

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const useIslandStore = create<IslandStore>((set, get) => ({
  state: "collapsed",
  mode: "simple",
  activeTab: "system",
  isFullscreenSuppressed: false,
  glassApplied: false,
  initialized: false,
  reduceMotion: false,
  reduceTransparency: false,
  error: null,

  init: async () => {
    if (!isTauriRuntime()) {
      set({ initialized: true });
      return () => {};
    }

    try {
      const snapshot = await invoke<IslandSnapshot>("get_island_state");
      set({ ...snapshot, initialized: true, error: null });
    } catch (err) {
      set({
        initialized: true,
        error: err instanceof Error ? err.message : String(err),
      });
    }

    const unlisten = await listen<IslandSnapshot>("island://state-changed", (event) => {
      set({ ...event.payload, error: null });
    });

    return () => {
      unlisten();
    };
  },

  setIslandState: async (nextState) => {
    if (!isTauriRuntime()) {
      set({ state: nextState });
      return;
    }

    try {
      const snapshot = await invoke<IslandSnapshot>("set_island_state", {
        state: nextState,
      });
      set({ ...snapshot, error: null });
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },

  setMode: async (nextMode) => {
    if (!isTauriRuntime()) {
      const currentTab = get().activeTab;
      set({
        mode: nextMode,
        activeTab: nextMode === "simple" && currentTab === "dev" ? "system" : currentTab,
      });
      return;
    }

    try {
      const snapshot = await invoke<IslandSnapshot>("set_ui_mode", {
        mode: nextMode,
      });
      set({ ...snapshot, error: null });
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },

  setActiveTab: async (tab) => {
    if (!isTauriRuntime()) {
      if (tab === "dev" && get().mode === "simple") return;
      set({ activeTab: tab });
      return;
    }

    try {
      const snapshot = await invoke<IslandSnapshot>("set_active_tab", { tab });
      set({ ...snapshot, error: null });
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },

  toggleReduceMotion: () =>
    set((prev) => ({ reduceMotion: !prev.reduceMotion })),

  toggleReduceTransparency: () =>
    set((prev) => ({ reduceTransparency: !prev.reduceTransparency })),
}));
