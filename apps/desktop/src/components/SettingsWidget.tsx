import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Bell,
  Cloud,
  Download,
  Info,
  LayoutGrid,
  LogOut,
  Monitor,
  Palette,
  Pin,
  Settings,
  Shield,
  Sliders,
  Upload,
} from "lucide-react";
import { ALL_TOOLS, THEMES } from "../config/tools";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";
import { useSystemStore } from "../store/systemStore";
import { useWorkspaceStore } from "../store/workspaceStore";
import type {
  AuditEntry,
  BackupActionResult,
  NotchAnimation,
  NotchStyle,
  SupabaseStatusView,
} from "../types/island";

type SettingsSection =
  | "general"
  | "notch"
  | "appearance"
  | "modules"
  | "live"
  | "backup"
  | "privacy"
  | "about";

const SIDEBAR_ITEMS: {
  id: SettingsSection;
  label: string;
  icon: typeof Settings;
  badgeColor: string;
}[] = [
  { id: "general", label: "General", icon: Settings, badgeColor: "#64748B" },
  { id: "notch", label: "Notch", icon: Monitor, badgeColor: "#475569" },
  { id: "appearance", label: "Appearance", icon: Palette, badgeColor: "#7C6CFF" },
  { id: "modules", label: "Modules", icon: LayoutGrid, badgeColor: "#2563EB" },
  { id: "live", label: "Live Activities", icon: Bell, badgeColor: "#EF4444" },
  { id: "backup", label: "Cloud Backup", icon: Cloud, badgeColor: "#10B981" },
  { id: "privacy", label: "Privacy", icon: Shield, badgeColor: "#0EA5E9" },
  { id: "about", label: "About", icon: Info, badgeColor: "#3B82F6" },
];

const NOTCH_DESIGNS: {
  id: NotchStyle;
  name: string;
  desc: string;
  rim: string;
  isPill?: boolean;
  isMinimal?: boolean;
  hasEyes?: boolean;
}[] = [
  {
    id: "mac_notch",
    name: "Mac Notch",
    desc: "Flush top concave ears, time & battery",
    rim: "#744E4C",
  },
  {
    id: "glow_notch",
    name: "Aura Glow",
    desc: "Flush notch with neon purple rim",
    rim: "#8B5CF6",
  },
  {
    id: "comet_notch",
    name: "Comet Rim",
    desc: "Flush notch with sweeping light rim",
    rim: "#22D3EE",
  },
  {
    id: "eyes_notch",
    name: "Notch Eyes",
    desc: "Flush notch with blinking eyes",
    rim: "#7C6CFF",
    hasEyes: true,
  },
  {
    id: "pill_island",
    name: "Dynamic Pill",
    desc: "Floating rounded island capsule",
    rim: "#3B82F6",
    isPill: true,
  },
  {
    id: "minimal_bar",
    name: "Minimal Slit",
    desc: "Ultra-slim 26px top status notch",
    rim: "#64748B",
    isMinimal: true,
  },
];

