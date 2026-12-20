import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import type {
  DevicesSnapshot,
  MetricsSnapshot,
  PrivacyStatus,
  ProcessItem,
  QuickControlsSnapshot,
} from "../types/island";
import { useMediaTimerStore } from "./mediaTimerStore";
import { useShelfLauncherStore } from "./shelfLauncherStore";

export type SystemView = "overview" | "detail" | "apps" | "controls" | "devices";
export type DetailMetric = "cpu" | "ram" | "disk" | "net";
export type ProcessSort = "cpu" | "ram";

interface SystemStore {
  snapshot: MetricsSnapshot | null;
  controls: QuickControlsSnapshot | null;
  devices: DevicesSnapshot | null;
  privacy: PrivacyStatus | null;
  subscribed: boolean;
  view: SystemView;
  detailMetric: DetailMetric;
  processSort: ProcessSort;
  setView: (view: SystemView) => void;
  openDetail: (metric: DetailMetric) => void;
  setProcessSort: (sort: ProcessSort) => void;
  subscribe: () => Promise<() => void>;
  refreshControlsAndDevices: () => Promise<void>;
  refreshPrivacy: () => Promise<void>;
  setKeepAwake: (enabled: boolean) => Promise<void>;
  setBrightness: (percent: number) => Promise<void>;
  toggleRadio: (kind: "wifi" | "bluetooth", enabled: boolean) => Promise<void>;
  openSettingsPage: (page: string) => Promise<void>;
  setMasterVolume: (percent: number) => Promise<void>;
  setMasterMute: (muted: boolean) => Promise<void>;
  setAppVolume: (pid: number, percent: number, muted: boolean) => Promise<void>;
  requestCloseProcess: (proc: ProcessItem) => void;
}

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const useSystemStore = create<SystemStore>((set, get) => ({
  snapshot: null,
  controls: null,
  devices: null,
  privacy: null,
  subscribed: false,
  view: "overview",
  detailMetric: "cpu",
  processSort: "cpu",

  setView: (view) => {
    set({ view });
    if (view === "controls" || view === "devices") {
      void get().refreshControlsAndDevices();
    }
  },
  openDetail: (detailMetric) => set({ view: "detail", detailMetric }),
  setProcessSort: (processSort) => set({ processSort }),

  subscribe: async () => {
    if (!isTauriRuntime()) {
      return () => {};
    }

    let active = true;
    const unlisten = await listen<MetricsSnapshot>("metrics://updated", (event) => {
      if (active) {
        set({ snapshot: event.payload });
      }
    });

    try {
      const [initial, controls, devices, privacy] = await Promise.all([
        invoke<MetricsSnapshot | null>("subscribe_metrics"),
        invoke<QuickControlsSnapshot>("get_quick_controls"),
        invoke<DevicesSnapshot>("get_devices_snapshot"),
        invoke<PrivacyStatus>("get_privacy_status"),
      ]);
      if (active) {
        set({
          snapshot: initial,
          controls,
          devices,
          privacy,
          subscribed: true,
        });
      }
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }

    const privacyInterval = window.setInterval(() => {
      if (active) {
        void get().refreshPrivacy();
      }
    }, 3000);

    return () => {
      active = false;
      window.clearInterval(privacyInterval);
      unlisten();
      if (get().subscribed) {
        void invoke("unsubscribe_metrics");
        set({ subscribed: false });
      }
    };
  },

  refreshControlsAndDevices: async () => {
    if (!isTauriRuntime()) return;
    try {
      const [controls, devices] = await Promise.all([
        invoke<QuickControlsSnapshot>("get_quick_controls"),
        invoke<DevicesSnapshot>("get_devices_snapshot"),
      ]);
      set({ controls, devices });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  refreshPrivacy: async () => {
    if (!isTauriRuntime()) return;
    try {
      const privacy = await invoke<PrivacyStatus>("get_privacy_status");
      set({ privacy });
    } catch {
      // Ignore transient registry read errors
    }
  },

  setKeepAwake: async (enabled) => {
    if (!isTauriRuntime()) return;
    try {
      const next = await invoke<boolean>("set_keep_awake", { enabled });
      set((s) =>
        s.controls
          ? { controls: { ...s.controls, keepAwake: next } }
          : s,
      );
      useMediaTimerStore.setState({
        notice: next ? "Keep Awake enabled" : "Keep Awake disabled",
      });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  setBrightness: async (percent) => {
    if (!isTauriRuntime()) return;
    set((s) =>
      s.controls
        ? { controls: { ...s.controls, brightnessPercent: percent } }
        : s,
    );
    try {
      const actual = await invoke<number>("set_brightness", { percent });
      set((s) =>
        s.controls
          ? { controls: { ...s.controls, brightnessPercent: actual } }
          : s,
      );
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  toggleRadio: async (kind, enabled) => {
    if (!isTauriRuntime()) return;
    try {
      const controls = await invoke<QuickControlsSnapshot>("toggle_radio", {
        kind,
        enabled,
      });
      set({ controls });
      useMediaTimerStore.setState({
        notice: `${kind === "wifi" ? "Wi-Fi" : "Bluetooth"} turned ${enabled ? "on" : "off"}`,
      });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  openSettingsPage: async (page) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("open_windows_settings", { page });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  setMasterVolume: async (percent) => {
    if (!isTauriRuntime()) return;
    set((s) =>
      s.devices
        ? { devices: { ...s.devices, masterVolumePercent: percent } }
        : s,
    );
    try {
      await invoke<number>("set_master_volume", { percent });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  setMasterMute: async (muted) => {
    if (!isTauriRuntime()) return;
    try {
      const next = await invoke<boolean>("set_master_mute", { muted });
      set((s) =>
        s.devices ? { devices: { ...s.devices, masterMuted: next } } : s,
      );
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  setAppVolume: async (pid, percent, muted) => {
    if (!isTauriRuntime()) return;
    set((s) =>
      s.devices
        ? {
            devices: {
              ...s.devices,
              appSessions: s.devices.appSessions.map((app) =>
                app.pid === pid
                  ? { ...app, volumePercent: percent, muted }
                  : app,
              ),
            },
          }
        : s,
    );
    try {
      await invoke("set_app_volume", { pid, percent, muted });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  requestCloseProcess: (proc) => {
    if (!isTauriRuntime() || proc.isProtected) return;
    useShelfLauncherStore.setState({
      pendingConfirm: {
        title: `Close ${proc.name}?`,
        body: `This will terminate "${proc.name}" (PID ${proc.pid}). Unsaved work in that app may be lost. This action is recorded in the audit log.`,
        destructive: true,
        onConfirm: async () => {
          await invoke("close_process", {
            pid: proc.pid,
            name: proc.name,
            confirmed: true,
          });
          useMediaTimerStore.setState({
            notice: `Closed ${proc.name} (PID ${proc.pid})`,
          });
        },
      },
    });
  },
}));
