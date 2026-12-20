import { useEffect, useState } from "react";
import { Bell, Bot, Clock, CloudSun, Sparkles } from "lucide-react";
import { useIslandStore } from "../store/islandStore";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";
import { useWorkspaceStore } from "../store/workspaceStore";

function formatScreenTime(seconds: number): string {
  const mins = Math.floor(seconds / 60);
  const hrs = Math.floor(mins / 60);
  const remMins = mins % 60;
  if (hrs > 0) return `${hrs}h ${remMins}m`;
  return `${mins}m`;
}

export function HomeWidget() {
  const { setActiveTab } = useIslandStore();
  const { notificationCapability } = useShelfLauncherStore();
  const { weather, weatherError, screenTime, notificationsFeed, aiCoding } =
    useWorkspaceStore();
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);

  const timeText = now.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
  const dateText = now.toLocaleDateString([], {
    weekday: "short",
    month: "short",
    day: "numeric",
  });

  const topApp = screenTime?.apps[0];

  return (
    <div className="widget-card home-v2-card">
      <div className="home-v2-top">
        <div className="home-v2-clock">
          <span className="home-clock-time aura-tabular">{timeText}</span>
          <span className="home-clock-date">{dateText}</span>
        </div>

        <button
          type="button"
          className="home-v2-stat"
          onClick={() => void setActiveTab("weather")}
          title="Click to change city or view weather details"
        >
          <div className="home-stat-head">
            <CloudSun size={13} className="shelf-icon" aria-hidden="true" />
            <span>Weather</span>
          </div>
          {weather ? (
            <>
              <span className="home-stat-val aura-tabular">
                {weather.temperatureC.toFixed(0)}°C · {weather.condition}
              </span>
              <span className="home-stat-sub">{weather.city}</span>
            </>
          ) : (
            <>
              <span className="home-stat-val">
                {weatherError ? "Offline" : "Loading..."}
              </span>
              <span className="home-stat-sub">Tap to configure</span>
            </>
          )}
        </button>

        <button
          type="button"
          className="home-v2-stat"
          onClick={() => void setActiveTab("screen_time")}
          title="View today's screen time breakdown"
        >
          <div className="home-stat-head">
            <Clock size={13} className="shelf-icon" aria-hidden="true" />
            <span>Screen Time</span>
          </div>
          <span className="home-stat-val aura-tabular">
            {screenTime ? formatScreenTime(screenTime.totalSeconds) : "0m"}
          </span>
          <span className="home-stat-sub">
            {topApp ? `Top: ${topApp.appName}` : "Tracking active window"}
          </span>
        </button>
      </div>

      <div className="home-v2-bottom">
        <div className="home-v2-notifs">
          <div className="home-notifs-head">
            <span className="devices-col-title">
              <Bell size={11} aria-hidden="true" /> Recent notifications
            </span>
            <span className="process-pid">
              {notificationCapability?.hasPackageIdentity ? "Windows + Island" : "Island Feed"}
            </span>
          </div>

          {notificationsFeed.length === 0 ? (
            <div className="home-notifs-empty">
              {notificationCapability?.hasPackageIdentity
                ? "No recent notifications."
                : "No recent alerts yet. External Windows notifications activate in the MSIX build."}
            </div>
          ) : (
            <div className="timer-list">
              {notificationsFeed.slice(0, 4).map((n) => (
                <div key={n.id} className="home-notif-row">
                  <span className="status-chip">{n.source}</span>
                  <span className="shelf-name">{n.title}</span>
                  <span className="shelf-path">{n.body}</span>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="home-v2-actions">
          <button
            type="button"
            className="home-cta-btn"
            onClick={() => void setActiveTab("ai_coding")}
          >
            <span className="launcher-tile-icon">
              <Bot size={15} aria-hidden="true" />
            </span>
            <span className="launcher-tile-text">
              <span className="launcher-tile-label">AI Coding</span>
              <span className="home-stat-sub aura-tabular">
                {aiCoding
                  ? `${aiCoding.totalSessions} sessions · ${aiCoding.totalTokens.toLocaleString()} tok`
                  : "Local usage logs"}
              </span>
            </span>
          </button>

          <button
            type="button"
            className="home-cta-btn home-cta-btn--ask"
            onClick={() => void setActiveTab("ask")}
          >
            <span className="launcher-tile-icon">
              <Sparkles size={15} aria-hidden="true" />
            </span>
            <span className="launcher-tile-text">
              <span className="launcher-tile-label">Ask AI Agent</span>
              <span className="home-stat-sub">Assistant & commands</span>
            </span>
          </button>
        </div>
      </div>
    </div>
  );
}
