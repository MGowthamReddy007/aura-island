import { useEffect, useMemo } from "react";
import {
  AlertTriangle,
  BatteryCharging,
  Bluetooth,
  Camera,
  CheckCircle2,
  Coffee,
  ExternalLink,
  Lock,
  Mic,
  Moon,
  Plane,
  RefreshCw,
  ShieldAlert,
  Sun,
  Volume2,
  VolumeX,
  Wifi,
  XCircle,
  Zap,
} from "lucide-react";
import { useIslandStore } from "../store/islandStore";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";
import {
  type DetailMetric,
  type SystemView,
  useSystemStore,
} from "../store/systemStore";
import type { HealthLevel, MetricsSample } from "../types/island";

function Sparkline({
  samples,
  pick,
  height = 22,
  width = 110,
  maxOverride,
}: {
  samples: MetricsSample[];
  pick: (s: MetricsSample) => number;
  height?: number;
  width?: number;
  maxOverride?: number;
}) {
  const values = samples.map(pick);
  if (values.length < 2) {
    return <div className="sparkline-placeholder" style={{ height }} />;
  }

  const maxVal = maxOverride ?? Math.max(10, ...values);
  const stepX = width / Math.max(1, values.length - 1);

  const points = values.map((v, i) => {
    const x = i * stepX;
    const ratio = Math.min(1, Math.max(0, v / maxVal));
    const y = height - ratio * (height - 3) - 1.5;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  const linePath = `M ${points.join(" L ")}`;
  const areaPath = `${linePath} L ${width},${height} L 0,${height} Z`;

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="sparkline-svg"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <path d={areaPath} fill="var(--aura-graph-fill)" />
      <path
        d={linePath}
        fill="none"
        stroke="var(--aura-graph-line)"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function HealthBadge({ level }: { level: HealthLevel }) {
  if (level === "critical") {
    return (
      <span className="health-badge health-badge--critical">
        <XCircle size={11} aria-hidden="true" />
        <span>Critical</span>
      </span>
    );
  }
  if (level === "notice") {
    return (
      <span className="health-badge health-badge--notice">
        <AlertTriangle size={11} aria-hidden="true" />
        <span>Notice</span>
      </span>
    );
  }
  return (
    <span className="health-badge health-badge--good">
      <CheckCircle2 size={11} aria-hidden="true" />
      <span>Healthy</span>
    </span>
  );
}

function ringStrokeColor(level: HealthLevel): string {
  if (level === "critical") return "var(--aura-error)";
  if (level === "notice") return "var(--aura-health-notice)";
  return "var(--aura-health-good)";
}

export function SystemWidget() {
  const { mode } = useIslandStore();
  const { notificationCapability } = useShelfLauncherStore();
  const {
    snapshot,
    controls,
    devices,
    privacy,
    view,
    detailMetric,
    processSort,
    setView,
    openDetail,
    setProcessSort,
    subscribe,
    refreshControlsAndDevices,
    setKeepAwake,
    setBrightness,
    toggleRadio,
    openSettingsPage,
    setMasterVolume,
    setMasterMute,
    setAppVolume,
    requestCloseProcess,
  } = useSystemStore();

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void subscribe().then((fn) => {
      cleanup = fn;
    });
    return () => {
      cleanup?.();
    };
  }, [subscribe]);

  const sortedProcesses = useMemo(() => {
    if (!snapshot) return [];
    const copy = [...snapshot.topProcesses];
    copy.sort((a, b) =>
      processSort === "ram"
        ? b.memoryMb - a.memoryMb
        : b.cpuPercent - a.cpuPercent,
    );
    return copy;
  }, [snapshot, processSort]);

  if (!snapshot) {
    return (
      <div className="widget-card">
        <div className="system-loading">
          <div className="skeleton-ring" />
          <div className="system-loading-text">
            <span className="island-placeholder-title">Collecting data...</span>
            <span className="island-placeholder-copy">
              Reading live CPU, memory, disk, battery, audio, and privacy status.
            </span>
          </div>
        </div>
      </div>
    );
  }

  const radius = 38;
  const circumference = 2 * Math.PI * radius;
  const offset =
    circumference * (1 - Math.min(100, Math.max(0, snapshot.health.score)) / 100);

  const renderSubnav = () => (
    <div className="system-subnav">
      <div className="segmented-control" role="tablist" aria-label="System views">
        {(
          [
            { id: "overview", label: "Overview" },
            { id: "detail", label: "Performance" },
            { id: "apps", label: "Top apps" },
            { id: "controls", label: "Controls" },
            { id: "devices", label: "Devices" },
          ] as { id: SystemView; label: string }[]
        ).map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={view === item.id}
            className={`segmented-btn ${view === item.id ? "segmented-btn--active" : ""}`}
            onClick={() => setView(item.id)}
          >
            {item.label}
          </button>
        ))}
      </div>

      <div className="privacy-strip">
        {privacy && (
          <>
            <button
              type="button"
              className={`privacy-pill ${privacy.micInUse ? "privacy-pill--active" : ""}`}
              title={
                privacy.micInUse
                  ? `Mic active: ${privacy.micApps.join(", ")}`
                  : "Microphone idle"
              }
              onClick={() => void openSettingsPage("privacy_mic")}
            >
              <Mic size={10} aria-hidden="true" />
              <span>
                {privacy.micInUse ? privacy.micApps[0] ?? "Mic" : "Mic idle"}
              </span>
            </button>
            <button
              type="button"
              className={`privacy-pill ${privacy.camInUse ? "privacy-pill--active" : ""}`}
              title={
                privacy.camInUse
                  ? `Camera active: ${privacy.camApps.join(", ")}`
                  : "Camera idle"
              }
              onClick={() => void openSettingsPage("privacy_cam")}
            >
              <Camera size={10} aria-hidden="true" />
              <span>
                {privacy.camInUse ? privacy.camApps[0] ?? "Cam" : "Cam idle"}
              </span>
            </button>
          </>
        )}

        {mode === "power" && (
          <span className="self-budget aura-tabular" title="Aura Island self-footprint">
            {snapshot.selfCpuPercent.toFixed(1)}% · {snapshot.selfRamMb.toFixed(0)}M
          </span>
        )}
      </div>
    </div>
  );

  if (view === "overview") {
    return (
      <div className="widget-card system-card">
        {renderSubnav()}

        <div className="overview-grid">
          <div className="health-ring-box">
            <svg viewBox="0 0 92 92" className="health-ring-svg" aria-hidden="true">
              <circle
                cx="46"
                cy="46"
                r={radius}
                fill="none"
                stroke="rgba(255,255,255,0.09)"
                strokeWidth="7"
              />
              <circle
                cx="46"
                cy="46"
                r={radius}
                fill="none"
                stroke={ringStrokeColor(snapshot.health.level)}
                strokeWidth="7"
                strokeLinecap="round"
                strokeDasharray={circumference}
                strokeDashoffset={offset}
                transform="rotate(-90 46 46)"
                className="health-ring-arc"
              />
            </svg>
            <div className="health-ring-center">
              <span className="health-score aura-tabular">{snapshot.health.score}</span>
              <HealthBadge level={snapshot.health.level} />
            </div>
          </div>

          <div className="meters-2x2">
            <button
              type="button"
              className="meter-card"
              onClick={() => openDetail("cpu")}
            >
              <div className="meter-head">
                <span className="meter-label">CPU</span>
                <span className="meter-val aura-tabular">
                  {snapshot.cpuPercent.toFixed(0)}%
                </span>
              </div>
              <Sparkline
                samples={snapshot.history}
                pick={(s) => s.cpuPercent}
                maxOverride={100}
              />
            </button>

            <button
              type="button"
              className="meter-card"
              onClick={() => openDetail("ram")}
            >
              <div className="meter-head">
                <span className="meter-label">RAM</span>
                <span className="meter-val aura-tabular">
                  {mode === "power"
                    ? `${snapshot.ramUsedGb.toFixed(1)}/${snapshot.ramTotalGb.toFixed(0)}G`
                    : `${snapshot.ramPercent.toFixed(0)}%`}
                </span>
              </div>
              <Sparkline
                samples={snapshot.history}
                pick={(s) => s.ramPercent}
                maxOverride={100}
              />
            </button>

            <button
              type="button"
              className="meter-card"
              onClick={() => openDetail("disk")}
            >
              <div className="meter-head">
                <span className="meter-label">Disk</span>
                <span className="meter-val aura-tabular">
                  {snapshot.diskPercent.toFixed(0)}%
                </span>
              </div>
              <Sparkline
                samples={snapshot.history}
                pick={(s) => s.diskPercent}
                maxOverride={100}
              />
            </button>

            <button
              type="button"
              className="meter-card"
              onClick={() => openDetail("net")}
            >
              <div className="meter-head">
                <span className="meter-label">
                  {snapshot.battery.available ? "Battery" : "Network"}
                </span>
                <span className="meter-val aura-tabular">
                  {snapshot.battery.available
                    ? `${snapshot.battery.percent}%${snapshot.battery.charging ? " ⚡" : ""}`
                    : `${(snapshot.netRxKbps + snapshot.netTxKbps).toFixed(0)} KB/s`}
                </span>
              </div>
              <Sparkline
                samples={snapshot.history}
                pick={(s) => s.netKbps}
              />
            </button>
          </div>

          <div className="insight-banner">
            <div>
              <p className="insight-title">{snapshot.health.headline}</p>
              <p className="insight-copy">{snapshot.health.recommendation}</p>
            </div>
            <div className="insight-actions">
              <button
                type="button"
                className="status-chip status-chip--primary"
                onClick={() => setView("apps")}
              >
                Review apps
              </button>
              <button
                type="button"
                className="status-chip status-chip--btn"
                onClick={() => setView("controls")}
                title={notificationCapability?.statusMessage}
              >
                Controls
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (view === "detail") {
    const metricTabs: { id: DetailMetric; label: string }[] = [
      { id: "cpu", label: "CPU" },
      { id: "ram", label: "RAM" },
      { id: "disk", label: "Disk" },
      { id: "net", label: "Net" },
    ];

    const detailValue =
      detailMetric === "cpu"
        ? `${snapshot.cpuPercent.toFixed(1)}%`
        : detailMetric === "ram"
          ? `${snapshot.ramUsedGb.toFixed(1)} / ${snapshot.ramTotalGb.toFixed(1)} GB (${snapshot.ramPercent.toFixed(0)}%)`
          : detailMetric === "disk"
            ? `${snapshot.diskUsedGb.toFixed(0)} / ${snapshot.diskTotalGb.toFixed(0)} GB (${snapshot.diskPercent.toFixed(0)}%)`
            : `↓ ${snapshot.netRxKbps.toFixed(0)} KB/s  ↑ ${snapshot.netTxKbps.toFixed(0)} KB/s`;

    return (
      <div className="widget-card system-card">
        {renderSubnav()}

        <div className="detail-header">
          <div className="segmented-control">
            {metricTabs.map((m) => (
              <button
                key={m.id}
                type="button"
                className={`segmented-btn ${detailMetric === m.id ? "segmented-btn--active" : ""}`}
                onClick={() => openDetail(m.id)}
              >
                {m.label}
              </button>
            ))}
          </div>

          <span className="detail-value aura-tabular">{detailValue}</span>

          <button
            type="button"
            className="status-chip status-chip--btn"
            onClick={() => setView("apps")}
          >
            See apps using this
          </button>
        </div>

        <div className="detail-graph-wrap">
          <Sparkline
            samples={snapshot.history}
            width={560}
            height={mode === "power" && detailMetric === "cpu" ? 64 : 104}
            maxOverride={detailMetric === "net" ? undefined : 100}
            pick={(s) =>
              detailMetric === "cpu"
                ? s.cpuPercent
                : detailMetric === "ram"
                  ? s.ramPercent
                  : detailMetric === "disk"
                    ? s.diskPercent
                    : s.netKbps
            }
          />
        </div>

        {mode === "power" && detailMetric === "cpu" && (
          <div className="core-bars" aria-label="Per-core CPU utilization">
            {snapshot.perCoreCpu.slice(0, 16).map((pct, idx) => (
              <div key={idx} className="core-bar-col" title={`Core ${idx}: ${pct.toFixed(0)}%`}>
                <div className="core-bar-track">
                  <div className="core-bar-fill" style={{ height: `${pct}%` }} />
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    );
  }

  if (view === "controls") {
    const wifiSupported = controls?.wifi.supported ?? false;
    const wifiEnabled = controls?.wifi.enabled ?? false;
    const btSupported = controls?.bluetooth.supported ?? false;
    const btEnabled = controls?.bluetooth.enabled ?? false;
    const keepAwake = controls?.keepAwake ?? false;
    const brightnessSupported = controls?.brightnessSupported ?? false;
    const brightnessPct = controls?.brightnessPercent ?? 100;
    const masterVol = devices?.masterVolumePercent ?? 50;
    const masterMuted = devices?.masterMuted ?? false;

    return (
      <div className="widget-card system-card">
        {renderSubnav()}

        <div className="controls-grid">
          <button
            type="button"
            className={`toggle-tile ${wifiEnabled ? "toggle-tile--on" : ""}`}
            onClick={() =>
              wifiSupported
                ? void toggleRadio("wifi", !wifiEnabled)
                : void openSettingsPage("wifi")
            }
          >
            <Wifi size={14} aria-hidden="true" />
            <span>Wi-Fi</span>
            <span className="toggle-state">
              {wifiSupported ? (wifiEnabled ? "On" : "Off") : "Settings"}
            </span>
          </button>

          <button
            type="button"
            className={`toggle-tile ${btEnabled ? "toggle-tile--on" : ""}`}
            onClick={() =>
              btSupported
                ? void toggleRadio("bluetooth", !btEnabled)
                : void openSettingsPage("bluetooth")
            }
          >
            <Bluetooth size={14} aria-hidden="true" />
            <span>Bluetooth</span>
            <span className="toggle-state">
              {btSupported ? (btEnabled ? "On" : "Off") : "Settings"}
            </span>
          </button>

          <button
            type="button"
            className={`toggle-tile ${keepAwake ? "toggle-tile--on" : ""}`}
            onClick={() => void setKeepAwake(!keepAwake)}
          >
            <Coffee size={14} aria-hidden="true" />
            <span>Keep Awake</span>
            <span className="toggle-state">{keepAwake ? "On" : "Off"}</span>
          </button>

          <button
            type="button"
            className="toggle-tile"
            onClick={() => void openSettingsPage("dnd")}
          >
            <Moon size={14} aria-hidden="true" />
            <span>Focus / DND</span>
            <span className="toggle-state">Settings</span>
          </button>

          <button
            type="button"
            className="toggle-tile"
            onClick={() => void openSettingsPage("nightlight")}
          >
            <Sun size={14} aria-hidden="true" />
            <span>Night Light</span>
            <span className="toggle-state">Settings</span>
          </button>

          <button
            type="button"
            className="toggle-tile"
            onClick={() => void openSettingsPage("power")}
          >
            <Zap size={14} aria-hidden="true" />
            <span>Power Mode</span>
            <span className="toggle-state">Settings</span>
          </button>

          <button
            type="button"
            className="toggle-tile"
            onClick={() => void openSettingsPage("hotspot")}
          >
            <BatteryCharging size={14} aria-hidden="true" />
            <span>Hotspot</span>
            <span className="toggle-state">Settings</span>
          </button>

          <button
            type="button"
            className="toggle-tile"
            onClick={() => void openSettingsPage("airplane")}
          >
            <Plane size={14} aria-hidden="true" />
            <span>Airplane</span>
            <span className="toggle-state">Settings</span>
          </button>
        </div>

        <div className="sliders-row">
          <div className="slider-box">
            <button
              type="button"
              className="island-icon-btn"
              onClick={() => void setMasterMute(!masterMuted)}
              aria-label={masterMuted ? "Unmute volume" : "Mute volume"}
            >
              {masterMuted ? (
                <VolumeX size={14} aria-hidden="true" />
              ) : (
                <Volume2 size={14} aria-hidden="true" />
              )}
            </button>
            <input
              type="range"
              min={0}
              max={100}
              value={masterMuted ? 0 : masterVol}
              onChange={(e) => void setMasterVolume(Number(e.target.value))}
              aria-label="Master volume"
              className="aura-slider"
            />
            <span className="slider-val aura-tabular">
              {masterMuted ? "Mute" : `${masterVol}%`}
            </span>
          </div>

          <div className="slider-box">
            <Sun size={14} className="shelf-icon" aria-hidden="true" />
            {brightnessSupported ? (
              <>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={brightnessPct}
                  onChange={(e) => void setBrightness(Number(e.target.value))}
                  aria-label="Display brightness"
                  className="aura-slider"
                />
                <span className="slider-val aura-tabular">{brightnessPct}%</span>
              </>
            ) : (
              <span className="slider-unavailable">
                Brightness unavailable on this display
              </span>
            )}
          </div>
        </div>
      </div>
    );
  }

  if (view === "devices") {
    const defaultOut = devices?.outputs.find((d) => d.isDefault);
    const defaultIn = devices?.inputs.find((d) => d.isDefault);

    return (
      <div className="widget-card system-card">
        {renderSubnav()}

        <div className="devices-toolbar">
          <div className="devices-summary">
            <span className="status-chip">
              Out: {defaultOut ? defaultOut.name : "None"}
            </span>
            <span className="status-chip">
              In: {defaultIn ? defaultIn.name : "None"}
            </span>
          </div>

          <div className="timer-row-actions">
            <button
              type="button"
              className="status-chip status-chip--btn"
              onClick={() => void refreshControlsAndDevices()}
              title="Refresh devices"
            >
              <RefreshCw size={10} aria-hidden="true" />
              <span>Refresh</span>
            </button>
            <button
              type="button"
              className="status-chip status-chip--btn"
              onClick={() => void openSettingsPage("sound")}
            >
              <ExternalLink size={10} aria-hidden="true" />
              <span>Sound</span>
            </button>
          </div>
        </div>

        <div className="devices-columns">
          <div className="devices-col">
            <span className="devices-col-title">Per-app volume</span>
            {devices && devices.appSessions.length > 0 ? (
              <div className="timer-list">
                {devices.appSessions.map((app) => (
                  <div key={app.pid} className="app-vol-row">
                    <span className="shelf-name">{app.name}</span>
                    <input
                      type="range"
                      min={0}
                      max={100}
                      value={app.muted ? 0 : app.volumePercent}
                      onChange={(e) =>
                        void setAppVolume(app.pid, Number(e.target.value), false)
                      }
                      aria-label={`Volume for ${app.name}`}
                      className="aura-slider app-vol-slider"
                    />
                    <span className="slider-val aura-tabular">
                      {app.muted ? "Mute" : `${app.volumePercent}%`}
                    </span>
                  </div>
                ))}
              </div>
            ) : (
              <div className="timer-empty">No apps playing audio right now.</div>
            )}
          </div>

          <div className="devices-col">
            <span className="devices-col-title">Bluetooth devices</span>
            {devices && devices.bluetoothDevices.length > 0 ? (
              <div className="timer-list">
                {devices.bluetoothDevices.map((bt) => (
                  <button
                    key={bt.id}
                    type="button"
                    className="bt-row"
                    onClick={() => void openSettingsPage("bluetooth")}
                  >
                    <Bluetooth size={12} className="shelf-icon" aria-hidden="true" />
                    <span className="shelf-name">{bt.name}</span>
                  </button>
                ))}
              </div>
            ) : (
              <div className="timer-empty">No paired Bluetooth devices found.</div>
            )}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="widget-card system-card">
      {renderSubnav()}

      <div className="apps-toolbar">
        <div className="segmented-control">
          <button
            type="button"
            className={`segmented-btn ${processSort === "cpu" ? "segmented-btn--active" : ""}`}
            onClick={() => setProcessSort("cpu")}
          >
            Sort: CPU
          </button>
          <button
            type="button"
            className={`segmented-btn ${processSort === "ram" ? "segmented-btn--active" : ""}`}
            onClick={() => setProcessSort("ram")}
          >
            Sort: RAM
          </button>
        </div>

        <span className="launcher-subtitle">
          Protected Windows processes cannot be closed
        </span>
      </div>

      {sortedProcesses.length === 0 ? (
        <div className="timer-empty">Nothing heavy is running.</div>
      ) : (
        <div className="timer-list">
          {sortedProcesses.map((proc) => (
            <div key={`${proc.name}-${proc.pid}`} className="process-row">
              <div className="process-name-col">
                <span className="shelf-name">{proc.name}</span>
                {mode === "power" && (
                  <span className="process-pid aura-tabular">PID {proc.pid}</span>
                )}
              </div>

              <div className="process-metrics aura-tabular">
                <div className="process-bar-group">
                  <span className="process-num">{proc.cpuPercent.toFixed(1)}%</span>
                  <div className="mini-bar-track">
                    <div
                      className="mini-bar-fill"
                      style={{ width: `${Math.min(100, proc.cpuPercent)}%` }}
                    />
                  </div>
                </div>
                <span className="process-ram">
                  {proc.memoryMb >= 1024
                    ? `${(proc.memoryMb / 1024).toFixed(1)} GB`
                    : `${proc.memoryMb.toFixed(0)} MB`}
                </span>
              </div>

              {proc.isProtected ? (
                <span className="status-chip" title="Protected system process">
                  <Lock size={10} aria-hidden="true" />
                  <span>System</span>
                </span>
              ) : (
                <button
                  type="button"
                  className="status-chip status-chip--danger"
                  onClick={() => requestCloseProcess(proc)}
                >
                  <ShieldAlert size={10} aria-hidden="true" />
                  <span>Close</span>
                </button>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
