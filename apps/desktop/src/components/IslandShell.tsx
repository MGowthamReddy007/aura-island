import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { motion } from "framer-motion";
import {
  Activity,
  BarChart3,
  Bot,
  Calendar,
  Clipboard,
  Clock,
  CloudSun,
  Droplets,
  FolderOpen,
  Home,
  LayoutGrid,
  Link2,
  MessageSquare,
  Minimize2,
  Music,
  RefreshCw,
  Settings,
  Sparkles,
  StickyNote,
  Terminal,
  Timer,
} from "lucide-react";
import { ALL_TOOLS } from "../config/tools";
import { useIslandStore } from "../store/islandStore";
import { formatDuration, useMediaTimerStore } from "../store/mediaTimerStore";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";
import { useWorkspaceStore } from "../store/workspaceStore";
import type { IslandTab } from "../types/island";
import { extractDominantRgb, fallbackAppRgb } from "../utils/mediaColors";
import { AiCodingWidget } from "./AiCodingWidget";
import { AskWidget } from "./AskWidget";
import { ClipboardWidget } from "./ClipboardWidget";
import { ConfirmDialog } from "./ConfirmDialog";
import { HomeWidget } from "./HomeWidget";
import { LauncherWidget } from "./LauncherWidget";
import { MusicWidget } from "./MusicWidget";
import { NotchPill } from "./NotchPill";
import { NotesWidget } from "./NotesWidget";
import { ScreenTimeWidget } from "./ScreenTimeWidget";
import { SettingsWidget } from "./SettingsWidget";
import { ShelfWidget } from "./ShelfWidget";
import { SystemWidget } from "./SystemWidget";
import { TimerWidget } from "./TimerWidget";
import { WaterWidget } from "./WaterWidget";
import { WeatherWidget } from "./WeatherWidget";

const TAB_ICONS: Record<IslandTab, typeof Activity> = {
  home: Home,
  system: Activity,
  music: Music,
  timer: Timer,
  shelf: FolderOpen,
  launcher: LayoutGrid,
  clipboard: Clipboard,
  notes: StickyNote,
  water: Droplets,
  weather: CloudSun,
  calendar: Calendar,
  links: Link2,
  messages: MessageSquare,
  converter: RefreshCw,
  screen_time: Clock,
  analytics: BarChart3,
  ai_coding: Bot,
  dev: Terminal,
  ask: Sparkles,
  settings: Settings,
};

