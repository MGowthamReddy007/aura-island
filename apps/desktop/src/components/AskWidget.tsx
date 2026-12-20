import { useState } from "react";
import { Send, Settings2, Sparkles } from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

const QUICK_PROMPTS = [
  "Log 250ml water",
  "Start 10m timer",
  "Show screen time",
  "Open clipboard",
];

export function AskWidget() {
  const {
    preferences,
    askMessages,
    askBusy,
    savePreferences,
    setAskApiKey,
    clearAskApiKey,
    sendAskPrompt,
  } = useWorkspaceStore();
  const [input, setInput] = useState("");
  const [apiKeyDraft, setApiKeyDraft] = useState("");
  const [showConfig, setShowConfig] = useState(false);

  const handleSaveKey = async () => {
    if (!apiKeyDraft.trim()) return;
    const ok = await setAskApiKey(apiKeyDraft);
    if (ok) {
      setApiKeyDraft("");
    }
  };

  const handleSend = async () => {
    if (!input.trim() || askBusy) return;
    const text = input;
    setInput("");
    await sendAskPrompt(text);
  };

  return (
    <div className="widget-card ask-card">
      <div className="launcher-header">
        <div className="water-title-group">
          <Sparkles size={15} className="shelf-icon" aria-hidden="true" />
          <span className="shelf-name">
            Aura Agent ({preferences.askConfig.provider})
          </span>
        </div>

        <button
          type="button"
          className={`status-chip ${showConfig ? "status-chip--primary" : "status-chip--btn"}`}
          onClick={() => setShowConfig((v) => !v)}
        >
          <Settings2 size={10} aria-hidden="true" />
          <span>{showConfig ? "Back to Chat" : "Agent Setup"}</span>
        </button>
      </div>

      {showConfig ? (
        <div className="launcher-form">
          <div className="launcher-form-row">
            <select
              value={preferences.askConfig.provider}
              onChange={(e) => {
                const provider = e.target.value;
                const endpoint =
                  provider === "ollama"
                    ? "http://localhost:11434/api/chat"
                    : "https://api.openai.com/v1/chat/completions";
                const model = provider === "ollama" ? "llama3.2" : "gpt-4o-mini";
                void savePreferences({
                  ...preferences,
                  askConfig: {
                    ...preferences.askConfig,
                    provider,
                    endpoint,
                    model,
                  },
                });
              }}
              aria-label="AI provider"
              className="launcher-select"
            >
              <option value="local_agent">Built-in Local Agent (Offline)</option>
              <option value="ollama">Ollama (Local LLM)</option>
              <option value="openai_compatible">OpenAI-Compatible API</option>
            </select>

            <input
              type="text"
              value={preferences.askConfig.model}
              onChange={(e) =>
                void savePreferences({
                  ...preferences,
                  askConfig: { ...preferences.askConfig, model: e.target.value },
                })
              }
              placeholder="Model name"
              aria-label="AI model"
              className="shelf-input"
            />
          </div>

          <input
            type="text"
            value={preferences.askConfig.endpoint}
            onChange={(e) =>
              void savePreferences({
                ...preferences,
                askConfig: { ...preferences.askConfig, endpoint: e.target.value },
              })
            }
            placeholder="Endpoint URL"
            aria-label="AI endpoint URL"
            className="shelf-input"
          />

          <div className="shelf-input-wrap">
            <input
              type="password"
              value={apiKeyDraft}
              onChange={(e) => setApiKeyDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  void handleSaveKey();
                }
              }}
              placeholder={
                preferences.askConfig.apiKeyConfigured
                  ? `Encrypted via DPAPI (${preferences.askConfig.apiKeyHint || "saved"}) — enter new key to replace`
                  : "Enter API key (encrypted at rest via Windows DPAPI)"
              }
              aria-label="API key"
              className="shelf-input"
              maxLength={512}
              autoComplete="off"
            />
            <button
              type="button"
              className="status-chip status-chip--primary"
              onClick={() => void handleSaveKey()}
            >
              Save Key
            </button>
            {preferences.askConfig.apiKeyConfigured && (
              <button
                type="button"
                className="status-chip status-chip--btn"
                onClick={() => void clearAskApiKey()}
              >
                Clear
              </button>
            )}
          </div>
        </div>
      ) : (
        <>
          <div className="ask-messages">
            {askMessages.map((m) => (
              <div
                key={m.id}
                className={`ask-bubble ${m.role === "user" ? "ask-bubble--user" : "ask-bubble--ai"}`}
              >
                <span>{m.text}</span>
                {m.meta && <span className="ask-meta">{m.meta}</span>}
              </div>
            ))}
          </div>

          <div className="ask-bottom">
            <div className="ask-chips">
              {QUICK_PROMPTS.map((qp) => (
                <button
                  key={qp}
                  type="button"
                  className="status-chip status-chip--btn"
                  onClick={() => void sendAskPrompt(qp)}
                >
                  {qp}
                </button>
              ))}
            </div>

            <div className="shelf-input-wrap">
              <input
                type="text"
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void handleSend();
                  }
                }}
                placeholder="Ask Aura Agent anything or give a command..."
                aria-label="Ask Aura Agent"
                className="shelf-input"
                maxLength={8000}
              />
              <button
                type="button"
                className="status-chip status-chip--primary"
                disabled={askBusy}
                onClick={() => void handleSend()}
              >
                <Send size={10} aria-hidden="true" />
                <span>{askBusy ? "..." : "Ask"}</span>
              </button>
            </div>
          </div>
        </>
      )}
    </div>
  );
}
