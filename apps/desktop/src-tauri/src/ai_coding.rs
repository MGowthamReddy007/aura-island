use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiToolUsage {
    pub tool: String,
    pub detected: bool,
    pub sessions: usize,
    pub messages: usize,
    pub tokens: u64,
    pub log_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiCodingSnapshot {
    pub total_sessions: usize,
    pub total_messages: usize,
    pub total_tokens: u64,
    pub tools: Vec<AiToolUsage>,
}

fn count_jsonl_usage(dir: &Path) -> (usize, usize, u64) {
    let mut sessions = 0usize;
    let mut messages = 0usize;
    let mut tokens = 0u64;

    let mut stack = vec![dir.to_path_buf()];
    let mut visited_files = 0usize;

    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                sessions += 1;
                visited_files += 1;
                if visited_files <= 30 {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        for line in content.lines() {
                            if line.trim().is_empty() {
                                continue;
                            }
                            messages += 1;
                            if let Ok(val) = serde_json::from_str::<serde_json::Value>(line) {
                                if let Some(u) = val.pointer("/message/usage") {
                                    let inp =
                                        u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
                                    let out = u
                                        .get("output_tokens")
                                        .and_then(|v| v.as_u64())
                                        .unwrap_or(0);
                                    tokens += inp + out;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    (sessions, messages, tokens)
}

fn count_subdirectories(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries.flatten().filter(|e| e.path().is_dir()).count()
}

pub fn scan_ai_coding_logs(home_dir: Option<&Path>) -> AiCodingSnapshot {
    let Some(home) = home_dir else {
        return AiCodingSnapshot {
            total_sessions: 0,
            total_messages: 0,
            total_tokens: 0,
            tools: Vec::new(),
        };
    };

    let claude_dir = home.join(".claude").join("projects");
    let codex_dir = home.join(".codex").join("sessions");
    let agy_dir = home.join(".gemini").join("antigravity").join("brain");

    let mut tools = Vec::new();

    let claude_exists = claude_dir.exists();
    let (c_sess, c_msgs, c_tok) = if claude_exists {
        count_jsonl_usage(&claude_dir)
    } else {
        (0, 0, 0)
    };
    tools.push(AiToolUsage {
        tool: "Claude Code".to_string(),
        detected: claude_exists,
        sessions: c_sess,
        messages: c_msgs,
        tokens: c_tok,
        log_path: claude_dir.display().to_string(),
    });

    let codex_exists = codex_dir.exists();
    let (x_sess, x_msgs, x_tok) = if codex_exists {
        count_jsonl_usage(&codex_dir)
    } else {
        (0, 0, 0)
    };
    tools.push(AiToolUsage {
        tool: "OpenAI Codex".to_string(),
        detected: codex_exists,
        sessions: x_sess,
        messages: x_msgs,
        tokens: x_tok,
        log_path: codex_dir.display().to_string(),
    });

    let agy_exists = agy_dir.exists();
    let agy_sessions = if agy_exists {
        count_subdirectories(&agy_dir)
    } else {
        0
    };
    tools.push(AiToolUsage {
        tool: "Antigravity".to_string(),
        detected: agy_exists,
        sessions: agy_sessions,
        messages: 0,
        tokens: 0,
        log_path: agy_dir.display().to_string(),
    });

    AiCodingSnapshot {
        total_sessions: tools.iter().map(|t| t.sessions).sum(),
        total_messages: tools.iter().map(|t| t.messages).sum(),
        total_tokens: tools.iter().map(|t| t.tokens).sum(),
        tools,
    }
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

#[tauri::command]
pub fn get_ai_coding_usage() -> AiCodingSnapshot {
    scan_ai_coding_logs(user_home_dir().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_missing_home_returns_empty_gracefully() {
        let snap = scan_ai_coding_logs(None);
        assert_eq!(snap.total_sessions, 0);
        assert!(snap.tools.is_empty());
    }
}
