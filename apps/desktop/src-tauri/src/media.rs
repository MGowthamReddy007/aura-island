use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

use crate::permission_broker::execute_brokered;
use crate::rate_limiter::RateLimiter;
use crate::settings_store::SettingsStore;

const WINRT_TO_UNIX_EPOCH_100NS: i64 = 116_444_736_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStatus {
    Playing,
    Paused,
    Stopped,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
}

impl MediaCommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PlayPause => "play_pause",
            Self::Next => "next",
            Self::Previous => "previous",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub thumbnail_data_url: Option<String>,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            has_session: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source_app: String::new(),
            status: PlaybackStatus::None,
            position_ms: 0,
            duration_ms: 0,
            thumbnail_data_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub found: bool,
    pub synced: Vec<LyricLine>,
    pub plain: Option<String>,
}

/// Parses `[mm:ss.xx]` LRC timestamps into sorted lyric lines.
pub fn parse_lrc_lines(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close_idx) = trimmed.find(']') else {
            continue;
        };
        let tag = &trimmed[1..close_idx];
        let text = trimmed[close_idx + 1..].trim();
        let Some((min_str, sec_str)) = tag.split_once(':') else {
            continue;
        };
        let Ok(mins) = min_str.trim().parse::<u64>() else {
            continue;
        };
        let Ok(secs) = sec_str.trim().parse::<f64>() else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let time_ms = mins * 60_000 + (secs * 1000.0).round() as u64;
        lines.push(LyricLine {
            time_ms,
            text: text.to_string(),
        });
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

pub struct MediaServiceState {
    pub subscribers: Arc<AtomicUsize>,
    pub worker_running: Arc<AtomicBool>,
    pub last_snapshot: Arc<Mutex<MediaSnapshot>>,
}

impl Default for MediaServiceState {
    fn default() -> Self {
        Self {
            subscribers: Arc::new(AtomicUsize::new(0)),
            worker_running: Arc::new(AtomicBool::new(false)),
            last_snapshot: Arc::new(Mutex::new(MediaSnapshot::default())),
        }
    }
}

/// Normalizes a Windows AUMID or executable string into a clean app name.
pub fn format_source_app(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let after_bang = trimmed.rsplit('!').next().unwrap_or(trimmed);
    let stem = after_bang.strip_suffix(".exe").unwrap_or(after_bang);
    let base = stem.rsplit('.').next().unwrap_or(stem);
    if base.is_empty() {
        trimmed.to_string()
    } else {
        base.to_string()
    }
}

/// Returns current UTC time in Windows FILETIME / WinRT DateTime 100ns units.
pub fn now_winrt_100ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_nanos() / 100) as i64 + WINRT_TO_UNIX_EPOCH_100NS)
        .unwrap_or(WINRT_TO_UNIX_EPOCH_100NS)
}

/// Extrapolates real playback position from Windows SMTC snapshot + LastUpdatedTime.
pub fn compute_effective_timeline_ms(
    raw_pos_100ns: i64,
    start_100ns: i64,
    end_100ns: i64,
    last_updated_100ns: i64,
    now_100ns: i64,
    is_playing: bool,
) -> (u64, u64) {
    let duration_100ns = (end_100ns - start_100ns).max(0);
    let elapsed_100ns = if is_playing && last_updated_100ns > 0 {
        (now_100ns - last_updated_100ns).max(0)
    } else {
        0
    };

    let current_offset_100ns = (raw_pos_100ns - start_100ns + elapsed_100ns).max(0);
    let duration_ms = (duration_100ns / 10_000) as u64;
    let raw_pos_ms = (current_offset_100ns / 10_000) as u64;
    let position_ms = if duration_ms > 0 {
        raw_pos_ms.min(duration_ms)
    } else {
        raw_pos_ms
    };

    (position_ms, duration_ms)
}

/// Computes a clamped WinRT playback position (100ns ticks) for seeking by offset or target.
pub fn compute_seek_target_100ns(
    current_pos_ms: u64,
    duration_ms: u64,
    start_100ns: i64,
    delta_ms: Option<i64>,
    target_ms: Option<u64>,
) -> i64 {
    let desired_ms = if let Some(target) = target_ms {
        target as i64
    } else if let Some(delta) = delta_ms {
        (current_pos_ms as i64).saturating_add(delta)
    } else {
        current_pos_ms as i64
    };

    let clamped_ms = if duration_ms > 0 {
        desired_ms.clamp(0, duration_ms as i64)
    } else {
        desired_ms.max(0)
    };

    start_100ns.saturating_add(clamped_ms.saturating_mul(10_000))
}

