export type IslandState = "collapsed" | "peek" | "expanded" | "hidden";

export type UiMode = "simple" | "power";

export type IslandTab =
  | "home"
  | "system"
  | "music"
  | "timer"
  | "shelf"
  | "launcher"
  | "clipboard"
  | "notes"
  | "water"
  | "weather"
  | "calendar"
  | "links"
  | "messages"
  | "converter"
  | "screen_time"
  | "analytics"
  | "ai_coding"
  | "dev"
  | "ask"
  | "settings";

export interface IslandSnapshot {
  state: IslandState;
  mode: UiMode;
  activeTab: IslandTab;
  isFullscreenSuppressed: boolean;
  glassApplied: boolean;
}

export type PlaybackStatus = "playing" | "paused" | "stopped" | "none";

export type MediaCommand = "play_pause" | "next" | "previous";

export interface MediaSnapshot {
  hasSession: boolean;
  title: string;
  artist: string;
  album: string;
  sourceApp: string;
  status: PlaybackStatus;
  positionMs: number;
  durationMs: number;
  thumbnailDataUrl: string | null;
}

export interface LyricLine {
  timeMs: number;
  text: string;
}

export interface LyricsResult {
  found: boolean;
  synced: LyricLine[];
  plain: string | null;
}

export type TimerStatus = "idle" | "running" | "paused" | "completed";

export type TimerKind = "timer" | "reminder";

export interface TimerRecord {
  id: string;
  label: string;
  totalSeconds: number;
  remainingSeconds: number;
  status: TimerStatus;
  kind?: TimerKind;
  repeat?: boolean;
}

export interface AuditEntry {
  id: number;
  timestampMs: number;
  action: string;
  tier: string;
  target: string;
  outcome: string;
  detail: string | null;
}

export interface ShelfItemView {
  id: string;
  name: string;
  path: string;
  isDir: boolean;
  exists: boolean;
  extension: string;
  pinnedAt: number;
}

export type TileKind = "app" | "folder" | "url" | "script";

export interface LauncherTileView {
  id: string;
  label: string;
  kind: TileKind;
  target: string;
  valid: boolean;
  requiresConfirmation: boolean;
}

export interface NotificationCapability {
  hasPackageIdentity: boolean;
  supported: boolean;
  statusMessage: string;
}

export type HealthLevel = "good" | "notice" | "critical";

export interface HealthVerdict {
  score: number;
  level: HealthLevel;
  headline: string;
  recommendation: string;
}

export interface BatteryInfo {
  available: boolean;
  percent: number;
  charging: boolean;
}

export interface MetricsSample {
  cpuPercent: number;
  ramPercent: number;
  diskPercent: number;
  netKbps: number;
}

export interface ProcessItem {
  pid: number;
  name: string;
  cpuPercent: number;
  memoryMb: number;
  isProtected: boolean;
}

export interface MetricsSnapshot {
  cpuPercent: number;
  perCoreCpu: number[];
  ramUsedGb: number;
  ramTotalGb: number;
  ramPercent: number;
  diskUsedGb: number;
  diskTotalGb: number;
  diskPercent: number;
  netRxKbps: number;
  netTxKbps: number;
  battery: BatteryInfo;
  health: HealthVerdict;
  history: MetricsSample[];
  topProcesses: ProcessItem[];
  selfCpuPercent: number;
  selfRamMb: number;
}

export interface RadioStatus {
  supported: boolean;
  enabled: boolean;
}

