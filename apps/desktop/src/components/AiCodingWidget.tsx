import { Bot, RefreshCw } from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

export function AiCodingWidget() {
  const { aiCoding, refreshAiCoding } = useWorkspaceStore();

  return (
    <div className="widget-card">
      <div className="launcher-header">
        <div className="water-title-group">
          <Bot size={16} className="shelf-icon" aria-hidden="true" />
          <span className="island-placeholder-title aura-tabular">
            AI Coding · {aiCoding?.totalSessions ?? 0} sessions ·{" "}
            {(aiCoding?.totalTokens ?? 0).toLocaleString()} tokens
          </span>
        </div>

        <button
          type="button"
          className="status-chip status-chip--btn"
          onClick={() => void refreshAiCoding()}
        >
          <RefreshCw size={10} aria-hidden="true" />
          <span>Scan logs</span>
        </button>
      </div>

      <div className="timer-list">
        {aiCoding?.tools.map((tool) => (
          <div key={tool.tool} className="shelf-row">
            <div className="shelf-row-text">
              <div className="shelf-row-title">
                <span className="shelf-name">{tool.tool}</span>
                <span
                  className={`status-chip ${tool.detected ? "status-chip--primary" : ""}`}
                >
                  {tool.detected ? "Detected" : "Not found"}
                </span>
              </div>
              <span className="shelf-path" title={tool.logPath}>
                {tool.logPath}
              </span>
            </div>

            <div className="process-metrics aura-tabular">
              <span className="status-chip">{tool.sessions} sess</span>
              <span className="status-chip">{tool.messages} msgs</span>
              <span className="status-chip">
                {tool.tokens.toLocaleString()} tok
              </span>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
