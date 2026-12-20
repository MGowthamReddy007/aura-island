import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { applyThemeToDocument } from "../config/tools";
import type {
  AiCodingSnapshot,
  AskReply,
  BatteryInfo,
  ClipboardRecord,
  NoteRecord,
  NotificationFeedItem,
  ScreenTimeSnapshot,
  UserPreferences,
  WaterStatus,
  WeatherSnapshot,
} from "../types/island";
import { useMediaTimerStore } from "./mediaTimerStore";
import { useShelfLauncherStore } from "./shelfLauncherStore";

export interface AskMessage {
  id: string;
  role: "user" | "assistant";
  text: string;
  meta?: string;
}

const DEFAULT_PREFS: UserPreferences = {
  uiMode: "simple",
  reduceMotion: false,
  reduceTransparency: false,
  theme: "liquid_glass",
  glassOpacity: 78,
  notchStyle: "mac_notch",
  notchAnimation: "spring",
  enabledTools: [
    "system",
    "music",
    "timer",
    "shelf",
    "launcher",
    "clipboard",
    "notes",
    "water",
    "weather",
    "calendar",
    "links",
    "messages",
    "converter",
    "screen_time",
    "analytics",
    "ai_coding",
    "dev",
    "ask",
  ],
  pinnedTabs: ["system", "music", "clipboard", "ai_coding", "ask"],
  liveActivities: {
    music: true,
    timers: true,
    water: true,
    systemAlerts: true,
    messages: true,
  },
  waterConfig: {
    dailyGoalMl: 2500,
    cupMl: 250,
    reminderIntervalMins: 45,
    remindersEnabled: true,
  },
  weatherConfig: {
    autoLocation: true,
    city: "Detecting location...",
    latitude: 12.9716,
    longitude: 77.5946,
    unit: "celsius",
  },
  askConfig: {
    provider: "local_agent",
    endpoint: "http://localhost:11434/api/chat",
    model: "llama3.2",
    apiKey: "",
    apiKeyConfigured: false,
    apiKeyHint: "",
  },
};

