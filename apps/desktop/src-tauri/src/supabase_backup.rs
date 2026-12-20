use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::launcher::build_tile_view;
use crate::rate_limiter::RateLimiter;
use crate::secrets::{mask_secret, protect_secret, unprotect_secret};
use crate::settings_store::{
    now_millis, ClipboardRecord, LauncherTileRecord, NoteRecord, SettingsStore, ShelfItemRecord,
    TimerRecord, TimerStatus, UserPreferences,
};
use crate::shelf::build_shelf_view;
use crate::timer::TimerServiceState;

const SUPABASE_CONFIG_KEY: &str = "supabase_backup_config";
const BACKUP_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SupabaseConfigStored {
    project_url: String,
    anon_key_enc: String,
    anon_key_hint: String,
    access_token_enc: String,
    refresh_token_enc: String,
    user_id: String,
    user_email: String,
    last_backup_at_ms: i64,
    last_restore_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SupabaseStatusView {
    pub configured: bool,
    pub signed_in: bool,
    pub project_url: String,
    pub anon_key_hint: String,
    pub user_email: String,
    pub last_backup_at_ms: i64,
    pub last_restore_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupActionResult {
    pub status: SupabaseStatusView,
    pub message: String,
    pub items_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPayload {
    pub schema_version: u32,
    pub exported_at_ms: i64,
    pub preferences: UserPreferences,
    pub notes: Vec<NoteRecord>,
    pub timers: Vec<TimerRecord>,
    pub launcher_tiles: Vec<LauncherTileRecord>,
    pub shelf_items: Vec<ShelfItemRecord>,
    pub pinned_links: Vec<ClipboardRecord>,
}

#[derive(Deserialize)]
struct AuthTokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    user: Option<AuthUser>,
    error_description: Option<String>,
    msg: Option<String>,
}

#[derive(Deserialize)]
struct AuthUser {
    id: Option<String>,
    email: Option<String>,
}

#[derive(Deserialize)]
struct BackupRow {
    payload: BackupPayload,
}

fn to_status_view(cfg: &SupabaseConfigStored) -> SupabaseStatusView {
    SupabaseStatusView {
        configured: !cfg.project_url.trim().is_empty() && !cfg.anon_key_enc.trim().is_empty(),
        signed_in: !cfg.access_token_enc.trim().is_empty() && !cfg.user_id.trim().is_empty(),
        project_url: cfg.project_url.clone(),
        anon_key_hint: cfg.anon_key_hint.clone(),
        user_email: cfg.user_email.clone(),
        last_backup_at_ms: cfg.last_backup_at_ms,
        last_restore_at_ms: cfg.last_restore_at_ms,
    }
}

/// Validates a Supabase Project URL strictly to HTTPS with no credentials, query, or metadata host.
pub fn validate_supabase_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err("Supabase Project URL must be 1–256 characters.".to_string());
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '?' | '#')
    }) {
        return Err("Supabase Project URL contains invalid characters.".to_string());
    }
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return Err("Supabase Project URL must start with https://.".to_string());
    };
    if rest.is_empty() || rest.contains('@') || rest.contains('/') {
        return Err(
            "Use your root Supabase Project URL (e.g. https://xyz.supabase.co).".to_string(),
        );
    }
    let host = rest.split(':').next().unwrap_or("").to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host == "127.0.0.1"
        || host == "0.0.0.0"
        || host.starts_with("169.254.")
        || host.starts_with("[")
        || !host.contains('.')
    {
        return Err("Enter a valid public HTTPS Supabase project hostname.".to_string());
    }
    Ok(trimmed.to_string())
}

fn load_config(store: &SettingsStore) -> Result<SupabaseConfigStored, String> {
    match store.get_kv_raw(SUPABASE_CONFIG_KEY)? {
        Some(raw) => serde_json::from_str(&raw).map_err(|e| e.to_string()),
        None => Ok(SupabaseConfigStored::default()),
    }
}

fn save_config(store: &SettingsStore, cfg: &SupabaseConfigStored) -> Result<(), String> {
    let json = serde_json::to_string(cfg).map_err(|e| e.to_string())?;
    store.set_kv_raw(SUPABASE_CONFIG_KEY, &json)
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())
}

