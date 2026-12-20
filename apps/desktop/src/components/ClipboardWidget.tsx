import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Copy, ExternalLink, Link2, Pin, Plus, Search, Trash2 } from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

type ClipFilter = "all" | "links" | "pinned";

export function ClipboardWidget({ initialFilter = "all" }: { initialFilter?: ClipFilter }) {
  const {
    clipboardItems,
    pinClipboardItem,
    deleteClipboardItem,
    clearClipboardHistory,
    copyClipboardItem,
    saveClipboardLink,
  } = useWorkspaceStore();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ClipFilter>(initialFilter);
  const [linkInput, setLinkInput] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return clipboardItems.filter((item) => {
      if (filter === "links" && item.kind !== "url") return false;
      if (filter === "pinned" && !item.pinned) return false;
      if (!q) return true;
      return (
        item.content.toLowerCase().includes(q) ||
        item.kind.toLowerCase().includes(q)
      );
    });
  }, [clipboardItems, filter, query]);

  const handleSaveLink = async () => {
    const ok = await saveClipboardLink(linkInput);
    if (ok) {
      setLinkInput("");
      setFilter("links");
    }
  };

  return (
    <div className="widget-card">
      <div className="shelf-toolbar">
        <div className="segmented-control" role="tablist" aria-label="Clipboard filter">
          {(
            [
              { id: "all", label: "All" },
              { id: "links", label: "Links" },
              { id: "pinned", label: "Pinned" },
            ] as { id: ClipFilter; label: string }[]
          ).map((f) => (
            <button
              key={f.id}
              type="button"
              role="tab"
              aria-selected={filter === f.id}
              className={`segmented-btn ${filter === f.id ? "segmented-btn--active" : ""}`}
              onClick={() => setFilter(f.id)}
            >
              {f.label}
            </button>
          ))}
        </div>

        <div className="shelf-input-wrap">
          <Search size={12} className="shelf-icon" aria-hidden="true" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search copied text & links..."
            aria-label="Search clipboard history"
            className="shelf-input"
          />
        </div>

        {clipboardItems.length > 0 && (
          <button
            type="button"
            className="status-chip status-chip--btn"
            onClick={() => void clearClipboardHistory()}
          >
            Clear
          </button>
        )}
      </div>

      {filter === "links" && (
        <div className="shelf-input-wrap">
          <Link2 size={12} className="shelf-icon" aria-hidden="true" />
          <input
            type="url"
            value={linkInput}
            onChange={(e) => setLinkInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                void handleSaveLink();
              }
            }}
            placeholder="Save a link (https://...) directly into Links..."
            aria-label="Save URL to links"
            className="shelf-input"
          />
          <button
            type="button"
            className="status-chip status-chip--primary"
            onClick={() => void handleSaveLink()}
          >
            <Plus size={10} aria-hidden="true" />
            <span>Save Link</span>
          </button>
        </div>
      )}

      {filtered.length === 0 ? (
        <div className="timer-empty">
          {filter === "links"
            ? "No saved or copied links yet. Copy any URL or paste one above."
            : "Copy any text or link in Windows — it appears here automatically."}
        </div>
      ) : (
        <div className="timer-list">
          {filtered.map((item) => (
            <div key={item.id} className="shelf-row">
              <div className="shelf-row-main">
                <span className="status-chip">{item.kind}</span>
                <div className="shelf-row-text">
                  <span className="shelf-name" title={item.content}>
                    {item.preview}
                  </span>
                </div>
              </div>

              <div className="timer-row-actions">
                {item.kind === "url" && (
                  <button
                    type="button"
                    className="island-icon-btn"
                    title="Open link"
                    aria-label="Open link in browser"
                    onClick={() => {
                      if ("__TAURI_INTERNALS__" in window) {
                        void invoke("open_external_url", { url: item.content });
                      } else if (/^https?:\/\//i.test(item.content.trim())) {
                        window.open(item.content.trim(), "_blank", "noopener,noreferrer");
                      }
                    }}
                  >
                    <ExternalLink size={12} aria-hidden="true" />
                  </button>
                )}
                <button
                  type="button"
                  className="island-icon-btn"
                  title={item.pinned ? "Unpin" : "Pin"}
                  aria-label={item.pinned ? "Unpin item" : "Pin item"}
                  onClick={() => void pinClipboardItem(item.id, !item.pinned)}
                >
                  <Pin
                    size={12}
                    className={item.pinned ? "shelf-icon" : ""}
                    aria-hidden="true"
                  />
                </button>
                <button
                  type="button"
                  className="island-icon-btn"
                  title="Copy to clipboard"
                  aria-label="Copy to clipboard"
                  onClick={() => void copyClipboardItem(item.id)}
                >
                  <Copy size={12} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  className="island-icon-btn"
                  title="Delete"
                  aria-label="Delete item"
                  onClick={() => void deleteClipboardItem(item.id)}
                >
                  <Trash2 size={12} aria-hidden="true" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