#[cfg(target_os = "windows")]
mod win_media {
    use super::*;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    pub struct ComGuard {
        should_uninit: bool,
    }

    impl ComGuard {
        pub fn enter() -> Self {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // Only uninitialize if CoInitializeEx succeeded (S_OK or S_FALSE);
            // RPC_E_CHANGED_MODE means this thread already owns another apartment.
            Self {
                should_uninit: hr.is_ok(),
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    fn run_in_mta<T, F>(f: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, String> + Send + 'static,
    {
        std::thread::spawn(move || {
            let _com = ComGuard::enter();
            f()
        })
        .join()
        .map_err(|_| "Media worker thread panicked".to_string())?
    }

    pub fn request_manager() -> Result<GlobalSystemMediaTransportControlsSessionManager, String> {
        GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())
    }

    fn active_session(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
    ) -> Option<GlobalSystemMediaTransportControlsSession> {
        let current = manager.GetCurrentSession().ok();
        let current_is_playing = current.as_ref().is_some_and(|s| {
            matches!(
                s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()),
                Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            )
        });
        if current_is_playing {
            return current;
        }

        if let Ok(sessions) = manager.GetSessions() {
            if let Ok(count) = sessions.Size() {
                for i in 0..count {
                    if let Ok(s) = sessions.GetAt(i) {
                        if matches!(
                            s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()),
                            Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                        ) {
                            return Some(s);
                        }
                    }
                }
                if current.is_none() && count > 0 {
                    return sessions.GetAt(0).ok();
                }
            }
        }
        current
    }

    fn read_thumbnail_data_url(
        props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
    ) -> Option<String> {
        use base64::Engine as _;
        use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};

        let thumb_ref = props.Thumbnail().ok()?;
        let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()?.min(512_000) as u32;
        if size == 0 {
            return None;
        }
        let buf = Buffer::Create(size).ok()?;
        let filled = stream
            .ReadAsync(&buf, size, InputStreamOptions::ReadAhead)
            .ok()?
            .get()
            .ok()?;
        let len = filled.Length().ok()? as usize;
        if len == 0 {
            return None;
        }
        let reader = DataReader::FromBuffer(&filled).ok()?;
        let mut bytes = vec![0u8; len];
        reader.ReadBytes(&mut bytes).ok()?;