/// Builds a secret-free backup payload (strips AI API keys and excludes unpinned clipboard text).
pub fn build_backup_payload(store: &SettingsStore) -> Result<BackupPayload, String> {
    let mut prefs = store.get_preferences()?.redacted_for_ipc();
    prefs.ask_config.api_key = String::new();
    prefs.ask_config.api_key_configured = false;
    prefs.ask_config.api_key_hint = String::new();

    let notes = store.list_notes()?;
    let timers = store.list_timers()?;
    let launcher_tiles = store.list_launcher_tiles()?;
    let shelf_items = store.list_shelf_items()?;
    let pinned_links = store
        .list_clipboard_items(200)?
        .into_iter()
        .filter(|item| item.pinned && item.kind == "url")
        .collect();

    Ok(BackupPayload {
        schema_version: BACKUP_SCHEMA_VERSION,
        exported_at_ms: now_millis(),
        preferences: prefs,
        notes,
        timers,
        launcher_tiles,
        shelf_items,
        pinned_links,
    })
}

async fn refresh_session(
    store: &SettingsStore,
    cfg: &mut SupabaseConfigStored,
) -> Result<String, String> {
    let anon_key = unprotect_secret(&cfg.anon_key_enc)?;
    let refresh_token = unprotect_secret(&cfg.refresh_token_enc)?;
    if refresh_token.trim().is_empty() {
        return Err("Session expired. Please sign in to Supabase again.".to_string());
    }

    let url = format!("{}/auth/v1/token?grant_type=refresh_token", cfg.project_url);
    let resp = http_client()?
        .post(&url)
        .header("apikey", anon_key.trim())
        .json(&serde_json::json!({ "refresh_token": refresh_token.trim() }))
        .send()
        .await
        .map_err(|e| format!("Token refresh failed: {e}"))?;

    if !resp.status().is_success() {
        return Err("Supabase session expired. Please sign in again.".to_string());
    }
    let parsed: AuthTokenResponse = resp.json().await.map_err(|e| e.to_string())?;
    let access = parsed
        .access_token
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing access token from Supabase refresh response.".to_string())?;

    cfg.access_token_enc = protect_secret(&access)?;
    if let Some(next_refresh) = parsed.refresh_token.filter(|s| !s.trim().is_empty()) {
        cfg.refresh_token_enc = protect_secret(&next_refresh)?;
    }
    save_config(store, cfg)?;
    Ok(access)
}

#[tauri::command]
pub fn get_supabase_status(app: AppHandle) -> Result<SupabaseStatusView, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let cfg = load_config(&store)?;
    Ok(to_status_view(&cfg))
}

#[tauri::command]
pub fn save_supabase_config(
    app: AppHandle,
    project_url: String,
    anon_key: String,
) -> Result<SupabaseStatusView, String> {
    let clean_url = validate_supabase_url(&project_url)?;
    let store = app.state::<Arc<SettingsStore>>();
    let mut cfg = load_config(&store)?;

    let url_changed = !cfg.project_url.is_empty() && cfg.project_url != clean_url;
    cfg.project_url = clean_url;

    let clean_key = anon_key.trim();
    if !clean_key.is_empty() {
        if clean_key.len() > 1024 || clean_key.chars().any(|c| c.is_control()) {
            return Err("Invalid Supabase anon/publishable key format.".to_string());
        }
        cfg.anon_key_enc = protect_secret(clean_key)?;
        cfg.anon_key_hint = mask_secret(clean_key);
    }

    if url_changed {
        cfg.access_token_enc.clear();
        cfg.refresh_token_enc.clear();
        cfg.user_id.clear();
        cfg.user_email.clear();
    }

    save_config(&store, &cfg)?;
    Ok(to_status_view(&cfg))
}