export function IslandShell() {
  const {
    state,
    mode,
    activeTab,
    glassApplied,
    init,
    setIslandState,
    setMode,
    setActiveTab,
  } = useIslandStore();

  const { media, timers, notice, initMediaAndTimers, clearNotice } =
    useMediaTimerStore();

  const {
    pendingConfirm,
    initShelfAndLauncher,
    cancelPending,
  } = useShelfLauncherStore();

  const { preferences, waterStatus, batteryStatus, initWorkspace } =
    useWorkspaceStore();

  const hoverTimerRef = useRef<number | null>(null);
  const leaveTimerRef = useRef<number | null>(null);
  const [ambientRgb, setAmbientRgb] = useState<string>(() =>
    fallbackAppRgb(media.sourceApp),
  );

  useEffect(() => {
    let cleanupShell: (() => void) | undefined;
    let cleanupMedia: (() => void) | undefined;
    let cleanupShelf: (() => void) | undefined;
    let cleanupWorkspace: (() => void) | undefined;

    void init().then((fn) => {
      cleanupShell = fn;
    });
    void initMediaAndTimers().then((fn) => {
      cleanupMedia = fn;
    });
    void initShelfAndLauncher().then((fn) => {
      cleanupShelf = fn;
    });
    void initWorkspace().then((fn) => {
      cleanupWorkspace = fn;
    });

    return () => {
      cleanupShell?.();
      cleanupMedia?.();
      cleanupShelf?.();
      cleanupWorkspace?.();
    };
  }, [init, initMediaAndTimers, initShelfAndLauncher, initWorkspace]);

  const topbarTabs = useMemo(() => {
    const pinnedIds = preferences.pinnedTabs.filter((id) => {
      const meta = ALL_TOOLS.find((t) => t.id === id);
      return (
        meta &&
        preferences.enabledTools.includes(id) &&
        (!meta.powerOnly || mode === "power")
      );
    });

    const list: { id: IslandTab; label: string }[] = [
      { id: "home", label: "Home" },
      ...pinnedIds.map((id) => {
        const meta = ALL_TOOLS.find((t) => t.id === id)!;
        return { id: meta.id, label: meta.label };
      }),
    ];

    if (
      activeTab !== "home" &&
      activeTab !== "settings" &&
      !pinnedIds.includes(activeTab)
    ) {
      const currentMeta = ALL_TOOLS.find((t) => t.id === activeTab);
      if (currentMeta) {
        list.push({ id: currentMeta.id, label: currentMeta.label });
      }
    }

    return list;
  }, [preferences.pinnedTabs, preferences.enabledTools, mode, activeTab]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        if (pendingConfirm) {
          event.preventDefault();
          cancelPending();
          return;
        }
        if (state !== "collapsed") {
          event.preventDefault();
          void setIslandState("collapsed");
          return;
        }
      }

      if (
        state === "expanded" &&
        !pendingConfirm &&
        (event.key === "ArrowRight" || event.key === "ArrowLeft")
      ) {
        const tag = (event.target as HTMLElement | null)?.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
          return;
        }
        event.preventDefault();
        const idx = topbarTabs.findIndex((t) => t.id === activeTab);
        const startIdx = idx === -1 ? 0 : idx;
        const delta = event.key === "ArrowRight" ? 1 : -1;
        const nextIdx = (startIdx + delta + topbarTabs.length) % topbarTabs.length;
        const nextTab = topbarTabs[nextIdx];
        if (nextTab) {
          void setActiveTab(nextTab.id);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    state,
    activeTab,
    topbarTabs,
    pendingConfirm,
    cancelPending,
    setIslandState,
    setActiveTab,
  ]);

  const clearHoverTimer = useCallback(() => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
  }, []);

  const clearLeaveTimer = useCallback(() => {
    if (leaveTimerRef.current !== null) {
      window.clearTimeout(leaveTimerRef.current);
      leaveTimerRef.current = null;
    }
  }, []);

  const scheduleExpandOnHover = useCallback(() => {
    clearLeaveTimer();
    if (state === "collapsed" || state === "peek") {
      clearHoverTimer();
      hoverTimerRef.current = window.setTimeout(() => {
        void setIslandState("expanded");
      }, 130);
    }
  }, [clearHoverTimer, clearLeaveTimer, setIslandState, state]);

  const scheduleCollapseOnLeave = useCallback(() => {
    clearHoverTimer();
    if (state === "expanded") {
      clearLeaveTimer();
      leaveTimerRef.current = window.setTimeout(() => {
        if (pendingConfirm) {
          return;
        }
        const activeEl = document.activeElement as HTMLElement | null;
        const tag = activeEl?.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
          return;
        }
        void setIslandState("collapsed");
      }, 280);
    }
  }, [clearHoverTimer, clearLeaveTimer, pendingConfirm, setIslandState, state]);

  useEffect(() => {
    if (state !== "expanded") {
      clearLeaveTimer();
      return;
    }
    const onDocMouseLeave = () => {
      scheduleCollapseOnLeave();
    };
    const onDocMouseEnter = () => {
      clearLeaveTimer();
    };
    document.addEventListener("mouseleave", onDocMouseLeave);
    document.addEventListener("mouseenter", onDocMouseEnter);
    return () => {
      document.removeEventListener("mouseleave", onDocMouseLeave);
      document.removeEventListener("mouseenter", onDocMouseEnter);
    };
  }, [clearLeaveTimer, scheduleCollapseOnLeave, state]);

  useEffect(() => {
    return () => {
      clearHoverTimer();
      clearLeaveTimer();
    };
  }, [clearHoverTimer, clearLeaveTimer]);

  const activeTimer = timers.find((t) => t.status === "running");

  const currentToolMeta = ALL_TOOLS.find((t) => t.id === activeTab);
  const reduceMotion =
    preferences.reduceMotion || preferences.notchAnimation === "none";
  const reduceTransparency = preferences.reduceTransparency;
  const isMusicPlaying =
    preferences.liveActivities.music &&
    media.hasSession &&
    media.status === "playing";
  const notchStyle = preferences.notchStyle ?? "mac_notch";
  const notchAnim = reduceMotion
    ? "none"
    : (preferences.notchAnimation ?? "spring");

  useEffect(() => {
    let cancelled = false;
    void extractDominantRgb(media.thumbnailDataUrl, media.sourceApp).then(
      (rgb) => {
        if (!cancelled) {
          setAmbientRgb(rgb);
        }
      },
    );
    return () => {
      cancelled = true;
    };
  }, [media.thumbnailDataUrl, media.sourceApp]);

  useEffect(() => {
    const root = document.documentElement;
    if (media.hasSession && media.status === "playing") {
      root.style.setProperty("--music-ambient-rgb", ambientRgb);
      root.dataset.musicPlaying = "true";
    } else {
      root.style.removeProperty("--music-ambient-rgb");
      delete root.dataset.musicPlaying;
    }
  }, [ambientRgb, media.hasSession, media.status]);

  useEffect(() => {
    if (!notice || state !== "collapsed" || !preferences.liveActivities.timers) {
      return;
    }
    void setIslandState("peek");
    const restoreId = window.setTimeout(() => {
      if (useIslandStore.getState().state === "peek") {
        void setIslandState("collapsed");
      }
      clearNotice();
    }, 5500);
    return () => window.clearTimeout(restoreId);
  }, [clearNotice, notice, preferences.liveActivities.timers, setIslandState, state]);

  const timerLabel =
    preferences.liveActivities.timers && activeTimer
      ? `${activeTimer.kind === "reminder" ? "Bell: " : ""}${activeTimer.label} ${formatDuration(activeTimer.remainingSeconds)}`
      : null;
  const waterDueLabel =
    preferences.liveActivities.water &&
    preferences.enabledTools.includes("water") &&
    waterStatus?.dueNow
      ? `Drink ${waterStatus.cupMl}ml`
      : null;

  const shellClass = [
    "island-shell",
    "island-shell--expanded",
    media.hasSession && media.status === "playing"
      ? "island-shell--music-active"
      : "",
    reduceTransparency ? "island-shell--solid" : "",
  ]
    .filter(Boolean)
    .join(" ");

  const springTransition = reduceMotion
    ? { duration: 0.01 }
    : { type: "spring" as const, stiffness: 420, damping: 34, mass: 0.7 };

  if (state === "collapsed" || state === "peek") {
    return (
      <NotchPill
        mode={state}
        notchStyle={notchStyle}
        notchAnim={notchAnim}
        reduceMotion={reduceMotion}
        isMusicPlaying={isMusicPlaying}
        ambientRgb={isMusicPlaying ? ambientRgb : null}
        musicLabel={media.title || media.sourceApp || "Playing"}
        timerLabel={timerLabel}
        waterDueLabel={waterDueLabel}
        notice={notice}
        battery={batteryStatus}
        onExpand={() => void setIslandState("expanded")}
        onMouseEnter={scheduleExpandOnHover}
        onMouseLeave={clearHoverTimer}
      />
    );
  }

  return (
    <div
      className="island-viewport island-viewport--expanded"
      onMouseEnter={clearLeaveTimer}
      onMouseLeave={scheduleCollapseOnLeave}
    >
      <motion.section
        className={shellClass}
        aria-label="Aura Island"
        initial={reduceMotion ? false : { opacity: 0.92, scale: 0.97 }}
        animate={{ opacity: 1, scale: 1 }}
        transition={springTransition}
      >
        <header className="island-topbar">
          <nav className="island-tabs" aria-label="Island sections" role="tablist">
            {topbarTabs.map((tab) => {
              const Icon = TAB_ICONS[tab.id] ?? Home;
              const isActive = tab.id === activeTab;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={isActive}
                  className={`island-tab ${isActive ? "island-tab--active" : ""}`}
                  onClick={() => void setActiveTab(tab.id)}
                >
                  <Icon size={12} aria-hidden="true" />
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </nav>

          <div className="island-actions">
            <button
              type="button"
              className={`island-icon-btn ${activeTab === "settings" ? "island-tab--active" : ""}`}
              onClick={() => void setActiveTab("settings")}
              aria-label="Settings"
              title="Settings (Themes, Live Activities, Tools)"
            >
              <Settings size={13} aria-hidden="true" />
            </button>
            <button
              type="button"
              className={`island-mode-btn ${mode === "power" ? "island-mode-btn--power" : ""}`}
              onClick={() => void setMode(mode === "simple" ? "power" : "simple")}
              title="Toggle between Simple and Power modes"
            >
              {mode === "simple" ? "Simple" : "Power"}
            </button>
            <button
              type="button"
              className="island-icon-btn"
              onClick={() => void setIslandState("collapsed")}
              aria-label="Collapse Aura Island"
              title="Collapse (Esc)"
            >
              <Minimize2 size={14} aria-hidden="true" />
            </button>
          </div>
        </header>

        {notice && (
          <div className="island-notice" role="status">
            <span>{notice}</span>
            <button
              type="button"
              className="island-notice-dismiss"
              onClick={clearNotice}
            >
              Dismiss
            </button>
          </div>
        )}

        <main className="island-content" role="tabpanel">
          {activeTab === "home" ? (
            <HomeWidget />
          ) : activeTab === "system" ? (
            <SystemWidget />
          ) : activeTab === "music" ? (
            <MusicWidget />
          ) : activeTab === "timer" ? (
            <TimerWidget />
          ) : activeTab === "shelf" ? (
            <ShelfWidget />
          ) : activeTab === "launcher" ? (
            <LauncherWidget />
          ) : activeTab === "clipboard" ? (
            <ClipboardWidget key="clip-all" initialFilter="all" />
          ) : activeTab === "links" ? (
            <ClipboardWidget key="clip-links" initialFilter="links" />
          ) : activeTab === "notes" ? (
            <NotesWidget />
          ) : activeTab === "water" ? (
            <WaterWidget />
          ) : activeTab === "weather" ? (
            <WeatherWidget />
          ) : activeTab === "screen_time" ? (
            <ScreenTimeWidget />
          ) : activeTab === "ai_coding" ? (
            <AiCodingWidget />
          ) : activeTab === "ask" ? (
            <AskWidget />
          ) : activeTab === "settings" ? (
            <SettingsWidget />
          ) : (
            <div className="island-placeholder-card">
              <div>
                <h1 className="island-placeholder-title">
                  {currentToolMeta?.label ?? activeTab}
                </h1>
                <p className="island-placeholder-copy">
                  {currentToolMeta?.summary ?? "Scheduled for the next build batch."}
                </p>
              </div>
              <div className="island-placeholder-footer aura-tabular">
                <button
                  type="button"
                  className="status-chip status-chip--btn"
                  onClick={() => void setActiveTab("home")}
                >
                  Back to Home
                </button>
                <span>
                  Glass: {glassApplied ? "Native Acrylic" : "CSS Fallback"}
                </span>
              </div>
            </div>
          )}
        </main>

        <ConfirmDialog />
      </motion.section>
    </div>
  );
}