        let mime = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "image/jpeg"
        } else {
            "image/png"
        };
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Some(format!("data:{mime};base64,{encoded}"))
    }

    pub fn read_from_manager(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
        cached_thumb: Option<(&str, Option<&str>)>,
    ) -> Result<MediaSnapshot, String> {
        let Some(session) = active_session(manager) else {
            return Ok(MediaSnapshot::default());
        };

        let source_app = session
            .SourceAppUserModelId()
            .map(|s| format_source_app(&s.to_string_lossy()))
            .unwrap_or_default();

        let status = match session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
        {
            Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) => {
                PlaybackStatus::Playing
            }
            Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused) => {
                PlaybackStatus::Paused
            }
            Ok(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped) => {
                PlaybackStatus::Stopped
            }
            _ => PlaybackStatus::None,
        };

        let props = session
            .TryGetMediaPropertiesAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;

        let title = props
            .Title()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let artist = props
            .Artist()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();

        let track_key = format!("{title}|{artist}");
        let thumbnail_data_url = match cached_thumb {
            Some((prev_key, prev_thumb)) if prev_key == track_key => prev_thumb.map(str::to_string),
            _ => read_thumbnail_data_url(&props),
        };

        let (position_ms, duration_ms) = match session.GetTimelineProperties() {
            Ok(tl) => {
                let raw_pos = tl.Position().map(|d| d.Duration).unwrap_or(0);
                let start = tl.StartTime().map(|d| d.Duration).unwrap_or(0);
                let end = tl.EndTime().map(|d| d.Duration).unwrap_or(0);
                let last_updated = tl.LastUpdatedTime().map(|dt| dt.UniversalTime).unwrap_or(0);
                compute_effective_timeline_ms(
                    raw_pos,
                    start,
                    end,
                    last_updated,
                    now_winrt_100ns(),
                    status == PlaybackStatus::Playing,
                )
            }
            Err(_) => (0, 0),
        };

        Ok(MediaSnapshot {
            has_session: !title.is_empty() || status != PlaybackStatus::None,
            title,
            artist,
            album,
            source_app,
            status,
            position_ms,
            duration_ms,
            thumbnail_data_url,
        })
    }

    pub fn read_current_media() -> Result<MediaSnapshot, String> {
        run_in_mta(|| {
            let manager = request_manager()?;
            read_from_manager(&manager, None)
        })
    }

    pub fn send_media_command(cmd: MediaCommand) -> Result<(), String> {
        run_in_mta(move || {
            let manager = request_manager()?;
            let session =
                active_session(&manager).ok_or_else(|| "No active media session".to_string())?;

            let playback_info = session.GetPlaybackInfo().ok();
            let current_status = playback_info
                .as_ref()
                .and_then(|info| info.PlaybackStatus().ok());
            let controls = playback_info.as_ref().and_then(|info| info.Controls().ok());

            let ok = match cmd {
                MediaCommand::PlayPause => {
                    let is_playing = matches!(
                        current_status,
                        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    );
                    let direct_ok = if is_playing {
                        session
                            .TryPauseAsync()
                            .ok()
                            .and_then(|op| op.get().ok())
                            .unwrap_or(false)
                    } else {
                        session
                            .TryPlayAsync()
                            .ok()
                            .and_then(|op| op.get().ok())
                            .unwrap_or(false)
                    };

                    if direct_ok {
                        true
                    } else {
                        session
                            .TryTogglePlayPauseAsync()
                            .map_err(|e| e.to_string())?
                            .get()
                            .map_err(|e| e.to_string())?
                    }
                }
                MediaCommand::Next => {
                    if let Some(ctrl) = &controls {
                        if ctrl.IsNextEnabled().ok() == Some(false) {
                            return Err("This player does not support Next track".to_string());
                        }
                    }
                    session
                        .TrySkipNextAsync()
                        .map_err(|e| e.to_string())?
                        .get()
                        .map_err(|e| e.to_string())?
                }
                MediaCommand::Previous => {
                    if let Some(ctrl) = &controls {
                        if ctrl.IsPreviousEnabled().ok() == Some(false) {
                            return Err("This player does not support Previous track".to_string());
                        }
                    }
                    session
                        .TrySkipPreviousAsync()
                        .map_err(|e| e.to_string())?
                        .get()
                        .map_err(|e| e.to_string())?
                }
            };

            if ok {
                Ok(())
            } else {
                Err("Player rejected media command".to_string())
            }
        })
    }

    pub fn seek_media(delta_ms: Option<i64>, target_ms: Option<u64>) -> Result<(), String> {
        run_in_mta(move || {
            let manager = request_manager()?;
            let session =
                active_session(&manager).ok_or_else(|| "No active media session".to_string())?;

            let playback_info = session.GetPlaybackInfo().ok();
            let is_playing = matches!(
                playback_info
                    .as_ref()
                    .and_then(|info| info.PlaybackStatus().ok()),
                Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            );
            let controls = playback_info.as_ref().and_then(|info| info.Controls().ok());
            if let Some(ctrl) = &controls {
                if ctrl.IsPlaybackPositionEnabled().ok() == Some(false) {
                    return Err("This player does not support seeking".to_string());
                }
            }

            let tl = session
                .GetTimelineProperties()
                .map_err(|_| "Player timeline is unavailable".to_string())?;
            let raw_pos = tl.Position().map(|d| d.Duration).unwrap_or(0);
            let start = tl.StartTime().map(|d| d.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|d| d.Duration).unwrap_or(0);
            let last_updated = tl.LastUpdatedTime().map(|dt| dt.UniversalTime).unwrap_or(0);

            let (current_pos_ms, duration_ms) = compute_effective_timeline_ms(
                raw_pos,
                start,
                end,
                last_updated,
                now_winrt_100ns(),
                is_playing,
            );
            let requested_100ns =
                compute_seek_target_100ns(current_pos_ms, duration_ms, start, delta_ms, target_ms);

            let ok = session
                .TryChangePlaybackPositionAsync(requested_100ns)
                .map_err(|e| e.to_string())?
                .get()
                .map_err(|e| e.to_string())?;

            if ok {
                Ok(())
            } else {
                Err("Player rejected seek request".to_string())
            }
        })
    }
}

