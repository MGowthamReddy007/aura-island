import { useState } from "react";
import {
  AppWindow,
  Folder,
  Globe,
  Plus,
  ShieldAlert,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";
import type { TileKind } from "../types/island";

function TileIcon({ kind }: { kind: TileKind }) {
  switch (kind) {
    case "folder":
      return <Folder size={14} aria-hidden="true" />;
    case "url":
      return <Globe size={14} aria-hidden="true" />;
    case "script":
      return <Terminal size={14} aria-hidden="true" />;
    default:
      return <AppWindow size={14} aria-hidden="true" />;
  }
}

export function LauncherWidget() {
  const { tiles, addLauncherTile, removeLauncherTile, launchTile } =
    useShelfLauncherStore();
  const [adding, setAdding] = useState(false);
  const [label, setLabel] = useState("");
  const [kind, setKind] = useState<TileKind>("app");
  const [target, setTarget] = useState("");

  const handleSave = async () => {
    const ok = await addLauncherTile(label, kind, target);
    if (ok) {
      setLabel("");
      setTarget("");
      setAdding(false);
    }
  };

  return (
    <div className="widget-card">
      <div className="launcher-header">
        <span className="launcher-subtitle">
          Apps, folders, URLs & scripts (paths validated on load)
        </span>
        <button
          type="button"
          className="status-chip status-chip--btn"
          onClick={() => setAdding((v) => !v)}
        >
          {adding ? (
            <>
              <X size={11} aria-hidden="true" />
              <span>Cancel</span>
            </>
          ) : (
            <>
              <Plus size={11} aria-hidden="true" />
              <span>Add tile</span>
            </>
          )}
        </button>
      </div>

      {adding ? (
        <div className="launcher-form">
          <div className="launcher-form-row">
            <input
              type="text"
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              placeholder="Label (e.g. Docs)"
              aria-label="Tile label"
              className="shelf-input"
            />
            <select
              value={kind}
              onChange={(e) => setKind(e.target.value as TileKind)}
              aria-label="Tile type"
              className="launcher-select"
            >
              <option value="app">App</option>
              <option value="folder">Folder</option>
              <option value="url">URL</option>
              <option value="script">Script (Confirm)</option>
            </select>
          </div>
          <div className="launcher-form-row">
            <input
              type="text"
              value={target}
              onChange={(e) => setTarget(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  void handleSave();
                }
              }}
              placeholder={
                kind === "url"
                  ? "https://... or ms-settings:"
                  : "Path or command (e.g. notepad.exe)"
              }
              aria-label="Tile target"
              className="shelf-input"
            />
            <button
              type="button"
              className="status-chip status-chip--primary"
              onClick={() => void handleSave()}
            >
              Save
            </button>
          </div>
        </div>
      ) : tiles.length === 0 ? (
        <div className="timer-empty">
          No launcher tiles yet. Click &ldquo;Add tile&rdquo; to pin an app, folder, URL, or script.
        </div>
      ) : (
        <div className="launcher-grid">
          {tiles.map((tile) => (
            <div key={tile.id} className="launcher-tile">
              <button
                type="button"
                className="launcher-tile-btn"
                onClick={() => void launchTile(tile)}
                title={`${tile.target}${tile.valid ? "" : " (missing/invalid)"}`}
              >
                <span className="launcher-tile-icon">
                  <TileIcon kind={tile.kind} />
                </span>
                <span className="launcher-tile-text">
                  <span className="launcher-tile-label">{tile.label}</span>
                  <span className="launcher-tile-kind">
                    {tile.kind}
                    {!tile.valid ? " · missing" : ""}
                  </span>
                </span>
                {tile.requiresConfirmation && (
                  <ShieldAlert
                    size={12}
                    className="launcher-warn-icon"
                    aria-label="Requires confirmation"
                  />
                )}
              </button>

              <button
                type="button"
                className="island-icon-btn launcher-remove"
                aria-label={`Remove ${tile.label}`}
                onClick={() => void removeLauncherTile(tile.id)}
              >
                <Trash2 size={12} aria-hidden="true" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
