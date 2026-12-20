import { Droplets, RotateCcw } from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

export function WaterWidget() {
  const { preferences, waterStatus, logWater, resetWater, savePreferences } =
    useWorkspaceStore();

  const total = waterStatus?.totalMl ?? 0;
  const goal = waterStatus?.goalMl ?? preferences.waterConfig.dailyGoalMl;
  const pct = goal > 0 ? Math.min(100, (total / goal) * 100) : 0;

  return (
    <div className="widget-card">
      <div className="water-header">
        <div className="water-title-group">
          <Droplets size={18} className="shelf-icon" aria-hidden="true" />
          <div>
            <h1 className="island-placeholder-title aura-tabular">
              {total} / {goal} ml
            </h1>
            <p className="media-artist">
              {waterStatus?.instruction ?? "Stay hydrated throughout your work session."}
            </p>
          </div>
        </div>

        <button
          type="button"
          className="island-icon-btn"
          title="Reset today's intake"
          aria-label="Reset today's water intake"
          onClick={() => void resetWater()}
        >
          <RotateCcw size={13} aria-hidden="true" />
        </button>
      </div>

      <div className="progress-track" aria-hidden="true">
        <div className="progress-fill" style={{ width: `${pct}%` }} />
      </div>

      <div className="water-controls">
        <div className="timer-presets">
          {[150, 250, 500].map((amt) => (
            <button
              key={amt}
              type="button"
              className={`status-chip ${amt === 250 ? "status-chip--primary" : "status-chip--btn"} aura-tabular`}
              onClick={() => void logWater(amt)}
            >
              +{amt} ml
            </button>
          ))}
        </div>

        <div className="timer-custom">
          <label className="launcher-subtitle" htmlFor="water-interval">
            Remind (m)
          </label>
          <input
            id="water-interval"
            type="number"
            min={10}
            max={180}
            value={preferences.waterConfig.reminderIntervalMins}
            onChange={(e) => {
              const val = Math.min(180, Math.max(10, Number(e.target.value) || 45));
              void savePreferences({
                ...preferences,
                waterConfig: {
                  ...preferences.waterConfig,
                  reminderIntervalMins: val,
                },
              });
            }}
            className="timer-input aura-tabular"
          />
          <button
            type="button"
            className={`status-chip ${preferences.waterConfig.remindersEnabled ? "status-chip--primary" : "status-chip--btn"}`}
            onClick={() =>
              void savePreferences({
                ...preferences,
                waterConfig: {
                  ...preferences.waterConfig,
                  remindersEnabled: !preferences.waterConfig.remindersEnabled,
                },
              })
            }
          >
            {preferences.waterConfig.remindersEnabled ? "Reminders On" : "Paused"}
          </button>
        </div>
      </div>
    </div>
  );
}
