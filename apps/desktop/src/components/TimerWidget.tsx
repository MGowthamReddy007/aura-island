import { useState } from "react";
import {
  Bell,
  Pause,
  Play,
  Plus,
  Repeat,
  RotateCcw,
  Timer,
  Trash2,
  Volume2,
} from "lucide-react";
import {
  formatDuration,
  playReminderChime,
  useMediaTimerStore,
} from "../store/mediaTimerStore";

const TIMER_PRESETS = [
  { label: "5m Break", seconds: 5 * 60 },
  { label: "15m Sprint", seconds: 15 * 60 },
  { label: "25m Focus", seconds: 25 * 60 },
];

const REMINDER_PRESETS = [
  { label: "Posture Check", seconds: 20 * 60, repeat: true },
  { label: "Eye Break 20-20", seconds: 20 * 60, repeat: true },
  { label: "Stretch Break", seconds: 45 * 60, repeat: true },
  { label: "Quick Check-in", seconds: 5 * 60, repeat: false },
];

type TimerTabMode = "timer" | "reminder";

function formatFireAt(remainingSeconds: number): string {
  const dt = new Date(Date.now() + Math.max(0, remainingSeconds) * 1000);
  return dt.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

function ReminderRing({ progress }: { progress: number }) {
  const r = 18;
  const c = 2 * Math.PI * r;
  const clamped = Math.min(100, Math.max(0, progress));
  const offset = c - (clamped / 100) * c;
  return (
    <svg width="46" height="46" viewBox="0 0 46 46" className="reminder-ring-svg" aria-hidden="true">
      <circle
        cx="23"
        cy="23"
        r={r}
        fill="none"
        stroke="rgba(255,255,255,0.12)"
        strokeWidth="3.5"
      />
      <circle
        cx="23"
        cy="23"
        r={r}
        fill="none"
        stroke="var(--aura-secondary)"
        strokeWidth="3.5"
        strokeLinecap="round"
        strokeDasharray={c}
        strokeDashoffset={offset}
        transform="rotate(-90 23 23)"
      />
      <foreignObject x="14" y="14" width="18" height="18">
        <div className="reminder-ring-icon">
          <Bell size={13} />
        </div>
      </foreignObject>
    </svg>
  );
}

export function TimerWidget() {
  const {
    timers,
    createTimer,
    startTimer,
    pauseTimer,
    resetTimer,
    snoozeTimer,
    deleteTimer,
  } = useMediaTimerStore();
  const [section, setSection] = useState<TimerTabMode>("reminder");
  const [customMinutes, setCustomMinutes] = useState("10");
  const [reminderLabel, setReminderLabel] = useState("");
  const [reminderMinutes, setReminderMinutes] = useState("15");
  const [reminderRepeat, setReminderRepeat] = useState(true);

  const countdowns = timers.filter((t) => t.kind !== "reminder");
  const reminders = timers.filter((t) => t.kind === "reminder");
  const visibleItems = section === "reminder" ? reminders : countdowns;
  const nextReminder =
    reminders
      .filter((t) => t.status === "running")
      .sort((a, b) => a.remainingSeconds - b.remainingSeconds)[0] ??
    reminders[0] ??
    null;

  const handleCustomCreate = () => {
    const parsed = Number.parseInt(customMinutes, 10);
    if (!Number.isFinite(parsed) || parsed <= 0) return;
    void createTimer(`${parsed}m Timer`, parsed * 60, { kind: "timer", repeat: false });
  };

  const handleReminderCreate = () => {
    const parsed = Number.parseInt(reminderMinutes, 10);
    if (!Number.isFinite(parsed) || parsed <= 0) return;
    const cleanLabel = reminderLabel.trim() || `${parsed}m Reminder`;
    void createTimer(cleanLabel, parsed * 60, {
      kind: "reminder",
      repeat: reminderRepeat,
    });
    setReminderLabel("");
  };

  return (
    <div className="widget-card timer-widget-card">
      <div className="timer-mode-header">
        <div className="segmented-control" role="tablist" aria-label="Timer section">
          <button
            type="button"
            role="tab"
            aria-selected={section === "reminder"}
            className={`segmented-btn ${section === "reminder" ? "segmented-btn--active" : ""}`}
            onClick={() => setSection("reminder")}
          >
            <Bell size={11} aria-hidden="true" />
            <span>Reminders ({reminders.length})</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={section === "timer"}
            className={`segmented-btn ${section === "timer" ? "segmented-btn--active" : ""}`}
            onClick={() => setSection("timer")}
          >
            <Timer size={11} aria-hidden="true" />
            <span>Timers ({countdowns.length})</span>
          </button>
        </div>

        <div className="timer-header-right">
          {section === "reminder" && (
            <button
              type="button"
              className="status-chip status-chip--btn"
              onClick={() => playReminderChime(true)}
              title="Preview reminder chime sound"
            >
              <Volume2 size={10} aria-hidden="true" />
              <span>Test chime</span>
            </button>
          )}
          <span className="timer-session-meta aura-tabular">
            {timers.filter((t) => t.status === "running").length} active
          </span>
        </div>
      </div>

      {section === "timer" ? (
        <div className="timer-toolbar">
          <div className="timer-presets">
            {TIMER_PRESETS.map((preset) => (
              <button
                key={preset.label}
                type="button"
                className="status-chip status-chip--btn"
                onClick={() =>
                  void createTimer(preset.label, preset.seconds, {
                    kind: "timer",
                    repeat: false,
                  })
                }
              >
                <Plus size={11} aria-hidden="true" />
                <span>{preset.label}</span>
              </button>
            ))}
          </div>

          <div className="timer-custom">
            <input
              type="number"
              min={1}
              max={1440}
              value={customMinutes}
              onChange={(e) => setCustomMinutes(e.target.value)}
              aria-label="Custom timer minutes"
              className="timer-input aura-tabular"
            />
            <button
              type="button"
              className="status-chip status-chip--primary"
              onClick={handleCustomCreate}
            >
              Start
            </button>
          </div>
        </div>
      ) : (
        <div className="timer-reminder-panel">
          {nextReminder && (
            <div className="reminder-hero-card">
              <div className="reminder-hero-left">
                <ReminderRing
                  progress={
                    nextReminder.totalSeconds > 0
                      ? ((nextReminder.totalSeconds - nextReminder.remainingSeconds) /
                          nextReminder.totalSeconds) *
                        100
                      : 0
                  }
                />
                <div className="reminder-hero-meta">
                  <div className="reminder-hero-title-row">
                    <span className="reminder-hero-title">{nextReminder.label}</span>
                    {nextReminder.repeat && (
                      <span className="timer-repeat-badge">
                        <Repeat size={9} aria-hidden="true" />
                        <span>Every {Math.max(1, Math.round(nextReminder.totalSeconds / 60))}m</span>
                      </span>
                    )}
                  </div>
                  <span className="reminder-hero-sub aura-tabular">
                    {nextReminder.status === "running"
                      ? `Fires at ${formatFireAt(nextReminder.remainingSeconds)}`
                      : nextReminder.status === "completed"
                        ? "Completed — hit +5m or restart"
                        : "Paused"}
                  </span>
                </div>
              </div>

              <div className="reminder-hero-right">
                <span className="reminder-hero-countdown aura-tabular">
                  {formatDuration(nextReminder.remainingSeconds)}
                </span>
                <div className="timer-row-actions">
                  <button
                    type="button"
                    className="status-chip status-chip--primary aura-tabular"
                    onClick={() => void snoozeTimer(nextReminder.id, 300)}
                    title="Add 5 minutes"
                  >
                    +5m
                  </button>
                  {nextReminder.status === "running" ? (
                    <button
                      type="button"
                      className="island-icon-btn"
                      aria-label={`Pause ${nextReminder.label}`}
                      onClick={() => void pauseTimer(nextReminder.id)}
                    >
                      <Pause size={13} aria-hidden="true" />
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="island-icon-btn"
                      aria-label={`Start ${nextReminder.label}`}
                      onClick={() => void startTimer(nextReminder.id)}
                    >
                      <Play size={13} aria-hidden="true" />
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}

          <div className="timer-reminder-composer">
            <input
              type="text"
              value={reminderLabel}
              onChange={(e) => setReminderLabel(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  handleReminderCreate();
                }
              }}
              placeholder="Remind me to... (e.g. Drink water, stretch, push PR)"
              aria-label="Reminder session label"
              className="timer-text-input"
              maxLength={60}
            />
            <input
              type="number"
              min={1}
              max={1440}
              value={reminderMinutes}
              onChange={(e) => setReminderMinutes(e.target.value)}
              aria-label="Reminder minutes"
              className="timer-input aura-tabular"
            />
            <button
              type="button"
              className={`status-chip status-chip--btn ${
                reminderRepeat ? "status-chip--primary" : ""
              }`}
              onClick={() => setReminderRepeat((prev) => !prev)}
              title="Repeat reminder automatically each cycle"
            >
              <Repeat size={11} aria-hidden="true" />
              <span>{reminderRepeat ? "Loop" : "Once"}</span>
            </button>
            <button
              type="button"
              className="status-chip status-chip--primary"
              onClick={handleReminderCreate}
            >
              <Bell size={11} aria-hidden="true" />
              <span>Set</span>
            </button>
          </div>

          <div className="timer-presets timer-presets--wrap">
            {REMINDER_PRESETS.map((preset) => (
              <button
                key={preset.label}
                type="button"
                className="status-chip status-chip--btn"
                onClick={() =>
                  void createTimer(preset.label, preset.seconds, {
                    kind: "reminder",
                    repeat: preset.repeat,
                  })
                }
              >
                <Plus size={10} aria-hidden="true" />
                <span>
                  {preset.label} · {Math.round(preset.seconds / 60)}m
                </span>
                {preset.repeat && <Repeat size={9} aria-hidden="true" />}
              </button>
            ))}
          </div>
        </div>
      )}

      {visibleItems.length === 0 ? (
        <div className="timer-empty">
          {section === "reminder"
            ? "No reminder sessions active. Pick a quick check or type a custom reminder above."
            : "No timers active. Pick a quick preset or enter minutes to start a countdown."}
        </div>
      ) : (
        <div className="timer-list">
          {visibleItems.map((timer) => {
            const pct =
              timer.totalSeconds > 0
                ? ((timer.totalSeconds - timer.remainingSeconds) / timer.totalSeconds) * 100
                : 0;
            const isReminder = timer.kind === "reminder";
            return (
              <div key={timer.id} className="timer-row">
                <div className="timer-info">
                  <div className="timer-label-row">
                    <span className="timer-label-wrap">
                      {isReminder && (
                        <Bell size={11} className="timer-kind-icon" aria-hidden="true" />
                      )}
                      <span className="timer-label">{timer.label}</span>
                      {timer.status === "running" && (
                        <span className="timer-fire-at aura-tabular">
                          @ {formatFireAt(timer.remainingSeconds)}
                        </span>
                      )}
                      {timer.repeat && (
                        <span className="timer-repeat-badge">
                          <Repeat size={9} aria-hidden="true" />
                          <span>{Math.max(1, Math.round(timer.totalSeconds / 60))}m</span>
                        </span>
                      )}
                    </span>
                    <span className="timer-countdown aura-tabular">
                      {formatDuration(timer.remainingSeconds)}
                    </span>
                  </div>
                  <div className="progress-track" aria-hidden="true">
                    <div
                      className={`progress-fill ${
                        timer.status === "completed" ? "progress-fill--good" : ""
                      }`}
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                </div>

                <div className="timer-row-actions">
                  <button
                    type="button"
                    className="status-chip status-chip--btn aura-tabular"
                    aria-label={`Snooze ${timer.label} by 5 minutes`}
                    title="+5 min"
                    onClick={() => void snoozeTimer(timer.id, 300)}
                  >
                    +5m
                  </button>
                  {timer.status === "running" ? (
                    <button
                      type="button"
                      className="island-icon-btn"
                      aria-label={`Pause ${timer.label}`}
                      onClick={() => void pauseTimer(timer.id)}
                    >
                      <Pause size={13} aria-hidden="true" />
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="island-icon-btn"
                      aria-label={`Start ${timer.label}`}
                      onClick={() => void startTimer(timer.id)}
                    >
                      <Play size={13} aria-hidden="true" />
                    </button>
                  )}
                  <button
                    type="button"
                    className="island-icon-btn"
                    aria-label={`Reset ${timer.label}`}
                    onClick={() => void resetTimer(timer.id)}
                  >
                    <RotateCcw size={13} aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    className="island-icon-btn"
                    aria-label={`Delete ${timer.label}`}
                    onClick={() => void deleteTimer(timer.id)}
                  >
                    <Trash2 size={13} aria-hidden="true" />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