#[cfg(not(target_os = "windows"))]
mod win_media {
    use super::*;
    pub fn read_current_media() -> Result<MediaSnapshot, String> {
        Ok(MediaSnapshot::default())
    }
    pub fn send_media_command(_cmd: MediaCommand) -> Result<(), String> {
        Err("System media controls are only available on Windows".to_string())
    }
    pub fn seek_media(_delta_ms: Option<i64>, _target_ms: Option<u64>) -> Result<(), String> {
        Err("System media controls are only available on Windows".to_string())
    }
}

fn spawn_media_poller(app: AppHandle, state: &MediaServiceState) {
    if state
        .worker_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let subscribers = Arc::clone(&state.subscribers);
    let worker_running = Arc::clone(&state.worker_running);
    let last_snapshot = Arc::clone(&state.last_snapshot);

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let _com = win_media::ComGuard::enter();
        #[cfg(target_os = "windows")]
        let cached_manager = win_media::request_manager().ok();

        let mut prev_track_key = String::new();
        let mut prev_thumb: Option<String> = None;

        while subscribers.load(Ordering::SeqCst) > 0 {
            #[cfg(target_os = "windows")]
            let read_res = match &cached_manager {
                Some(mgr) => win_media::read_from_manager(
                    mgr,
                    Some((&prev_track_key, prev_thumb.as_deref())),
                ),
                None => win_media::read_current_media(),
            };
            #[cfg(not(target_os = "windows"))]
            let read_res = win_media::read_current_media();

            if let Ok(snapshot) = read_res {
                prev_track_key = format!("{}|{}", snapshot.title, snapshot.artist);
                prev_thumb = snapshot.thumbnail_data_url.clone();

                let changed = if let Ok(mut guard) = last_snapshot.lock() {
                    if *guard != snapshot {
                        *guard = snapshot.clone();
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };

                if changed {
                    let _ = app.emit("media://updated", &snapshot);
                }
            }

            std::thread::sleep(Duration::from_millis(500));
        }

        worker_running.store(false, Ordering::SeqCst);
    });
}

#[tauri::command]
pub fn subscribe_media(app: AppHandle) -> Result<MediaSnapshot, String> {
    let media_state = app.state::<MediaServiceState>();
    media_state.subscribers.fetch_add(1, Ordering::SeqCst);
    let snapshot = win_media::read_current_media().unwrap_or_default();
    if let Ok(mut guard) = media_state.last_snapshot.lock() {
        *guard = snapshot.clone();
    }
    spawn_media_poller(app.clone(), &media_state);
    Ok(snapshot)
}

#[tauri::command]
pub fn unsubscribe_media(app: AppHandle) {
    let media_state = app.state::<MediaServiceState>();
    let _ = media_state
        .subscribers
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |curr| {
            Some(curr.saturating_sub(1))
        });
}

