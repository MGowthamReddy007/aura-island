use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::window_manager::UiMode;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    PureBlack,
    EmberDark,
    Vivid,
    #[serde(alias = "frost_silver")]
    Silver,
    Modern,
    Bento,
    #[default]
    #[serde(alias = "aura_glass")]
    LiquidGlass,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveActivityPrefs {
    pub music: bool,
    pub timers: bool,
    pub water: bool,
    pub system_alerts: bool,
    pub messages: bool,
}

impl Default for LiveActivityPrefs {
    fn default() -> Self {
        Self {
            music: true,
            timers: true,
            water: true,
            system_alerts: true,
            messages: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct WaterConfig {
    pub daily_goal_ml: u32,
    pub cup_ml: u32,
    pub reminder_interval_mins: u32,
    pub reminders_enabled: bool,
}

impl Default for WaterConfig {
    fn default() -> Self {
        Self {
            daily_goal_ml: 2500,
            cup_ml: 250,
            reminder_interval_mins: 45,
            reminders_enabled: true,
        }
    }
}

pub fn default_enabled_tools() -> Vec<String> {
    vec![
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
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn default_pinned_tabs() -> Vec<String> {
    vec!["system", "music", "timer", "clipboard", "notes"]
        .into_iter()
        .map(String::from)
        .collect()
}

fn default_glass_opacity() -> u8 {
    78
}

fn default_notch_style() -> String {
    "mac_notch".to_string()
}

fn default_notch_animation() -> String {
    "spring".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WeatherConfig {
    pub auto_location: bool,
    pub city: String,
    pub latitude: f64,
    pub longitude: f64,
    pub unit: String,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            auto_location: true,
            city: "Detecting location...".to_string(),
            latitude: 12.9716,
            longitude: 77.5946,
            unit: "celsius".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AskConfig {
    pub provider: String,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub api_key_configured: bool,
    pub api_key_hint: String,
}

impl Default for AskConfig {
    fn default() -> Self {
        Self {
            provider: "local_agent".to_string(),
            endpoint: "http://localhost:11434/api/chat".to_string(),
            model: "llama3.2".to_string(),
            api_key: String::new(),
            api_key_configured: false,
            api_key_hint: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct UserPreferences {
    pub ui_mode: UiMode,
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
    pub theme: ThemeId,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: u8,
    #[serde(default = "default_notch_style")]
    pub notch_style: String,
    #[serde(default = "default_notch_animation")]
    pub notch_animation: String,
    #[serde(default = "default_enabled_tools")]
    pub enabled_tools: Vec<String>,
    #[serde(default = "default_pinned_tabs")]
    pub pinned_tabs: Vec<String>,
    pub live_activities: LiveActivityPrefs,
    pub water_config: WaterConfig,
    pub weather_config: WeatherConfig,
    pub ask_config: AskConfig,
}

impl UserPreferences {
    /// Returns a copy safe to send across Tauri IPC with API keys redacted.
    pub fn redacted_for_ipc(&self) -> Self {
        let mut copy = self.clone();
        let has_key =
            !copy.ask_config.api_key.trim().is_empty() || copy.ask_config.api_key_configured;
        if copy.ask_config.api_key_hint.is_empty() && !copy.ask_config.api_key.trim().is_empty() {
            if let Ok(plain) = crate::secrets::unprotect_secret(&copy.ask_config.api_key) {
                copy.ask_config.api_key_hint = crate::secrets::mask_secret(&plain);
            }
        }
        copy.ask_config.api_key = String::new();
        copy.ask_config.api_key_configured = has_key;
        if !has_key {
            copy.ask_config.api_key_hint = String::new();
        }
        copy
    }
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            ui_mode: UiMode::Simple,
            reduce_motion: false,
            reduce_transparency: false,
            theme: ThemeId::LiquidGlass,
            glass_opacity: default_glass_opacity(),
            notch_style: default_notch_style(),
            notch_animation: default_notch_animation(),
            enabled_tools: default_enabled_tools(),
            pinned_tabs: default_pinned_tabs(),
            live_activities: LiveActivityPrefs::default(),
            water_config: WaterConfig::default(),
            weather_config: WeatherConfig::default(),
            ask_config: AskConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardRecord {
    pub id: String,
    pub kind: String,
    pub content: String,
    pub preview: String,
    pub pinned: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NoteRecord {
    pub id: String,
    pub title: String,
    pub body: String,
    pub is_checklist: bool,
    pub pinned: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WaterEntryRecord {
    pub id: i64,
    pub date_key: String,
    pub amount_ml: u32,
    pub logged_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTimeAppRecord {
    pub app_name: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NotificationFeedItem {
    pub id: String,
    pub source: String,
    pub title: String,
    pub body: String,
    pub timestamp_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: i64,
    pub timestamp_ms: i64,
    pub action: String,
    pub tier: String,
    pub target: String,
    pub outcome: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
    Completed,
}

impl TimerStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "running" => Self::Running,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            _ => Self::Idle,
        }
    }
}

fn default_timer_kind() -> String {
    "timer".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TimerRecord {
    pub id: String,
    pub label: String,
    pub total_seconds: u32,
    pub remaining_seconds: u32,
    pub status: TimerStatus,
    #[serde(default = "default_timer_kind")]
    pub kind: String,
    #[serde(default)]
    pub repeat: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItemRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub pinned_at: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    App,
    Folder,
    Url,
    Script,
}

impl TileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Folder => "folder",
            Self::Url => "url",
            Self::Script => "script",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "folder" => Self::Folder,
            "url" => Self::Url,
            "script" => Self::Script,
            _ => Self::App,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherTileRecord {
    pub id: String,
    pub label: String,
    pub kind: TileKind,
    pub target: String,
    pub created_at: i64,
}

pub struct SettingsStore {
    conn: Mutex<Connection>,
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl SettingsStore {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;

        conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA secure_delete = ON;
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at INTEGER NOT NULL
            );
            ",
        )
        .map_err(|e| e.to_string())?;

        let current_version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;

        if current_version < 1 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS preferences (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS audit_log (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    timestamp_ms INTEGER NOT NULL,
                    action TEXT NOT NULL,
                    tier TEXT NOT NULL,
                    target TEXT NOT NULL,
                    outcome TEXT NOT NULL,
                    detail TEXT
                );
                CREATE TABLE IF NOT EXISTS timers (
                    id TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    total_seconds INTEGER NOT NULL,
                    remaining_seconds INTEGER NOT NULL,
                    status TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );
                ",
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
                params![now_millis()],
            )
            .map_err(|e| e.to_string())?;
        }

        if current_version < 2 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS shelf_items (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    path TEXT NOT NULL UNIQUE,
                    is_dir INTEGER NOT NULL DEFAULT 0,
                    pinned_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS launcher_tiles (
                    id TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    target TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );
                ",
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (2, ?1)",
                params![now_millis()],
            )
            .map_err(|e| e.to_string())?;
        }

        if current_version < 3 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS clipboard_items (
                    id TEXT PRIMARY KEY,
                    kind TEXT NOT NULL,
                    content TEXT NOT NULL UNIQUE,
                    preview TEXT NOT NULL,
                    pinned INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS notes (
                    id TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    body TEXT NOT NULL,
                    is_checklist INTEGER NOT NULL DEFAULT 0,
                    pinned INTEGER NOT NULL DEFAULT 0,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS water_log (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    date_key TEXT NOT NULL,
                    amount_ml INTEGER NOT NULL,
                    logged_at INTEGER NOT NULL
                );
                ",
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (3, ?1)",
                params![now_millis()],
            )
            .map_err(|e| e.to_string())?;
        }

        if current_version < 4 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS screen_time_daily (
                    date_key TEXT NOT NULL,
                    app_name TEXT NOT NULL,
                    seconds INTEGER NOT NULL DEFAULT 0,
                    updated_at INTEGER NOT NULL,
                    PRIMARY KEY (date_key, app_name)
                );
                CREATE TABLE IF NOT EXISTS notifications_feed (
                    id TEXT PRIMARY KEY,
                    source TEXT NOT NULL,
                    title TEXT NOT NULL,
                    body TEXT NOT NULL,
                    timestamp_ms INTEGER NOT NULL
                );
                ",
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (4, ?1)",
                params![now_millis()],
            )
            .map_err(|e| e.to_string())?;
        }

        if current_version < 5 {
            conn.execute_batch(
                "
                ALTER TABLE timers ADD COLUMN kind TEXT NOT NULL DEFAULT 'timer';
                ALTER TABLE timers ADD COLUMN repeat_enabled INTEGER NOT NULL DEFAULT 0;
                ",
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (5, ?1)",
                params![now_millis()],
            )
            .map_err(|e| e.to_string())?;
        }

        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
    }

    pub fn get_preferences(&self) -> Result<UserPreferences, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare("SELECT value FROM preferences WHERE key = 'user_preferences'")
            .map_err(|e| e.to_string())?;

        let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let json: String = row.get(0).map_err(|e| e.to_string())?;
            serde_json::from_str(&json).map_err(|e| e.to_string())
        } else {
            Ok(UserPreferences::default())
        }
    }

    pub fn save_preferences(&self, prefs: &UserPreferences) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;

        let existing_ask: Option<AskConfig> = conn
            .prepare("SELECT value FROM preferences WHERE key = 'user_preferences'")
            .ok()
            .and_then(|mut stmt| {
                let mut rows = stmt.query([]).ok()?;
                let row = rows.next().ok()??;
                let raw_json: String = row.get(0).ok()?;
                serde_json::from_str::<UserPreferences>(&raw_json)
                    .ok()
                    .map(|p| p.ask_config)
            });

        let mut to_save = prefs.clone();
        let incoming_key = to_save.ask_config.api_key.trim().to_string();
        if !incoming_key.is_empty() {
            if let Ok(plain) = crate::secrets::unprotect_secret(&incoming_key) {
                to_save.ask_config.api_key_hint = crate::secrets::mask_secret(&plain);
                to_save.ask_config.api_key = crate::secrets::protect_secret(&plain)?;
            } else {
                to_save.ask_config.api_key_hint = crate::secrets::mask_secret(&incoming_key);
                to_save.ask_config.api_key = crate::secrets::protect_secret(&incoming_key)?;
            }
            to_save.ask_config.api_key_configured = true;
        } else if to_save.ask_config.api_key_configured {
            if let Some(prev) = existing_ask {
                if !prev.api_key.trim().is_empty() {
                    let plain = crate::secrets::unprotect_secret(&prev.api_key).unwrap_or_default();
                    to_save.ask_config.api_key = if prev.api_key.starts_with("dpapi:v1:") {
                        prev.api_key
                    } else if !plain.is_empty() {
                        crate::secrets::protect_secret(&plain).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    to_save.ask_config.api_key_hint = if !prev.api_key_hint.is_empty() {
                        prev.api_key_hint
                    } else {
                        crate::secrets::mask_secret(&plain)
                    };
                    to_save.ask_config.api_key_configured = !to_save.ask_config.api_key.is_empty();
                } else {
                    to_save.ask_config.api_key_configured = false;
                    to_save.ask_config.api_key_hint = String::new();
                }
            } else {
                to_save.ask_config.api_key_configured = false;
                to_save.ask_config.api_key_hint = String::new();
            }
        } else {
            to_save.ask_config.api_key = String::new();
            to_save.ask_config.api_key_hint = String::new();
        }

        let json = serde_json::to_string(&to_save).map_err(|e| e.to_string())?;
        conn.execute(
            "
            INSERT INTO preferences (key, value, updated_at)
            VALUES ('user_preferences', ?1, ?2)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
            ",
            params![json, now_millis()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_kv_raw(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare("SELECT value FROM preferences WHERE key = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt.query(params![key]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let value: String = row.get(0).map_err(|e| e.to_string())?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    pub fn set_kv_raw(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO preferences (key, value, updated_at)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
            ",
            params![key, value, now_millis()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn append_audit_entry(
        &self,
        action: &str,
        tier: &str,
        target: &str,
        outcome: &str,
        detail: Option<&str>,
    ) -> Result<i64, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO audit_log (timestamp_ms, action, tier, target, outcome, detail)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ",
            params![now_millis(), action, tier, target, outcome, detail],
        )
        .map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_audit_entries(&self, limit: usize) -> Result<Vec<AuditEntry>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let safe_limit = limit.clamp(1, 200) as i64;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, timestamp_ms, action, tier, target, outcome, detail
                FROM audit_log
                ORDER BY id DESC
                LIMIT ?1
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map(params![safe_limit], |row| {
                Ok(AuditEntry {
                    id: row.get(0)?,
                    timestamp_ms: row.get(1)?,
                    action: row.get(2)?,
                    tier: row.get(3)?,
                    target: row.get(4)?,
                    outcome: row.get(5)?,
                    detail: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn upsert_timer(&self, timer: &TimerRecord) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO timers (id, label, total_seconds, remaining_seconds, status, kind, repeat_enabled, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                total_seconds = excluded.total_seconds,
                remaining_seconds = excluded.remaining_seconds,
                status = excluded.status,
                kind = excluded.kind,
                repeat_enabled = excluded.repeat_enabled
            ",
            params![
                timer.id,
                timer.label,
                timer.total_seconds,
                timer.remaining_seconds,
                timer.status.as_str(),
                if timer.kind == "reminder" { "reminder" } else { "timer" },
                if timer.repeat { 1 } else { 0 },
                now_millis()
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_timers(&self) -> Result<Vec<TimerRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, label, total_seconds, remaining_seconds, status, kind, repeat_enabled
                FROM timers
                ORDER BY created_at ASC
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map([], |row| {
                let status_raw: String = row.get(4)?;
                let kind_raw: String = row.get(5)?;
                let repeat_int: i64 = row.get(6)?;
                Ok(TimerRecord {
                    id: row.get(0)?,
                    label: row.get(1)?,
                    total_seconds: row.get(2)?,
                    remaining_seconds: row.get(3)?,
                    status: TimerStatus::parse(&status_raw),
                    kind: if kind_raw == "reminder" {
                        "reminder".to_string()
                    } else {
                        "timer".to_string()
                    },
                    repeat: repeat_int != 0,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn delete_timer(&self, id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM timers WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_shelf_item(&self, item: &ShelfItemRecord) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO shelf_items (id, name, path, is_dir, pinned_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(path) DO UPDATE SET
                name = excluded.name,
                is_dir = excluded.is_dir,
                pinned_at = excluded.pinned_at
            ",
            params![
                item.id,
                item.name,
                item.path,
                if item.is_dir { 1 } else { 0 },
                item.pinned_at
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_shelf_items(&self) -> Result<Vec<ShelfItemRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, name, path, is_dir, pinned_at
                FROM shelf_items
                ORDER BY pinned_at DESC
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map([], |row| {
                let is_dir_int: i64 = row.get(3)?;
                Ok(ShelfItemRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                    is_dir: is_dir_int != 0,
                    pinned_at: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn delete_shelf_item(&self, id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM shelf_items WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_shelf_items(&self) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM shelf_items", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_launcher_tile(&self, tile: &LauncherTileRecord) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO launcher_tiles (id, label, kind, target, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                kind = excluded.kind,
                target = excluded.target
            ",
            params![
                tile.id,
                tile.label,
                tile.kind.as_str(),
                tile.target,
                tile.created_at
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_launcher_tiles(&self) -> Result<Vec<LauncherTileRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, label, kind, target, created_at
                FROM launcher_tiles
                ORDER BY created_at ASC
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map([], |row| {
                let kind_raw: String = row.get(2)?;
                Ok(LauncherTileRecord {
                    id: row.get(0)?,
                    label: row.get(1)?,
                    kind: TileKind::parse(&kind_raw),
                    target: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn delete_launcher_tile(&self, id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM launcher_tiles WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_clipboard_item(&self, item: &ClipboardRecord) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO clipboard_items (id, kind, content, preview, pinned, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(content) DO UPDATE SET
                created_at = excluded.created_at,
                preview = excluded.preview
            ",
            params![
                item.id,
                item.kind,
                item.content,
                item.preview,
                if item.pinned { 1 } else { 0 },
                item.created_at
            ],
        )
        .map_err(|e| e.to_string())?;
        // Keep unpinned history bounded to 100 items
        conn.execute(
            "
            DELETE FROM clipboard_items
            WHERE pinned = 0 AND id NOT IN (
                SELECT id FROM clipboard_items WHERE pinned = 0 ORDER BY created_at DESC LIMIT 100
            )
            ",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_clipboard_items(&self, limit: usize) -> Result<Vec<ClipboardRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, kind, content, preview, pinned, created_at
                FROM clipboard_items
                ORDER BY pinned DESC, created_at DESC
                LIMIT ?1
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map(params![limit.clamp(1, 200) as i64], |row| {
                let pinned_int: i64 = row.get(4)?;
                Ok(ClipboardRecord {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    content: row.get(2)?,
                    preview: row.get(3)?,
                    pinned: pinned_int != 0,
                    created_at: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn set_clipboard_pinned(&self, id: &str, pinned: bool) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "UPDATE clipboard_items SET pinned = ?1 WHERE id = ?2",
            params![if pinned { 1 } else { 0 }, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_clipboard_item(&self, id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_unpinned_clipboard(&self) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM clipboard_items WHERE pinned = 0", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_note(&self, note: &NoteRecord) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO notes (id, title, body, is_checklist, pinned, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                body = excluded.body,
                is_checklist = excluded.is_checklist,
                pinned = excluded.pinned,
                updated_at = excluded.updated_at
            ",
            params![
                note.id,
                note.title,
                note.body,
                if note.is_checklist { 1 } else { 0 },
                if note.pinned { 1 } else { 0 },
                note.updated_at
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_notes(&self) -> Result<Vec<NoteRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, title, body, is_checklist, pinned, updated_at
                FROM notes
                ORDER BY pinned DESC, updated_at DESC
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map([], |row| {
                let is_cl: i64 = row.get(3)?;
                let pinned_int: i64 = row.get(4)?;
                Ok(NoteRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    body: row.get(2)?,
                    is_checklist: is_cl != 0,
                    pinned: pinned_int != 0,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn delete_note(&self, id: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute("DELETE FROM notes WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_water_entry(&self, date_key: &str, amount_ml: u32) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "INSERT INTO water_log (date_key, amount_ml, logged_at) VALUES (?1, ?2, ?3)",
            params![date_key, amount_ml, now_millis()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_water_entries(&self, date_key: &str) -> Result<Vec<WaterEntryRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, date_key, amount_ml, logged_at
                FROM water_log
                WHERE date_key = ?1
                ORDER BY logged_at DESC
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map(params![date_key], |row| {
                Ok(WaterEntryRecord {
                    id: row.get(0)?,
                    date_key: row.get(1)?,
                    amount_ml: row.get(2)?,
                    logged_at: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn clear_water_entries_for_date(&self, date_key: &str) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "DELETE FROM water_log WHERE date_key = ?1",
            params![date_key],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_screen_time_seconds(
        &self,
        date_key: &str,
        app_name: &str,
        delta_secs: u64,
    ) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT INTO screen_time_daily (date_key, app_name, seconds, updated_at)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(date_key, app_name) DO UPDATE SET
                seconds = seconds + excluded.seconds,
                updated_at = excluded.updated_at
            ",
            params![date_key, app_name, delta_secs as i64, now_millis()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_screen_time_for_date(
        &self,
        date_key: &str,
    ) -> Result<Vec<ScreenTimeAppRecord>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT app_name, seconds
                FROM screen_time_daily
                WHERE date_key = ?1
                ORDER BY seconds DESC
                LIMIT 20
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map(params![date_key], |row| {
                let secs: i64 = row.get(1)?;
                Ok(ScreenTimeAppRecord {
                    app_name: row.get(0)?,
                    seconds: secs.max(0) as u64,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn push_notification(&self, item: &NotificationFeedItem) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        conn.execute(
            "
            INSERT OR REPLACE INTO notifications_feed (id, source, title, body, timestamp_ms)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ",
            params![
                item.id,
                item.source,
                item.title,
                item.body,
                item.timestamp_ms
            ],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "
            DELETE FROM notifications_feed
            WHERE id NOT IN (
                SELECT id FROM notifications_feed ORDER BY timestamp_ms DESC LIMIT 40
            )
            ",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_notifications(&self, limit: usize) -> Result<Vec<NotificationFeedItem>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "SettingsStore lock poisoned".to_string())?;
        let mut stmt = conn
            .prepare(
                "
                SELECT id, source, title, body, timestamp_ms
                FROM notifications_feed
                ORDER BY timestamp_ms DESC
                LIMIT ?1
                ",
            )
            .map_err(|e| e.to_string())?;

        let mapped = stmt
            .query_map(params![limit.clamp(1, 50) as i64], |row| {
                Ok(NotificationFeedItem {
                    id: row.get(0)?,
                    source: row.get(1)?,
                    title: row.get(2)?,
                    body: row.get(3)?,
                    timestamp_ms: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for item in mapped {
            items.push(item.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_migrations_and_preferences_roundtrip() {
        let store = SettingsStore::open_in_memory().expect("in-memory store");
        assert_eq!(store.schema_version().unwrap(), 5);

        let initial = store.get_preferences().unwrap();
        assert_eq!(initial, UserPreferences::default());

        let updated = UserPreferences {
            ui_mode: UiMode::Power,
            reduce_motion: true,
            reduce_transparency: true,
            theme: ThemeId::PureBlack,
            glass_opacity: 90,
            ..UserPreferences::default()
        };
        store.save_preferences(&updated).unwrap();
        assert_eq!(store.get_preferences().unwrap(), updated);
    }

    #[test]
    fn test_audit_log_records_newest_first() {
        let store = SettingsStore::open_in_memory().unwrap();
        store
            .append_audit_entry("process:close", "risky", "notepad.exe", "confirmed", None)
            .unwrap();
        store
            .append_audit_entry(
                "port:kill",
                "risky",
                "3000",
                "failed",
                Some("access denied"),
            )
            .unwrap();

        let entries = store.list_audit_entries(10).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].action, "port:kill");
        assert_eq!(entries[0].detail.as_deref(), Some("access denied"));
        assert_eq!(entries[1].action, "process:close");
    }

    #[test]
    fn test_timer_crud_roundtrip() {
        let store = SettingsStore::open_in_memory().unwrap();
        let timer = TimerRecord {
            id: "focus-25".to_string(),
            label: "Focus".to_string(),
            total_seconds: 1500,
            remaining_seconds: 1200,
            status: TimerStatus::Paused,
            kind: "reminder".to_string(),
            repeat: true,
        };
        store.upsert_timer(&timer).unwrap();

        let list = store.list_timers().unwrap();
        assert_eq!(list, vec![timer]);

        store.delete_timer("focus-25").unwrap();
        assert!(store.list_timers().unwrap().is_empty());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_preferences_redacts_and_preserves_encrypted_api_key() {
        let store = SettingsStore::open_in_memory().unwrap();
        let mut prefs = UserPreferences::default();
        prefs.ask_config.api_key = "sk-test-secret-4321".to_string();
        store.save_preferences(&prefs).unwrap();

        let stored = store.get_preferences().unwrap();
        assert!(stored.ask_config.api_key.starts_with("dpapi:v1:"));
        assert!(!stored.ask_config.api_key.contains("sk-test-secret-4321"));

        let safe = stored.redacted_for_ipc();
        assert!(safe.ask_config.api_key.is_empty());
        assert!(safe.ask_config.api_key_configured);
        assert_eq!(safe.ask_config.api_key_hint, "••••4321");

        // Saving unrelated preferences with empty api_key preserves the encrypted secret
        let mut next = safe.clone();
        next.theme = ThemeId::EmberDark;
        store.save_preferences(&next).unwrap();
        let reloaded = store.get_preferences().unwrap();
        assert!(reloaded.ask_config.api_key.starts_with("dpapi:v1:"));
        assert_eq!(
            crate::secrets::unprotect_secret(&reloaded.ask_config.api_key).unwrap(),
            "sk-test-secret-4321"
        );
    }
}
