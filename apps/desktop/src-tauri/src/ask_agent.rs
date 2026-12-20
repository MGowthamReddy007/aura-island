use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::permission_broker::execute_brokered;
use crate::rate_limiter::RateLimiter;
use crate::screen_time::get_screen_time_today;
use crate::secrets::unprotect_secret;
use crate::settings_store::{now_millis, SettingsStore, UserPreferences};
use crate::water::{current_date_key, get_water_status};
use crate::window_manager::{set_active_tab, IslandTab};

const MAX_PROMPT_CHARS: usize = 8_000;

fn extract_host_lowercase(url_without_scheme: &str) -> String {
    let authority = url_without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or("").to_ascii_lowercase()
    } else {
        authority
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    }
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

/// Validates AI endpoints to prevent SSRF to metadata IPs, non-HTTP schemes, and cleartext key leaks.
pub fn validate_ai_endpoint(provider: &str, endpoint: &str) -> Result<(), String> {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return Err("AI endpoint URL must be 1–512 characters.".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>'))
    {
        return Err("AI endpoint URL contains invalid characters.".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    let (is_https, rest) = if let Some(r) = lower.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = lower.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(
            "AI endpoint must use https:// (or http://localhost for local models).".to_string(),
        );
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("AI endpoint URL authority is invalid.".to_string());
    }

    let host = extract_host_lowercase(rest);
    if host.is_empty()
        || host.starts_with("169.254.")
        || host == "0.0.0.0"
        || host == "::"
        || host.starts_with("fe80:")
    {
        return Err("AI endpoint host is blocked for security reasons.".to_string());
    }

    if !is_https && !is_loopback_host(&host) {
        let kind = if provider == "ollama" {
            "Ollama"
        } else {
            "OpenAI-compatible"
        };
        return Err(format!(
            "{kind} remote endpoints must use HTTPS (http:// is allowed only for localhost)."
        ));
    }

    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AskReply {
    pub reply: String,
    pub action_taken: Option<String>,
    pub provider_used: String,
}

/// Built-in deterministic local agent router for Aura Island commands.
pub fn try_local_agent_intent(app: &AppHandle, prompt: &str) -> Option<AskReply> {
    let lower = prompt.trim().to_lowercase();
    if lower.is_empty() {
        return Some(AskReply {
            reply: "Ask me to check system health, log water, start a timer, show screen time, or open any tool.".to_string(),
            action_taken: None,
            provider_used: "local_agent".to_string(),
        });
    }

    if lower.contains("water") || lower.contains("hydrat") || lower.contains("drink") {
        let store = app.state::<Arc<SettingsStore>>();
        let amount = 250;
        let _ = store.add_water_entry(&current_date_key(), amount);
        if let Ok(status) = get_water_status(app.clone()) {
            let _ = app.emit("water://updated", &status);
            return Some(AskReply {
                reply: format!(
                    "Logged {amount} ml of water. Today's total: {} / {} ml. {}",
                    status.total_ml, status.goal_ml, status.instruction
                ),
                action_taken: Some("water:log".to_string()),
                provider_used: "local_agent".to_string(),
            });
        }
    }

    if lower.contains("screen time") || lower.contains("usage") {
        if let Ok(st) = get_screen_time_today(app.clone()) {
            let mins = st.total_seconds / 60;
            let top = st
                .apps
                .first()
                .map(|a| format!("{} ({}m)", a.app_name, a.seconds / 60))
                .unwrap_or_else(|| "none yet".to_string());
            return Some(AskReply {
                reply: format!(
                    "Today's tracked screen time is {mins} min across {} app(s). Top app: {top}.",
                    st.apps.len()
                ),
                action_taken: Some("screen_time:read".to_string()),
                provider_used: "local_agent".to_string(),
            });
        }
    }

    if lower.contains("timer") || lower.contains("remind") {
        let is_reminder = lower.contains("remind");
        let mins = lower
            .split_whitespace()
            .find_map(|w| w.trim_end_matches('m').parse::<u32>().ok())
            .unwrap_or(5)
            .clamp(1, 180);
        let label = if is_reminder {
            format!("{mins}m Agent Reminder")
        } else {
            format!("{mins}m Agent Timer")
        };
        if crate::timer::create_timer(
            app.clone(),
            label,
            mins * 60,
            Some(true),
            Some(if is_reminder { "reminder" } else { "timer" }.to_string()),
            Some(false),
        )
        .is_ok()
        {
            return Some(AskReply {
                reply: format!(
                    "Started a {mins}-minute {} and pinned it to your live pill.",
                    if is_reminder {
                        "reminder session"
                    } else {
                        "timer"
                    }
                ),
                action_taken: Some(format!(
                    "{}:create:{mins}m",
                    if is_reminder { "reminder" } else { "timer" }
                )),
                provider_used: "local_agent".to_string(),
            });
        }
    }

    if lower.contains("open ") {
        let target = if lower.contains("system") {
            Some((IslandTab::System, "System"))
        } else if lower.contains("clipboard") || lower.contains("link") {
            Some((IslandTab::Clipboard, "Clipboard"))
        } else if lower.contains("setting") || lower.contains("theme") {
            Some((IslandTab::Settings, "Settings"))
        } else if lower.contains("music") {
            Some((IslandTab::Music, "Music"))
        } else if lower.contains("note") {
            Some((IslandTab::Notes, "Notes"))
        } else if lower.contains("ai") || lower.contains("coding") {
            Some((IslandTab::AiCoding, "AI Coding"))
        } else {
            None
        };

        if let Some((tab, label)) = target {
            let _ = set_active_tab(app.clone(), tab);
            return Some(AskReply {
                reply: format!("Switched to {label}."),
                action_taken: Some(format!("tab:{label}")),
                provider_used: "local_agent".to_string(),
            });
        }
    }

    None
}

#[derive(Deserialize)]
struct OllamaResponse {
    message: Option<OllamaMessage>,
}
#[derive(Deserialize)]
struct OllamaMessage {
    content: String,
}

#[derive(Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
}
#[derive(Deserialize)]
struct OpenAiChoice {
    message: OpenAiMessage,
}
#[derive(Deserialize)]
struct OpenAiMessage {
    content: String,
}

#[tauri::command]
pub fn set_ask_api_key(app: AppHandle, api_key: String) -> Result<UserPreferences, String> {
    let clean = api_key.trim().to_string();
    if clean.len() > 512 || clean.chars().any(|c| c.is_control()) {
        return Err("Invalid API key format.".to_string());
    }
    let store = app.state::<Arc<SettingsStore>>();
    let mut prefs = store.get_preferences()?;
    prefs.ask_config.api_key = clean.clone();
    prefs.ask_config.api_key_configured = !clean.is_empty();
    store.save_preferences(&prefs)?;
    let safe_prefs = store.get_preferences()?.redacted_for_ipc();
    let _ = app.emit("preferences://updated", &safe_prefs);
    Ok(safe_prefs)
}

#[tauri::command]
pub fn clear_ask_api_key(app: AppHandle) -> Result<UserPreferences, String> {
    let store = app.state::<Arc<SettingsStore>>();
    let mut prefs = store.get_preferences()?;
    prefs.ask_config.api_key = String::new();
    prefs.ask_config.api_key_configured = false;
    prefs.ask_config.api_key_hint = String::new();
    store.save_preferences(&prefs)?;
    let safe_prefs = store.get_preferences()?.redacted_for_ipc();
    let _ = app.emit("preferences://updated", &safe_prefs);
    Ok(safe_prefs)
}

#[tauri::command]
pub async fn ask_assistant(
    app: AppHandle,
    prompt: String,
    confirmed_external: Option<bool>,
) -> Result<AskReply, String> {
    let trimmed = prompt.trim().to_string();
    if trimmed.chars().count() > MAX_PROMPT_CHARS {
        return Err(format!(
            "Prompt exceeds {MAX_PROMPT_CHARS} character limit."
        ));
    }
    {
        let limiter = app.state::<RateLimiter>();
        limiter.check_and_record("ask_assistant", 12, 60)?;
    }

    if let Some(local_reply) = try_local_agent_intent(&app, &trimmed) {
        return Ok(local_reply);
    }

    let ask_cfg = {
        let store = app.state::<Arc<SettingsStore>>();
        store
            .get_preferences()
            .map(|p| p.ask_config)
            .unwrap_or_default()
    };

    if ask_cfg.provider == "local_agent" {
        return Ok(AskReply {
            reply: "I didn't match a built-in island command. Try: \"log water\", \"start 10m timer\", \"show screen time\", \"open clipboard\", or switch provider to Ollama / OpenAI-compatible in Ask settings.".to_string(),
            action_taken: None,
            provider_used: "local_agent".to_string(),
        });
    }

    validate_ai_endpoint(&ask_cfg.provider, &ask_cfg.endpoint)?;

    {
        let store = app.state::<Arc<SettingsStore>>();
        execute_brokered(
            &store,
            "mcp:call",
            &format!("{}:{}", ask_cfg.provider, ask_cfg.model),
            confirmed_external.unwrap_or(false),
            || Ok(()),
        )?;
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;

    if ask_cfg.provider == "ollama" {
        let body = serde_json::json!({
            "model": ask_cfg.model,
            "stream": false,
            "messages": [
                { "role": "system", "content": "You are Aura Island's concise Windows desktop assistant." },
                { "role": "user", "content": trimmed }
            ]
        });
        let resp = client
            .post(&ask_cfg.endpoint)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Ollama request failed: {e}"))?;
        let parsed: OllamaResponse = resp.json().await.map_err(|e| e.to_string())?;
        let content = parsed
            .message
            .map(|m| m.content)
            .unwrap_or_else(|| "Empty reply from Ollama.".to_string());
        return Ok(AskReply {
            reply: content,
            action_taken: Some(format!("llm:ollama:{}", now_millis())),
            provider_used: "ollama".to_string(),
        });
    }

    // OpenAI-compatible endpoint
    let decrypted_key = unprotect_secret(&ask_cfg.api_key)?;
    let mut req = client.post(&ask_cfg.endpoint).json(&serde_json::json!({
        "model": ask_cfg.model,
        "messages": [
            { "role": "system", "content": "You are Aura Island's concise Windows desktop assistant." },
            { "role": "user", "content": trimmed }
        ]
    }));
    if !decrypted_key.trim().is_empty() {
        req = req.bearer_auth(decrypted_key.trim());
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("AI request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("AI endpoint returned HTTP {}", resp.status()));
    }
    let parsed: OpenAiResponse = resp.json().await.map_err(|e| e.to_string())?;
    let content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .unwrap_or_else(|| "No response returned.".to_string());
    Ok(AskReply {
        reply: content,
        action_taken: Some(format!("llm:openai:{}", now_millis())),
        provider_used: ask_cfg.provider,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_ai_endpoint_enforces_https_and_blocks_metadata() {
        assert!(validate_ai_endpoint(
            "openai_compatible",
            "https://api.openai.com/v1/chat/completions"
        )
        .is_ok());
        assert!(validate_ai_endpoint("ollama", "http://localhost:11434/api/chat").is_ok());
        assert!(validate_ai_endpoint("ollama", "http://127.0.0.1:11434/api/chat").is_ok());
        assert!(validate_ai_endpoint(
            "openai_compatible",
            "http://api.openai.com/v1/chat/completions"
        )
        .is_err());
        assert!(
            validate_ai_endpoint("openai_compatible", "http://169.254.169.254/latest").is_err()
        );
        assert!(validate_ai_endpoint("openai_compatible", "javascript:alert(1)").is_err());
    }
}