export function SettingsWidget() {
  const { preferences, savePreferences, toggleToolEnabled, togglePinnedTab } =
    useWorkspaceStore();
  const { notificationCapability } = useShelfLauncherStore();
  const { privacy } = useSystemStore();
  const [section, setSection] = useState<SettingsSection>("appearance");
  const [auditEntries, setAuditEntries] = useState<AuditEntry[]>([]);
  const [supaStatus, setSupaStatus] = useState<SupabaseStatusView | null>(null);
  const [supaUrl, setSupaUrl] = useState("");
  const [supaAnonKey, setSupaAnonKey] = useState("");
  const [supaEmail, setSupaEmail] = useState("");
  const [supaPassword, setSupaPassword] = useState("");
  const [supaBusy, setSupaBusy] = useState(false);
  const [supaMessage, setSupaMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    if (section === "privacy") {
      void invoke<AuditEntry[]>("list_audit_log", { limit: 8 })
        .then(setAuditEntries)
        .catch(() => {});
    }
    if (section === "backup") {
      void invoke<SupabaseStatusView>("get_supabase_status")
        .then((status) => {
          setSupaStatus(status);
          if (status.projectUrl) setSupaUrl(status.projectUrl);
        })
        .catch(() => {});
    }
  }, [section]);

  const runSupaAction = async <T,>(fn: () => Promise<T>, onSuccess: (val: T) => void) => {
    setSupaBusy(true);
    setSupaMessage(null);
    try {
      const res = await fn();
      onSuccess(res);
    } catch (err) {
      setSupaMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setSupaBusy(false);
    }
  };

  return (
    <div className="widget-card settings-shell">
      <aside className="settings-sidebar" aria-label="Settings categories">
        {SIDEBAR_ITEMS.map((item) => {
          const Icon = item.icon;
          const active = section === item.id;
          return (
            <button
              key={item.id}
              type="button"
              className={`settings-nav-item ${active ? "settings-nav-item--active" : ""}`}
              onClick={() => setSection(item.id)}
            >
              <span
                className="settings-nav-badge"
                style={{ backgroundColor: item.badgeColor }}
                aria-hidden="true"
              >
                <Icon size={10} color="#FFFFFF" />
              </span>
              <span>{item.label}</span>
            </button>
          );
        })}
      </aside>

      <div className="settings-body">
        {section === "appearance" && (
          <div className="settings-themes-grid">
            {THEMES.map((theme) => {
              const active = preferences.theme === theme.id;
              return (
                <button
                  key={theme.id}
                  type="button"
                  className={`theme-card ${active ? "theme-card--active" : ""}`}
                  onClick={() =>
                    void savePreferences({ ...preferences, theme: theme.id })
                  }
                >
                  <div
                    className="theme-preview-box"
                    style={{ background: theme.previewBg }}
                    aria-hidden="true"
                  >
                    <div
                      className="theme-preview-pill"
                      style={{
                        background: "#0B0C10",
                        borderColor: theme.previewAccent,
                      }}
                    >
                      <span
                        className="theme-preview-dot"
                        style={{ background: theme.previewAccent }}
                      />
                      <span
                        className="theme-preview-dot"
                        style={{ background: theme.previewSecondary }}
                      />
                    </div>
                    <div className="theme-preview-cards">
                      <span
                        className="theme-mini-block"
                        style={{ background: theme.previewCard }}
                      />
                      <span
                        className="theme-mini-block"
                        style={{
                          background: theme.previewCard,
                          borderTop: `2px solid ${theme.previewAccent}`,
                        }}
                      />
                      <span
                        className="theme-mini-block"
                        style={{
                          background: theme.previewCard,
                          borderTop: `2px solid ${theme.previewSecondary}`,
                        }}
                      />
                    </div>
                  </div>
                  <div className="theme-card-meta">
                    <span className="theme-card-title">{theme.name}</span>
                    <span className="theme-card-desc">{theme.description}</span>
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {section === "general" && (
          <div className="settings-pane">
            <div className="settings-live-row">
              <div className="settings-live-text">
                <span className="shelf-name">Experience Mode</span>
                <span className="shelf-path">
                  Simple uses plain language; Power exposes PIDs, per-core bars & Dev tools.
                </span>
              </div>
              <button
                type="button"
                className="status-chip status-chip--primary"
                onClick={() =>
                  void savePreferences({
                    ...preferences,
                    uiMode: preferences.uiMode === "simple" ? "power" : "simple",
                  })
                }
              >
                <Sliders size={10} aria-hidden="true" />
                <span>{preferences.uiMode === "simple" ? "Simple" : "Power"}</span>
              </button>
            </div>

            <div className="settings-live-row">
              <div className="settings-live-text">
                <span className="shelf-name">Global Toggle Shortcut</span>
                <span className="shelf-path">
                  Expand or collapse Aura Island from any full-screen or desktop app.
                </span>
              </div>
              <span className="status-chip aura-tabular">Alt+Shift+Space</span>
            </div>
          </div>
        )}

        {section === "notch" && (
          <div className="settings-live-grid">
            <div className="notch-designs-grid">
              {NOTCH_DESIGNS.map((design) => {
                const active = preferences.notchStyle === design.id;
                return (
                  <button
                    key={design.id}
                    type="button"
                    className={`theme-card ${active ? "theme-card--active" : ""}`}
                    onClick={() =>
                      void savePreferences({
                        ...preferences,
                        notchStyle: design.id,
                      })
                    }
                  >
                    <div className="notch-preview-stage" aria-hidden="true">
                      <div
                        className={`notch-preview-shape ${
                          design.isPill
                            ? "notch-preview-shape--pill"
                            : design.isMinimal
                              ? "notch-preview-shape--minimal"
                              : ""
                        }`}
                        style={{ borderColor: design.rim }}
                      >
                        <span className="notch-preview-txt">21:49</span>
                        {design.hasEyes && (
                          <span className="notch-eyes-mini">
                            <span />
                            <span />
                          </span>
                        )}
                        <span className="notch-preview-txt">74</span>
                      </div>
                    </div>
                    <div className="theme-card-meta">
                      <span className="theme-card-title">{design.name}</span>
                      <span className="theme-card-desc">{design.desc}</span>
                    </div>
                  </button>
                );
              })}
            </div>

            <div className="settings-live-row">
              <div className="settings-live-text">
                <span className="shelf-name">Notch Animation</span>
                <span className="shelf-path">
                  Motion style when resting or expanding.
                </span>
              </div>
              <div className="segmented-control">
                {(
                  [
                    { id: "spring", label: "Spring" },
                    { id: "breathe", label: "Breathe" },
                    { id: "comet", label: "Comet" },
                    { id: "none", label: "None" },
                  ] as { id: NotchAnimation; label: string }[]
                ).map((anim) => (
                  <button
                    key={anim.id}
                    type="button"
                    className={`segmented-btn ${preferences.notchAnimation === anim.id ? "segmented-btn--active" : ""}`}
                    onClick={() =>
                      void savePreferences({
                        ...preferences,
                        notchAnimation: anim.id,
                      })
                    }
                  >
                    {anim.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="slider-box">
              <span className="meter-label">Glass Opacity</span>
              <input
                type="range"
                min={50}
                max={100}
                value={preferences.glassOpacity}
                onChange={(e) =>
                  void savePreferences({
                    ...preferences,
                    glassOpacity: Number(e.target.value),
                  })
                }
                aria-label="Glass opacity"
                className="aura-slider"
              />
              <span className="slider-val aura-tabular">
                {preferences.glassOpacity}%
              </span>
            </div>

            <div className="settings-toggles-inline">
              <button
                type="button"
                className={`status-chip ${preferences.reduceMotion ? "status-chip--primary" : "status-chip--btn"}`}
                onClick={() =>
                  void savePreferences({
                    ...preferences,
                    reduceMotion: !preferences.reduceMotion,
                  })
                }
              >
                Reduce Motion
              </button>
              <button
                type="button"
                className={`status-chip ${preferences.reduceTransparency ? "status-chip--primary" : "status-chip--btn"}`}
                onClick={() =>
                  void savePreferences({
                    ...preferences,
                    reduceTransparency: !preferences.reduceTransparency,
                  })
                }
              >
                Solid Panel
              </button>
            </div>
          </div>
        )}

        {section === "modules" && (
          <div className="timer-list">
            {ALL_TOOLS.map((tool) => {
              const enabled = preferences.enabledTools.includes(tool.id);
              const pinned = preferences.pinnedTabs.includes(tool.id);
              return (
                <div key={tool.id} className="settings-tool-row">
                  <div className="shelf-row-text">
                    <span className="shelf-name">
                      {tool.label}{" "}
                      {!tool.implemented && (
                        <span className="process-pid">(Next batch)</span>
                      )}
                    </span>
                    <span className="shelf-path">{tool.summary}</span>
                  </div>

                  <div className="timer-row-actions">
                    <button
                      type="button"
                      className={`status-chip ${pinned ? "status-chip--primary" : "status-chip--btn"}`}
                      onClick={() => void togglePinnedTab(tool.id)}
                      title="Pin to top bar (max 5)"
                    >
                      <Pin size={10} aria-hidden="true" />
                      <span>{pinned ? "Pinned" : "Pin"}</span>
                    </button>
                    <button
                      type="button"
                      className={`status-chip ${enabled ? "status-chip--primary" : "status-chip--btn"}`}
                      onClick={() => void toggleToolEnabled(tool.id)}
                    >
                      {enabled ? "On" : "Off"}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {section === "live" && (
          <div className="settings-live-grid">
            {(
              [
                {
                  key: "music",
                  label: "Now Playing Music",
                  desc: "Show active track & app in collapsed/peek pill",
                },
                {
                  key: "timers",
                  label: "Active Timers",
                  desc: "Show live MM:SS countdown in collapsed/peek pill",
                },
                {
                  key: "water",
                  label: "Water Hydration Reminder",
                  desc: "Surface pill reminder when next cup is due",
                },
                {
                  key: "systemAlerts",
                  label: "System Alerts",
                  desc: "Surface high CPU/RAM/battery notices",
                },
                {
                  key: "messages",
                  label: "Messages & Notifications",
                  desc: "Show incoming notification peeks (MSIX build)",
                },
              ] as const
            ).map((item) => {
              const on = preferences.liveActivities[item.key];
              return (
                <button
                  key={item.key}
                  type="button"
                  className={`settings-live-row ${on ? "settings-live-row--on" : ""}`}
                  onClick={() =>
                    void savePreferences({
                      ...preferences,
                      liveActivities: {
                        ...preferences.liveActivities,
                        [item.key]: !on,
                      },
                    })
                  }
                >
                  <div className="settings-live-text">
                    <span className="shelf-name">{item.label}</span>
                    <span className="shelf-path">{item.desc}</span>
                  </div>
                  <span className={`status-chip ${on ? "status-chip--primary" : ""}`}>
                    {on ? "Active" : "Off"}
                  </span>
                </button>
              );
            })}
          </div>
        )}

        {section === "backup" && (
          <div className="settings-live-grid">
            <div className="settings-live-row">
              <div className="settings-live-text">
                <span className="shelf-name">Supabase Cloud Backup (Optional)</span>
                <span className="shelf-path">
                  Bring your own Supabase project. Run <code>docs/supabase-schema.sql</code> once in SQL Editor. AI keys & unpinned clipboard text are never uploaded.
                </span>
              </div>
              <span className={`status-chip ${supaStatus?.signedIn ? "status-chip--primary" : ""}`}>
                {supaStatus?.signedIn ? "Connected" : supaStatus?.configured ? "Ready" : "Off"}
              </span>
            </div>

            <div className="launcher-form">
              <div className="launcher-form-row">
                <input
                  type="url"
                  value={supaUrl}
                  onChange={(e) => setSupaUrl(e.target.value)}
                  placeholder="https://your-project.supabase.co"
                  aria-label="Supabase Project URL"
                  className="shelf-input"
                  maxLength={256}
                />
                <input
                  type="password"
                  value={supaAnonKey}
                  onChange={(e) => setSupaAnonKey(e.target.value)}
                  placeholder={
                    supaStatus?.anonKeyHint
                      ? `Anon key saved (${supaStatus.anonKeyHint}) — enter to replace`
                      : "Supabase anon/publishable key"
                  }
                  aria-label="Supabase anon key"
                  className="shelf-input"
                  maxLength={1024}
                  autoComplete="off"
                />
                <button
                  type="button"
                  className="status-chip status-chip--primary"
                  disabled={supaBusy}
                  onClick={() =>
                    void runSupaAction(
                      () =>
                        invoke<SupabaseStatusView>("save_supabase_config", {
                          projectUrl: supaUrl,
                          anonKey: supaAnonKey,
                        }),
                      (status) => {
                        setSupaStatus(status);
                        setSupaAnonKey("");
                        setSupaMessage("Supabase settings saved securely (DPAPI).");
                      },
                    )
                  }
                >
                  Save
                </button>
              </div>
            </div>

            {supaStatus?.signedIn ? (
              <div className="settings-live-row">
                <div className="settings-live-text">
                  <span className="shelf-name">{supaStatus.userEmail}</span>
                  <span className="shelf-path">
                    Last backup:{" "}
                    {supaStatus.lastBackupAtMs > 0
                      ? new Date(supaStatus.lastBackupAtMs).toLocaleString()
                      : "Never"}
                  </span>
                </div>
                <div className="timer-row-actions">
                  <button
                    type="button"
                    className="status-chip status-chip--primary"
                    disabled={supaBusy}
                    onClick={() =>
                      void runSupaAction(
                        () => invoke<BackupActionResult>("supabase_backup_now"),
                        (res) => {
                          setSupaStatus(res.status);
                          setSupaMessage(res.message);
                        },
                      )
                    }
                  >
                    <Upload size={10} aria-hidden="true" />
                    <span>Backup</span>
                  </button>
                  <button
                    type="button"
                    className="status-chip status-chip--btn"
                    disabled={supaBusy}
                    onClick={() =>
                      void runSupaAction(
                        () => invoke<BackupActionResult>("supabase_restore_latest"),
                        (res) => {
                          setSupaStatus(res.status);
                          setSupaMessage(res.message);
                        },
                      )
                    }
                  >
                    <Download size={10} aria-hidden="true" />
                    <span>Restore</span>
                  </button>
                  <button
                    type="button"
                    className="island-icon-btn"
                    title="Sign out"
                    aria-label="Sign out from Supabase"
                    disabled={supaBusy}
                    onClick={() =>
                      void runSupaAction(
                        () => invoke<SupabaseStatusView>("supabase_sign_out"),
                        (status) => {
                          setSupaStatus(status);
                          setSupaMessage("Signed out.");
                        },
                      )
                    }
                  >
                    <LogOut size={12} aria-hidden="true" />
                  </button>
                </div>
              </div>
            ) : (
              supaStatus?.configured && (
                <div className="launcher-form-row">
                  <input
                    type="email"
                    value={supaEmail}
                    onChange={(e) => setSupaEmail(e.target.value)}
                    placeholder="Account email"
                    aria-label="Supabase email"
                    className="shelf-input"
                    maxLength={180}
                    autoComplete="email"
                  />
                  <input
                    type="password"
                    value={supaPassword}
                    onChange={(e) => setSupaPassword(e.target.value)}
                    placeholder="Password (not stored locally)"
                    aria-label="Supabase password"
                    className="shelf-input"
                    maxLength={256}
                    autoComplete="current-password"
                  />
                  <button
                    type="button"
                    className="status-chip status-chip--primary"
                    disabled={supaBusy}
                    onClick={() =>
                      void runSupaAction(
                        () =>
                          invoke<SupabaseStatusView>("supabase_sign_in", {
                            email: supaEmail,
                            password: supaPassword,
                          }),
                        (status) => {
                          setSupaStatus(status);
                          setSupaPassword("");
                          setSupaMessage("Signed in.");
                        },
                      )
                    }
                  >
                    Sign In
                  </button>
                  <button
                    type="button"
                    className="status-chip status-chip--btn"
                    disabled={supaBusy}
                    onClick={() =>
                      void runSupaAction(
                        () =>
                          invoke<SupabaseStatusView>("supabase_sign_up", {
                            email: supaEmail,
                            password: supaPassword,
                          }),
                        (status) => {
                          setSupaStatus(status);
                          setSupaPassword("");
                          setSupaMessage("Signed up & signed in.");
                        },
                      )
                    }
                  >
                    Sign Up
                  </button>
                </div>
              )
            )}

            {supaMessage && (
              <div className="shelf-path" role="status">
                {supaMessage}
              </div>
            )}
          </div>
        )}

        {section === "privacy" && (
          <div className="settings-live-grid">
            <div className="settings-live-row">
              <div className="settings-live-text">
                <span className="shelf-name">Mic & Camera Access</span>
                <span className="shelf-path">
                  Mic: {privacy?.micInUse ? privacy.micApps.join(", ") : "Idle"} · Cam:{" "}
                  {privacy?.camInUse ? privacy.camApps.join(", ") : "Idle"}
                </span>
              </div>
              <span className="status-chip">Local Only</span>
            </div>

            {auditEntries.length === 0 ? (
              <div className="shelf-path">
                No risky actions recorded in audit_log yet.
              </div>
            ) : (
              auditEntries.map((entry) => (
                <div key={entry.id} className="settings-live-row">
                  <div className="settings-live-text">
                    <span className="shelf-name">
                      {entry.action} → {entry.target}
                    </span>
                    <span className="shelf-path">{entry.detail ?? entry.tier}</span>
                  </div>
                  <span className="status-chip">{entry.outcome}</span>
                </div>
              ))
            )}
          </div>
        )}

        {section === "about" && (
          <div className="settings-pane">
            <div className="settings-live-row">
              <div className="settings-live-text">
                <span className="shelf-name">Aura Island: System Edition</span>
                <span className="shelf-path">
                  Free & open source (MIT). All 7 themes and tools unlocked.
                </span>
              </div>
              <span className="status-chip">v0.1.0</span>
            </div>

            {notificationCapability && (
              <div className="settings-live-row">
                <div className="settings-live-text">
                  <span className="shelf-name">Windows Package Identity</span>
                  <span className="shelf-path">
                    {notificationCapability.statusMessage}
                  </span>
                </div>
                <span className="status-chip">
                  {notificationCapability.hasPackageIdentity ? "MSIX" : "Portable"}
                </span>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