async fn authenticate_supabase(
    app: AppHandle,
    email: String,
    password: String,
    is_signup: bool,
) -> Result<SupabaseStatusView, String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("supabase_auth", 8, 60)?;
    }

    let clean_email = email.trim().to_ascii_lowercase();
    if clean_email.len() < 5 || !clean_email.contains('@') || clean_email.len() > 180 {
        return Err("Enter a valid email address.".to_string());
    }
    if password.len() < 6 || password.len() > 256 {
        return Err("Password must be 6–256 characters.".to_string());
    }

    let (project_url, anon_key) = {
        let store = app.state::<Arc<SettingsStore>>();
        let cfg = load_config(&store)?;
        if cfg.project_url.is_empty() || cfg.anon_key_enc.is_empty() {
            return Err("Save your Supabase Project URL and Anon Key first.".to_string());
        }
        (cfg.project_url, unprotect_secret(&cfg.anon_key_enc)?)
    };

    let endpoint = if is_signup {
        format!("{project_url}/auth/v1/signup")
    } else {
        format!("{project_url}/auth/v1/token?grant_type=password")
    };

    let resp = http_client()?
        .post(&endpoint)
        .header("apikey", anon_key.trim())
        .json(&serde_json::json!({
            "email": clean_email,
            "password": password,
        }))
        .send()
        .await
        .map_err(|e| format!("Supabase auth request failed: {e}"))?;

    let status = resp.status();
    let parsed: AuthTokenResponse = resp
        .json()
        .await
        .map_err(|_| format!("Supabase auth returned HTTP {status}"))?;

    if !status.is_success() {
        let msg = parsed
            .error_description
            .or(parsed.msg)
            .unwrap_or_else(|| format!("Authentication failed (HTTP {status})."));
        return Err(msg);
    }

    let access_token = parsed
        .access_token
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            "Account created — confirm your email in Supabase, then click Sign In.".to_string()
        })?;
    let user = parsed
        .user
        .ok_or_else(|| "Supabase did not return user details.".to_string())?;
    let user_id = user
        .id
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Supabase did not return a user ID.".to_string())?;

    let store = app.state::<Arc<SettingsStore>>();
    let mut cfg = load_config(&store)?;
    cfg.access_token_enc = protect_secret(&access_token)?;
    cfg.refresh_token_enc = parsed
        .refresh_token
        .map(|rt| protect_secret(&rt).unwrap_or_default())
        .unwrap_or_default();
    cfg.user_id = user_id;
    cfg.user_email = user.email.unwrap_or(clean_email);
    save_config(&store, &cfg)?;
    Ok(to_status_view(&cfg))
}

#[tauri::command]
pub async fn supabase_sign_in(
    app: AppHandle,
    email: String,
    password: String,
) -> Result<SupabaseStatusView, String> {
    authenticate_supabase(app, email, password, false).await
}

#[tauri::command]
pub async fn supabase_sign_up(
    app: AppHandle,
    email: String,
    password: String,
) -> Result<SupabaseStatusView, String> {
    authenticate_supabase(app, email, password, true).await
}

#[tauri::command]
pub fn supabase_sign_out(app: AppHandle) -> Result<SupabaseStatusView, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let mut cfg = load_config(&store)?;
    cfg.access_token_enc.clear();
    cfg.refresh_token_enc.clear();
    cfg.user_id.clear();
    cfg.user_email.clear();
    save_config(&store, &cfg)?;
    Ok(to_status_view(&cfg))
}

#[tauri::command]
pub async fn supabase_backup_now(app: AppHandle) -> Result<BackupActionResult, String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("supabase_backup", 10, 60)?;
    }

    let (mut cfg, anon_key, mut access_token, payload) = {
        let store = app.state::<Arc<SettingsStore>>();
        let cfg = load_config(&store)?;
        if cfg.project_url.is_empty() || cfg.anon_key_enc.is_empty() {
            return Err("Configure your Supabase Project URL and Anon Key first.".to_string());
        }
        if cfg.access_token_enc.is_empty() || cfg.user_id.is_empty() {
            return Err("Sign in to Supabase before backing up.".to_string());
        }
        (
            cfg.clone(),
            unprotect_secret(&cfg.anon_key_enc)?,
            unprotect_secret(&cfg.access_token_enc)?,
            build_backup_payload(&store)?,
        )
    };

    let items_count = payload.notes.len()
        + payload.timers.len()
        + payload.launcher_tiles.len()
        + payload.shelf_items.len()
        + payload.pinned_links.len();

    let url = format!(
        "{}/rest/v1/aura_backups?on_conflict=user_id",
        cfg.project_url
    );
    let body = serde_json::json!({
        "user_id": cfg.user_id,
        "schema_version": BACKUP_SCHEMA_VERSION,
        "payload": payload,
    });

    let client = http_client()?;
    let mut resp = client
        .post(&url)
        .header("apikey", anon_key.trim())
        .bearer_auth(access_token.trim())
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Backup upload failed: {e}"))?;

    if resp.status().as_u16() == 401 {
        let store = app.state::<Arc<SettingsStore>>();
        access_token = refresh_session(&store, &mut cfg).await?;
        resp = client
            .post(&url)
            .header("apikey", anon_key.trim())
            .bearer_auth(access_token.trim())
            .header("Prefer", "resolution=merge-duplicates,return=minimal")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Backup upload retry failed: {e}"))?;
    }

    if !resp.status().is_success() {
        return Err(format!(
            "Supabase backup failed (HTTP {}). Make sure docs/supabase-schema.sql has been run.",
            resp.status()
        ));
    }

    let store = app.state::<Arc<SettingsStore>>();
    cfg.last_backup_at_ms = now_millis();
    save_config(&store, &cfg)?;

    Ok(BackupActionResult {
        status: to_status_view(&cfg),
        message: format!("Backed up preferences + {items_count} item(s) to Supabase."),
        items_count,
    })
}