#[tauri::command]
pub fn media_control(app: AppHandle, command: MediaCommand) -> Result<MediaSnapshot, String> {
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(&store, "media:control", command.as_str(), true, || {
        win_media::send_media_command(command)
    })?;

    std::thread::sleep(Duration::from_millis(50));
    let snapshot = win_media::read_current_media().unwrap_or_default();
    let media_state = app.state::<MediaServiceState>();
    if let Ok(mut guard) = media_state.last_snapshot.lock() {
        *guard = snapshot.clone();
    }
    let _ = app.emit("media://updated", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub fn media_seek(
    app: AppHandle,
    delta_ms: Option<i64>,
    target_ms: Option<u64>,
) -> Result<MediaSnapshot, String> {
    let store = app.state::<Arc<SettingsStore>>();
    execute_brokered(&store, "media:control", "seek", true, || {
        win_media::seek_media(delta_ms, target_ms)
    })?;

    std::thread::sleep(Duration::from_millis(50));
    let snapshot = win_media::read_current_media().unwrap_or_default();
    let media_state = app.state::<MediaServiceState>();
    if let Ok(mut guard) = media_state.last_snapshot.lock() {
        *guard = snapshot.clone();
    }
    let _ = app.emit("media://updated", &snapshot);
    Ok(snapshot)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibItem {
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

#[tauri::command]
pub async fn fetch_lyrics(
    app: AppHandle,
    title: String,
    artist: String,
) -> Result<LyricsResult, String> {
    let clean_title: String = title
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    if clean_title.is_empty() {
        return Ok(LyricsResult {
            found: false,
            synced: Vec::new(),
            plain: None,
        });
    }
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("fetch_lyrics", 20, 60)?;
    }

    let clean_artist: String = artist
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();

    let client = reqwest::Client::builder()
        .user_agent("AuraIsland/0.1.0 (https://github.com/aura-island)")
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| e.to_string())?;

    let q = if clean_artist.is_empty() {
        clean_title
    } else {
        format!("{clean_title} {clean_artist}")
    };

    let resp = client
        .get("https://lrclib.net/api/search")
        .query(&[("q", q)])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(LyricsResult {
            found: false,
            synced: Vec::new(),
            plain: None,
        });
    }

    let items: Vec<LrcLibItem> = resp.json().await.unwrap_or_default();
    let best = items
        .into_iter()
        .find(|i| i.synced_lyrics.is_some() || i.plain_lyrics.is_some());

    if let Some(item) = best {
        let synced = item
            .synced_lyrics
            .as_deref()
            .map(parse_lrc_lines)
            .unwrap_or_default();
        let plain = item.plain_lyrics.filter(|s| !s.trim().is_empty());
        let found = !synced.is_empty() || plain.is_some();
        Ok(LyricsResult {
            found,
            synced,
            plain,
        })
    } else {
        Ok(LyricsResult {
            found: false,
            synced: Vec::new(),
            plain: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_source_app_strips_aumid_and_exe() {
        assert_eq!(format_source_app("Spotify.exe"), "Spotify");
        assert_eq!(
            format_source_app("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "ZuneMusic"
        );
        assert_eq!(format_source_app("  chrome.exe "), "chrome");
        assert_eq!(format_source_app(""), "");
    }

    #[test]
    fn test_timeline_extrapolates_while_playing_and_freezes_when_paused() {
        let sec = 10_000_000_i64;
        let last_updated = 1_000 * sec;
        let now = 1_012 * sec; // 12 seconds later

        // Playing: 30s raw + 12s elapsed = 42s (42000 ms) out of 180s
        let (pos, dur) =
            compute_effective_timeline_ms(30 * sec, 0, 180 * sec, last_updated, now, true);
        assert_eq!(pos, 42_000);
        assert_eq!(dur, 180_000);

        // Paused: stays at 30s (30000 ms)
        let (paused_pos, _) =
            compute_effective_timeline_ms(30 * sec, 0, 180 * sec, last_updated, now, false);
        assert_eq!(paused_pos, 30_000);

        // Clamped to duration if elapsed exceeds end
        let (clamped_pos, _) =
            compute_effective_timeline_ms(175 * sec, 0, 180 * sec, last_updated, now, true);
        assert_eq!(clamped_pos, 180_000);
    }

    #[test]
    fn test_compute_seek_target_clamps_offsets_and_absolute_positions() {
        let sec = 10_000_000_i64;
        // +10s from 30s -> 40s
        assert_eq!(
            compute_seek_target_100ns(30_000, 180_000, 0, Some(10_000), None),
            40 * sec
        );
        // -10s from 4s -> clamped to 0s
        assert_eq!(
            compute_seek_target_100ns(4_000, 180_000, 0, Some(-10_000), None),
            0
        );
        // +10s near end -> clamped to 180s
        assert_eq!(
            compute_seek_target_100ns(175_000, 180_000, 0, Some(10_000), None),
            180 * sec
        );
        // Absolute seek respects non-zero StartTime
        assert_eq!(
            compute_seek_target_100ns(0, 180_000, 5 * sec, None, Some(20_000)),
            25 * sec
        );
    }

    #[test]
    fn test_parse_lrc_lines_parses_timestamps_and_sorts() {
        let lrc = "[00:13.50] First line\n[00:05.00] Intro line\n[invalid] skip";
        let parsed = parse_lrc_lines(lrc);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].time_ms, 5_000);
        assert_eq!(parsed[0].text, "Intro line");
        assert_eq!(parsed[1].time_ms, 13_500);
    }
}