export interface QuickControlsSnapshot {
  keepAwake: boolean;
  brightnessSupported: boolean;
  brightnessPercent: number;
  wifi: RadioStatus;
  bluetooth: RadioStatus;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface AppAudioSession {
  pid: number;
  name: string;
  volumePercent: number;
  muted: boolean;
}

export interface BluetoothDeviceInfo {
  id: string;
  name: string;
  connected: boolean;
}

export interface DevicesSnapshot {
  masterVolumePercent: number;
  masterMuted: boolean;
  outputs: AudioDeviceInfo[];
  inputs: AudioDeviceInfo[];
  appSessions: AppAudioSession[];
  bluetoothDevices: BluetoothDeviceInfo[];
}

export interface PrivacyStatus {
  micInUse: boolean;
  micApps: string[];
  camInUse: boolean;
  camApps: string[];
}

export type ThemeId =
  | "pure_black"
  | "ember_dark"
  | "vivid"
  | "silver"
  | "modern"
  | "bento"
  | "liquid_glass";

export interface LiveActivityPrefs {
  music: boolean;
  timers: boolean;
  water: boolean;
  systemAlerts: boolean;
  messages: boolean;
}

export interface WaterConfig {
  dailyGoalMl: number;
  cupMl: number;
  reminderIntervalMins: number;
  remindersEnabled: boolean;
}

export interface WeatherConfig {
  autoLocation: boolean;
  city: string;
  latitude: number;
  longitude: number;
  unit: string;
}

export interface AskConfig {
  provider: string;
  endpoint: string;
  model: string;
  apiKey: string;
  apiKeyConfigured?: boolean;
  apiKeyHint?: string;
}

export type NotchStyle =
  | "mac_notch"
  | "glow_notch"
  | "comet_notch"
  | "eyes_notch"
  | "pill_island"
  | "minimal_bar";
export type NotchAnimation = "spring" | "breathe" | "comet" | "none";

export interface UserPreferences {
  uiMode: UiMode;
  reduceMotion: boolean;
  reduceTransparency: boolean;
  theme: ThemeId;
  glassOpacity: number;
  notchStyle: NotchStyle;
  notchAnimation: NotchAnimation;
  enabledTools: string[];
  pinnedTabs: string[];
  liveActivities: LiveActivityPrefs;
  waterConfig: WaterConfig;
  weatherConfig: WeatherConfig;
  askConfig: AskConfig;
}

export interface HourlyForecastPoint {
  label: string;
  temperatureC: number;
  rainChancePct: number;
  weatherCode: number;
  condition: string;
}

export interface WeatherSnapshot {
  city: string;
  autoLocation: boolean;
  temperatureC: number;
  apparentC: number;
  tempMaxC?: number;
  tempMinC?: number;
  rainChancePct?: number;
  uvIndex?: number;
  humidity: number;
  windKmh: number;
  condition: string;
  weatherCode: number;
  hourly?: HourlyForecastPoint[];
}

export interface AudioPeakSnapshot {
  peak: number;
  left: number;
  right: number;
}

export interface ScreenTimeAppRecord {
  appName: string;
  seconds: number;
}

export interface ScreenTimeSnapshot {
  dateKey: string;
  totalSeconds: number;
  apps: ScreenTimeAppRecord[];
}

export interface NotificationFeedItem {
  id: string;
  source: string;
  title: string;
  body: string;
  timestampMs: number;
}

export interface AiToolUsage {
  tool: string;
  detected: boolean;
  sessions: number;
  messages: number;
  tokens: number;
  logPath: string;
}

export interface AiCodingSnapshot {
  totalSessions: number;
  totalMessages: number;
  totalTokens: number;
  tools: AiToolUsage[];
}

export interface AskReply {
  reply: string;
  actionTaken: string | null;
  providerUsed: string;
}

export interface SupabaseStatusView {
  configured: boolean;
  signedIn: boolean;
  projectUrl: string;
  anonKeyHint: string;
  userEmail: string;
  lastBackupAtMs: number;
  lastRestoreAtMs: number;
}

export interface BackupActionResult {
  status: SupabaseStatusView;
  message: string;
  itemsCount: number;
}

export interface ClipboardRecord {
  id: string;
  kind: string;
  content: string;
  preview: string;
  pinned: boolean;
  createdAt: number;
}

export interface NoteRecord {
  id: string;
  title: string;
  body: string;
  isChecklist: boolean;
  pinned: boolean;
  updatedAt: number;
}

export interface WaterEntryRecord {
  id: number;
  dateKey: string;
  amountMl: number;
  loggedAt: number;
}

export interface WaterStatus {
  dateKey: string;
  totalMl: number;
  goalMl: number;
  cupMl: number;
  reminderIntervalMins: number;
  remindersEnabled: boolean;
  nextReminderMins: number;
  dueNow: boolean;
  instruction: string;
  entries: WaterEntryRecord[];
}
