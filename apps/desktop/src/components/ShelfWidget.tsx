import { useState } from "react";
import {
  Copy,
  ExternalLink,
  FileText,
  Folder,
  FolderSearch,
  Plus,
  Trash2,
} from "lucide-react";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";
import { useMediaTimerStore } from "../store/mediaTimerStore";

export function ShelfWidget() {
  const {
    shelfItems,
    isDragOver,
    addShelfPaths,
    removeShelfItem,
    clearShelf,
    openShelfItem,
  } = useShelfLauncherStore();
  const [pathInput, setPathInput] = useState("");

  const handlePinPath = () => {
    const trimmed = pathInput.trim();
    if (!trimmed) return;
    void addShelfPaths([trimmed]);
    setPathInput("");
  };

  const handleCopyPath = async (path: string) => {
    try {
      await navigator.clipboard.writeText(path);
      useMediaTimerStore.setState({ notice: "Copied path to clipboard" });
    } catch {
      useMediaTimerStore.setState({ notice: "Clipboard access unavailable" });
    }
  };

  return (
    <div className={`widget-card ${isDragOver ? "widget-card--drop" : ""}`}>
      <div className="shelf-toolbar">
        <div className="shelf-input-wrap">
          <input
            type="text"
            value={pathInput}
            onChange={(e) => setPathInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                handlePinPath();
              }
            }}
            placeholder="Drop files anywhere here or paste a path..."
            aria-label="Pin file or folder path to shelf"
            className="shelf-input"
          />
          <button
            type="button"
            className="status-chip status-chip--primary"
            onClick={handlePinPath}
          >
            <Plus size={11} aria-hidden="true" />
            <span>Pin</span>
          </button>
        </div>

        {shelfItems.length > 0 && (
          <button
            type="button"
            className="status-chip status-chip--btn"
            onClick={() => void clearShelf()}
          >
            Clear
          </button>
        )}
      </div>

      {shelfItems.length === 0 ? (
        <div className="timer-empty">
          Drag files or folders onto the island to pin paths here (no copies created).
        </div>
      ) : (
        <div className="timer-list">
          {shelfItems.map((item) => (
            <div key={item.id} className="shelf-row">
              <div className="shelf-row-main">
                {item.isDir ? (
                  <Folder size={14} className="shelf-icon" aria-hidden="true" />
                ) : (
                  <FileText size={14} className="shelf-icon" aria-hidden="true" />
                )}
                <div className="shelf-row-text">
                  <div className="shelf-row-title">
                    <span className="shelf-name">{item.name}</span>
                    {!item.exists && (
                      <span className="status-chip status-chip--warn">Missing</span>
                    )}
                  </div>
                  <span className="shelf-path" title={item.path}>
                    {item.path}
                  </span>
                </div>
              </div>

              <div className="timer-row-actions">
                <button
                  type="button"
                  className="island-icon-btn"
                  title="Open"
                  aria-label={`Open ${item.name}`}
                  onClick={() => void openShelfItem(item.path, false)}
                >
                  <ExternalLink size={13} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className="island-icon-btn"
                  title="Reveal in Explorer"
                  aria-label={`Reveal ${item.name} in Explorer`}
                  onClick={() => void openShelfItem(item.path, true)}
                >
                  <FolderSearch size={13} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className="island-icon-btn"
                  title="Copy path"
                  aria-label={`Copy path for ${item.name}`}
                  onClick={() => void handleCopyPath(item.path)}
                >
                  <Copy size={13} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className="island-icon-btn"
                  title="Remove from shelf"
                  aria-label={`Remove ${item.name}`}
                  onClick={() => void removeShelfItem(item.id)}
                >
                  <Trash2 size={13} aria-hidden="true" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
