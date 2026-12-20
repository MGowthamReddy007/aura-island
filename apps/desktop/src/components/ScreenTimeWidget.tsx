import { Clock } from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

function formatMins(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  const h = Math.floor(m / 60);
  if (h > 0) return `${h}h ${m % 60}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export function ScreenTimeWidget() {
  const { screenTime } = useWorkspaceStore();

  const total = screenTime?.totalSeconds ?? 0;

  return (
    <div className="widget-card">
      <div className="launcher-header">
        <div className="water-title-group">
          <Clock size={16} className="shelf-icon" aria-hidden="true" />
          <span className="island-placeholder-title aura-tabular">
            Today: {formatMins(total)}
          </span>
        </div>
        <span className="launcher-subtitle">
          {screenTime?.dateKey ?? "Local active-window tracking"}
        </span>
      </div>

      {!screenTime || screenTime.apps.length === 0 ? (
        <div className="timer-empty">
          Active foreground app usage is recorded every 5 seconds while you work.
        </div>
      ) : (
        <div className="timer-list">
          {screenTime.apps.map((app) => {
            const pct = total > 0 ? Math.min(100, (app.seconds / total) * 100) : 0;
            return (
              <div key={app.appName} className="process-row">
                <span className="shelf-name">{app.appName}</span>
                <div className="process-metrics aura-tabular">
                  <div className="mini-bar-track">
                    <div className="mini-bar-fill" style={{ width: `${pct}%` }} />
                  </div>
                  <span className="process-ram">{formatMins(app.seconds)}</span>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