#[tauri::command]
pub async fn supabase_restore_latest(app: AppHandle) -> Result<BackupActionResult, String> {
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("supabase_restore", 6, 60)?;
    }

    let (mut cfg, anon_key, mut access_token) = {
        let store = app.state::<Arc<SettingsStore>>();
        let cfg = load_config(&store)?;
        if cfg.access_token_enc.is_empty() || cfg.user_id.is_empty() {
            return Err("Sign in to Supabase before restoring.".to_string());
        }
        (
            cfg.clone(),
            unprotect_secret(&cfg.anon_key_enc)?,
            unprotect_secret(&cfg.access_token_enc)?,
        )
    };

    let url = format!(
        "{}/rest/v1/aura_backups?user_id=eq.{}&select=payload&limit=1",
        cfg.project_url, cfg.user_id
    );
    let client = http_client()?;
    let mut resp = client
        .get(&url)
        .header("apikey", anon_key.trim())
        .bearer_auth(access_token.trim())
        .send()
        .await
        .map_err(|e| format!("Backup restore request failed: {e}"))?;

    if resp.status().as_u16() == 401 {
        let store = app.state::<Arc<SettingsStore>>();
        access_token = refresh_session(&store, &mut cfg).await?;
        resp = client
            .get(&url)
            .header("apikey", anon_key.trim())
            .bearer_auth(access_token.trim())
            .send()
            .await
            .map_err(|e| format!("Backup restore retry failed: {e}"))?;
    }

    if !resp.status().is_success() {
        return Err(format!("Supabase restore failed (HTTP {}).", resp.status()));
    }

    let rows: Vec<BackupRow> = resp
        .json()
        .await
        .map_err(|e| format!("Invalid backup payload: {e}"))?;
    let Some(row) = rows.into_iter().next() else {
        return Err("No cloud backup found for this account yet.".to_string());
    };

    let payload = row.payload;
    if payload.schema_version != BACKUP_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported backup schema version {}.",
            payload.schema_version
        ));
    }

    let store = app.state::<Arc<SettingsStore>>();
    // Preserve local DPAPI-encrypted AI API key while restoring preferences
    let local_prefs = store.get_preferences().unwrap_or_default();
    let mut restored_prefs = payload.preferences;
    restored_prefs.ask_config.api_key = String::new();
    restored_prefs.ask_config.api_key_configured =
        !local_prefs.ask_config.api_key.trim().is_empty();
    store.save_preferences(&restored_prefs)?;

    for note in &payload.notes {
        store.upsert_note(note)?;
    }
    for timer in &payload.timers {
        let mut safe_timer = timer.clone();
        if safe_timer.status == TimerStatus::Running {
            safe_timer.status = TimerStatus::Paused;
        }
        store.upsert_timer(&safe_timer)?;
    }
    for tile in &payload.launcher_tiles {
        store.upsert_launcher_tile(tile)?;
    }
    for item in &payload.shelf_items {
        store.upsert_shelf_item(item)?;
    }
    for link in &payload.pinned_links {
        if crate::launcher::validate_external_http_url(&link.content).is_ok() {
            let mut safe_link = link.clone();
            safe_link.kind = "url".to_string();
            safe_link.pinned = true;
            store.upsert_clipboard_item(&safe_link)?;
        }
    }

    // Refresh in-memory timer state
    if let Ok(all_timers) = store.list_timers() {
        let timer_state = app.state::<TimerServiceState>();
        if let Ok(mut guard) = timer_state.timers.lock() {
            *guard = all_timers.clone();
        }
        let _ = app.emit("timer://updated", &all_timers);
    }

    let safe_prefs = store.get_preferences()?.redacted_for_ipc();
    let _ = app.emit("preferences://updated", &safe_prefs);
    if let Ok(notes) = store.list_notes() {
        let _ = app.emit("notes://updated", &notes);
    }
    if let Ok(tiles) = store.list_launcher_tiles() {
        let views: Vec<_> = tiles.iter().map(build_tile_view).collect();
        let _ = app.emit("launcher://updated", &views);
    }
    if let Ok(items) = store.list_shelf_items() {
        let views: Vec<_> = items.iter().map(build_shelf_view).collect();
        let _ = app.emit("shelf://updated", &views);
    }
    if let Ok(clips) = store.list_clipboard_items(60) {
        let _ = app.emit("clipboard://updated", &clips);
    }
    if let Ok(water) = crate::water::get_water_status(app.clone()) {
        let _ = app.emit("water://updated", &water);
    }

    cfg.last_restore_at_ms = now_millis();
    save_config(&store, &cfg)?;

    let items_count = payload.notes.len()
        + payload.timers.len()
        + payload.launcher_tiles.len()
        + payload.shelf_items.len()
        + payload.pinned_links.len();

    Ok(BackupActionResult {
        status: to_status_view(&cfg),
        message: format!("Restored preferences + {items_count} item(s) from Supabase."),
        items_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_supabase_url_enforces_https_root() {
        assert_eq!(
            validate_supabase_url("https://demo.supabase.co/").unwrap(),
            "https://demo.supabase.co"
        );
        assert!(validate_supabase_url("http://demo.supabase.co").is_err());
        assert!(validate_supabase_url("https://169.254.169.254").is_err());
        assert!(validate_supabase_url("https://demo.supabase.co/rest/v1").is_err());
        assert!(validate_supabase_url("https://user:pass@demo.supabase.co").is_err());
    }

    #[test]
    fn test_backup_payload_strips_secrets_and_unpinned_clipboard() {
        let store = SettingsStore::open_in_memory().unwrap();
        let mut prefs = UserPreferences::default();
        prefs.ask_config.api_key = "sk-never-backup-9999".to_string();
        store.save_preferences(&prefs).unwrap();

        store
            .upsert_clipboard_item(&ClipboardRecord {
                id: "c1".to_string(),
                kind: "text".to_string(),
                content: "secret-otp-123456".to_string(),
                preview: "secret-otp-123456".to_string(),
                pinned: false,
                created_at: 100,
            })
            .unwrap();
        store
            .upsert_clipboard_item(&ClipboardRecord {
                id: "c2".to_string(),
                kind: "url".to_string(),
                content: "https://github.com".to_string(),
                preview: "https://github.com".to_string(),
                pinned: true,
                created_at: 101,
            })
            .unwrap();

        let payload = build_backup_payload(&store).unwrap();
        assert!(payload.preferences.ask_config.api_key.is_empty());
        assert!(!payload.preferences.ask_config.api_key_configured);
        assert_eq!(payload.pinned_links.len(), 1);
        assert_eq!(payload.pinned_links[0].content, "https://github.com");
    }

    #[test]
    fn test_status_view_never_exposes_tokens() {
        let cfg = SupabaseConfigStored {
            project_url: "https://demo.supabase.co".to_string(),
            anon_key_enc: "dpapi:v1:abc".to_string(),
            anon_key_hint: "••••1234".to_string(),
            access_token_enc: "dpapi:v1:xyz".to_string(),
            refresh_token_enc: "dpapi:v1:ref".to_string(),
            user_id: "uid-1".to_string(),
            user_email: "me@example.com".to_string(),
            last_backup_at_ms: 42,
            last_restore_at_ms: 0,
        };
        let view = to_status_view(&cfg);
        assert!(view.configured);
        assert!(view.signed_in);
        assert_eq!(view.anon_key_hint, "••••1234");
    }
}
