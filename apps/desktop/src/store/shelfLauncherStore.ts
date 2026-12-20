import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { create } from "zustand";
import type {
  LauncherTileView,
  NotificationCapability,
  ShelfItemView,
  TileKind,
} from "../types/island";
import { useIslandStore } from "./islandStore";
import { useMediaTimerStore } from "./mediaTimerStore";

export interface ConfirmPrompt {
  title: string;
  body: string;
  destructive?: boolean;
  onConfirm: () => Promise<void>;
}

interface ShelfLauncherStore {
  shelfItems: ShelfItemView[];
  tiles: LauncherTileView[];
  notificationCapability: NotificationCapability | null;
  isDragOver: boolean;
  pendingConfirm: ConfirmPrompt | null;
  initShelfAndLauncher: () => Promise<() => void>;
  addShelfPaths: (paths: string[]) => Promise<void>;
  removeShelfItem: (id: string) => Promise<void>;
  clearShelf: () => Promise<void>;
  openShelfItem: (path: string, revealOnly?: boolean) => Promise<void>;
  addLauncherTile: (label: string, kind: TileKind, target: string) => Promise<boolean>;
  removeLauncherTile: (id: string) => Promise<void>;
  launchTile: (tile: LauncherTileView) => Promise<void>;
  confirmPending: () => Promise<void>;
  cancelPending: () => void;
}

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const useShelfLauncherStore = create<ShelfLauncherStore>((set, get) => ({
  shelfItems: [],
  tiles: [],
  notificationCapability: null,
  isDragOver: false,
  pendingConfirm: null,

  initShelfAndLauncher: async () => {
    if (!isTauriRuntime()) {
      return () => {};
    }

    try {
      const [shelfItems, tiles, notificationCapability] = await Promise.all([
        invoke<ShelfItemView[]>("list_shelf_items"),
        invoke<LauncherTileView[]>("list_launcher_tiles"),
        invoke<NotificationCapability>("get_notification_capability"),
      ]);
      set({ shelfItems, tiles, notificationCapability });
    } catch (err) {
      useMediaTimerStore
        .setState({ notice: err instanceof Error ? err.message : String(err) });
    }

    const unlistenShelf = await listen<ShelfItemView[]>("shelf://updated", (e) => {
      set({ shelfItems: e.payload });
    });

    const unlistenLauncher = await listen<LauncherTileView[]>(
      "launcher://updated",
      (e) => {
        set({ tiles: e.payload });
      },
    );

    const unlistenDrop = await getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        set({ isDragOver: true });
        const island = useIslandStore.getState();
        if (island.state !== "expanded") {
          void island.setIslandState("expanded");
        }
        if (island.activeTab !== "shelf") {
          void island.setActiveTab("shelf");
        }
      } else if (payload.type === "leave") {
        set({ isDragOver: false });
      } else if (payload.type === "drop") {
        set({ isDragOver: false });
        if (payload.paths.length > 0) {
          void get().addShelfPaths(payload.paths);
        }
      }
    });

    return () => {
      unlistenShelf();
      unlistenLauncher();
      unlistenDrop();
    };
  },

  addShelfPaths: async (paths) => {
    if (!isTauriRuntime()) return;
    try {
      const shelfItems = await invoke<ShelfItemView[]>("add_shelf_paths", {
        paths,
      });
      set({ shelfItems });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  removeShelfItem: async (id) => {
    if (!isTauriRuntime()) return;
    const shelfItems = await invoke<ShelfItemView[]>("remove_shelf_item", { id });
    set({ shelfItems });
  },

  clearShelf: async () => {
    if (!isTauriRuntime()) return;
    const shelfItems = await invoke<ShelfItemView[]>("clear_shelf");
    set({ shelfItems });
  },

  openShelfItem: async (path, revealOnly = false) => {
    if (!isTauriRuntime()) return;
    try {
      await invoke("open_shelf_item", { path, revealOnly });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  addLauncherTile: async (label, kind, target) => {
    if (!isTauriRuntime()) return false;
    try {
      const tiles = await invoke<LauncherTileView[]>("add_launcher_tile", {
        label,
        kind,
        target,
      });
      set({ tiles });
      return true;
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
      return false;
    }
  },

  removeLauncherTile: async (id) => {
    if (!isTauriRuntime()) return;
    const tiles = await invoke<LauncherTileView[]>("remove_launcher_tile", {
      id,
    });
    set({ tiles });
  },

  launchTile: async (tile) => {
    if (!isTauriRuntime()) return;
    if (tile.requiresConfirmation) {
      set({
        pendingConfirm: {
          title: `Run script "${tile.label}"?`,
          body: `This will execute "${tile.target}". Scripts can modify files or system state. This action will be recorded in the audit log.`,
          destructive: true,
          onConfirm: async () => {
            await invoke("launch_tile", { id: tile.id, confirmed: true });
          },
        },
      });
      return;
    }

    try {
      await invoke("launch_tile", { id: tile.id, confirmed: true });
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  confirmPending: async () => {
    const prompt = get().pendingConfirm;
    if (!prompt) return;
    set({ pendingConfirm: null });
    try {
      await prompt.onConfirm();
    } catch (err) {
      useMediaTimerStore.setState({
        notice: err instanceof Error ? err.message : String(err),
      });
    }
  },

  cancelPending: () => set({ pendingConfirm: null }),
}));