interface WorkspaceStore {
  preferences: UserPreferences;
  clipboardItems: ClipboardRecord[];
  notes: NoteRecord[];
  waterStatus: WaterStatus | null;
  weather: WeatherSnapshot | null;
  weatherError: string | null;
  batteryStatus: BatteryInfo | null;
  screenTime: ScreenTimeSnapshot | null;
  notificationsFeed: NotificationFeedItem[];
  aiCoding: AiCodingSnapshot | null;
  askMessages: AskMessage[];
  askBusy: boolean;
  initWorkspace: () => Promise<() => void>;
  savePreferences: (next: UserPreferences) => Promise<void>;
  toggleToolEnabled: (toolId: string) => Promise<void>;
  togglePinnedTab: (toolId: string) => Promise<void>;
  pinClipboardItem: (id: string, pinned: boolean) => Promise<void>;
  deleteClipboardItem: (id: string) => Promise<void>;
  clearClipboardHistory: () => Promise<void>;
  copyClipboardItem: (id: string) => Promise<void>;
  saveClipboardLink: (url: string) => Promise<boolean>;
  saveNote: (
    id: string | null,
    title: string,
    body: string,
    isChecklist: boolean,
    pinned: boolean,
  ) => Promise<void>;
  deleteNote: (id: string) => Promise<void>;
  logWater: (amountMl?: number) => Promise<void>;
  resetWater: () => Promise<void>;
  refreshWeather: () => Promise<void>;
  setWeatherCity: (cityQuery: string) => Promise<boolean>;
  enableAutoWeatherLocation: () => Promise<void>;
  refreshAiCoding: () => Promise<void>;
  setAskApiKey: (apiKey: string) => Promise<boolean>;
  clearAskApiKey: () => Promise<void>;
  sendAskPrompt: (prompt: string) => Promise<void>;
}

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const useWorkspaceStore = create<WorkspaceStore>((set, get) => ({
  preferences: DEFAULT_PREFS,
  clipboardItems: [],
  notes: [],
  waterStatus: null,
  weather: null,
  weatherError: null,
  batteryStatus: null,
  screenTime: null,
  notificationsFeed: [],
  aiCoding: null,
  askMessages: [
    {
      id: "welcome",
      role: "assistant",
      text: "Hi! I'm Aura Agent. Ask me to log water, start a timer, show today's screen time, or open any tool — or connect Ollama / OpenAI in Ask settings.",
      meta: "local_agent",
    },
  ],
  askBusy: false,

  initWorkspace: async () => {
    applyThemeToDocument("liquid_glass", DEFAULT_PREFS.glassOpacity);
    if (!isTauriRuntime()) {
      return () => {};
    }

    try {
      const [
        preferences,
        clipboardItems,
        notes,
        waterStatus,
        screenTime,
        notificationsFeed,
        aiCoding,
        batteryStatus,
      ] = await Promise.all([
        invoke<UserPreferences>("get_preferences"),
        invoke<ClipboardRecord[]>("list_clipboard_items"),
        invoke<NoteRecord[]>("list_notes"),
        invoke<WaterStatus>("get_water_status"),
        invoke<ScreenTimeSnapshot>("get_screen_time_today"),
        invoke<NotificationFeedItem[]>("list_recent_notifications"),
        invoke<AiCodingSnapshot>("get_ai_coding_usage"),
        invoke<BatteryInfo>("get_battery_status"),
      ]);
      applyThemeToDocument(preferences.theme, preferences.glassOpacity);
      set({
        preferences,
        clipboardItems,
        notes,
        waterStatus,
        screenTime,
        notificationsFeed,
        aiCoding,
        batteryStatus,
      });
      void get().refreshWeather();
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }

    const unlistenPrefs = await listen<UserPreferences>("preferences://updated", (e) => {
      applyThemeToDocument(e.payload.theme, e.payload.glassOpacity);
      set({ preferences: e.payload });
    });
    const unlistenClip = await listen<ClipboardRecord[]>("clipboard://updated", (e) => {
      set({ clipboardItems: e.payload });
    });
    const unlistenNotes = await listen<NoteRecord[]>("notes://updated", (e) => {
      set({ notes: e.payload });
    });
    const unlistenWater = await listen<WaterStatus | null>("water://updated", (e) => {
      if (e.payload) set({ waterStatus: e.payload });
    });
    const unlistenSt = await listen<ScreenTimeSnapshot>("screen_time://updated", (e) => {
      set({ screenTime: e.payload });
    });
    const unlistenNotif = await listen<NotificationFeedItem[]>(
      "notifications://updated",
      (e) => {
        set({ notificationsFeed: e.payload });
      },
    );

    const waterTimer = window.setInterval(() => {
      void invoke<WaterStatus>("get_water_status").then((waterStatus) =>
        set({ waterStatus }),
      );
      void invoke<BatteryInfo>("get_battery_status").then((batteryStatus) =>
        set({ batteryStatus }),
      );
    }, 30_000);

    return () => {
      window.clearInterval(waterTimer);
      unlistenPrefs();
      unlistenClip();
      unlistenNotes();
      unlistenWater();
      unlistenSt();
      unlistenNotif();
    };
  },

  savePreferences: async (next) => {
    applyThemeToDocument(next.theme, next.glassOpacity);
    set({ preferences: next });
    if (!isTauriRuntime()) return;
    try {
      const saved = await invoke<UserPreferences>("save_preferences", { prefs: next });
      set({ preferences: saved });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  toggleToolEnabled: async (toolId) => {
    const curr = get().preferences;
    const isEnabled = curr.enabledTools.includes(toolId);
    const enabledTools = isEnabled
      ? curr.enabledTools.filter((id) => id !== toolId)
      : [...curr.enabledTools, toolId];
    const pinnedTabs = isEnabled
      ? curr.pinnedTabs.filter((id) => id !== toolId)
      : curr.pinnedTabs;
    await get().savePreferences({ ...curr, enabledTools, pinnedTabs });
  },

  togglePinnedTab: async (toolId) => {
    const curr = get().preferences;
    const isPinned = curr.pinnedTabs.includes(toolId);
    let pinnedTabs = isPinned
      ? curr.pinnedTabs.filter((id) => id !== toolId)
      : [...curr.pinnedTabs, toolId];
    if (pinnedTabs.length > 5) {
      pinnedTabs = pinnedTabs.slice(pinnedTabs.length - 5);
    }
    const enabledTools = curr.enabledTools.includes(toolId)
      ? curr.enabledTools
      : [...curr.enabledTools, toolId];
    await get().savePreferences({ ...curr, enabledTools, pinnedTabs });
  },

  pinClipboardItem: async (id, pinned) => {
    if (!isTauriRuntime()) return;
    const clipboardItems = await invoke<ClipboardRecord[]>("pin_clipboard_item", {
      id,
      pinned,
    });
    set({ clipboardItems });
  },

  deleteClipboardItem: async (id) => {
    if (!isTauriRuntime()) return;
    const clipboardItems = await invoke<ClipboardRecord[]>("delete_clipboard_item", { id });
    set({ clipboardItems });
  },

  clearClipboardHistory: async () => {
    if (!isTauriRuntime()) return;
    const clipboardItems = await invoke<ClipboardRecord[]>("clear_clipboard_history");
    set({ clipboardItems });
  },

  copyClipboardItem: async (id) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("copy_clipboard_item", { id });
      useMediaTimerStore.setState({ notice: "Copied item back to clipboard" });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  saveClipboardLink: async (url) => {
    if (!isTauriRuntime()) return false;
    try {
      const clipboardItems = await invoke<ClipboardRecord[]>("save_clipboard_link", {
        url,
      });
      set({ clipboardItems });
      return true;
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
      return false;
    }
  },

  saveNote: async (id, title, body, isChecklist, pinned) => {
    if (!isTauriRuntime()) return;
    const notes = await invoke<NoteRecord[]>("save_note", {
      id,
      title,
      body,
      isChecklist,
      pinned,
    });
    set({ notes });
  },

  deleteNote: async (id) => {
    if (!isTauriRuntime()) return;
    const notes = await invoke<NoteRecord[]>("delete_note", { id });
    set({ notes });
  },

  logWater: async (amountMl) => {
    if (!isTauriRuntime()) return;
    const waterStatus = await invoke<WaterStatus>("log_water", {
      amountMl: amountMl ?? null,
    });
    set({ waterStatus });
    useMediaTimerStore.setState({
      notice: `Logged ${amountMl ?? waterStatus.cupMl} ml water`,
    });
  },

  resetWater: async () => {
    if (!isTauriRuntime()) return;
    const waterStatus = await invoke<WaterStatus>("reset_today_water");
    set({ waterStatus });
  },

  refreshWeather: async () => {
    if (!isTauriRuntime()) return;
    try {
      const weather = await invoke<WeatherSnapshot>("fetch_weather");
      set({ weather, weatherError: null });
    } catch (err) {
      set({
        weatherError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  setWeatherCity: async (cityQuery) => {
    if (!isTauriRuntime()) return false;
    try {
      const weather = await invoke<WeatherSnapshot>("set_weather_city", {
        cityQuery,
      });
      set({ weather, weatherError: null });
      const preferences = await invoke<UserPreferences>("get_preferences");
      set({ preferences });
      return true;
    } catch (err) {
      set({
        weatherError: err instanceof Error ? err.message : String(err),
      });
      return false;
    }
  },

  enableAutoWeatherLocation: async () => {
    if (!isTauriRuntime()) return;
    try {
      const weather = await invoke<WeatherSnapshot>("set_weather_auto_location");
      set({ weather, weatherError: null });
      const preferences = await invoke<UserPreferences>("get_preferences");
      set({ preferences });
    } catch (err) {
      set({
        weatherError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  refreshAiCoding: async () => {
    if (!isTauriRuntime()) return;
    const aiCoding = await invoke<AiCodingSnapshot>("get_ai_coding_usage");
    set({ aiCoding });
  },

  setAskApiKey: async (apiKey) => {
    if (!isTauriRuntime()) return false;
    try {
      const preferences = await invoke<UserPreferences>("set_ask_api_key", {
        apiKey,
      });
      set({ preferences });
      return true;
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
      return false;
    }
  },

  clearAskApiKey: async () => {
    if (!isTauriRuntime()) return;
    try {
      const preferences = await invoke<UserPreferences>("clear_ask_api_key");
      set({ preferences });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  sendAskPrompt: async (prompt) => {
    const trimmed = prompt.trim();
    if (!trimmed) return;

    const userMsg: AskMessage = {
      id: `u-${Date.now()}`,
      role: "user",
      text: trimmed,
    };
    set((s) => ({
      askMessages: [...s.askMessages, userMsg],
      askBusy: true,
    }));

    if (!isTauriRuntime()) {
      set({ askBusy: false });
      return;
    }

    const executeCall = async (confirmedExternal: boolean) => {
      try {
        const res = await invoke<AskReply>("ask_assistant", {
          prompt: trimmed,
          confirmedExternal,
        });
        set((s) => ({
          askMessages: [
            ...s.askMessages,
            {
              id: `a-${Date.now()}`,
              role: "assistant",
              text: res.reply,
              meta: res.actionTaken ?? res.providerUsed,
            },
          ],
          askBusy: false,
        }));
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        if (msg.startsWith("CONFIRM_REQUIRED:")) {
          set({ askBusy: false });
          useShelfLauncherStore.setState({
            pendingConfirm: {
              title: "Send prompt to external AI?",
              body: msg.replace("CONFIRM_REQUIRED:", "").trim(),
              destructive: false,
              onConfirm: async () => {
                set({ askBusy: true });
                await executeCall(true);
              },
            },
          });
          return;
        }
        set((s) => ({
          askMessages: [
            ...s.askMessages,
            {
              id: `e-${Date.now()}`,
              role: "assistant",
              text: msg,
              meta: "error",
            },
          ],
          askBusy: false,
        }));
      }
    };

    await executeCall(false);
  },
}));
