import { useEffect, useRef, useState } from "react";
import { CheckSquare, Pin, Plus, Trash2 } from "lucide-react";
import { useWorkspaceStore } from "../store/workspaceStore";

export function NotesWidget() {
  const { notes, saveNote, deleteNote } = useWorkspaceStore();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [isChecklist, setIsChecklist] = useState(false);
  const [pinned, setPinned] = useState(false);
  const saveTimeoutRef = useRef<number | null>(null);

  useEffect(() => {
    if (!selectedId && notes.length > 0) {
      const first = notes[0];
      setSelectedId(first.id);
      setTitle(first.title);
      setBody(first.body);
      setIsChecklist(first.isChecklist);
      setPinned(first.pinned);
    }
  }, [notes, selectedId]);

  const selectNote = (id: string) => {
    const found = notes.find((n) => n.id === id);
    if (!found) return;
    setSelectedId(found.id);
    setTitle(found.title);
    setBody(found.body);
    setIsChecklist(found.isChecklist);
    setPinned(found.pinned);
  };

  const scheduleAutosave = (
    nextId: string | null,
    nextTitle: string,
    nextBody: string,
    nextChecklist: boolean,
    nextPinned: boolean,
  ) => {
    if (saveTimeoutRef.current !== null) {
      window.clearTimeout(saveTimeoutRef.current);
    }
    saveTimeoutRef.current = window.setTimeout(() => {
      void saveNote(nextId, nextTitle, nextBody, nextChecklist, nextPinned);
    }, 350);
  };

  const handleNew = async (checklist: boolean) => {
    const defaultTitle = checklist ? "Checklist" : "Quick Note";
    const defaultBody = checklist ? "[ ] First task\n[ ] Second task" : "";
    await saveNote(null, defaultTitle, defaultBody, checklist, false);
    setSelectedId(null);
  };

  const toggleChecklistLine = (lineIdx: number) => {
    const lines = body.split("\n");
    const line = lines[lineIdx] ?? "";
    if (line.startsWith("[x] ") || line.startsWith("[X] ")) {
      lines[lineIdx] = `[ ] ${line.slice(4)}`;
    } else if (line.startsWith("[ ] ")) {
      lines[lineIdx] = `[x] ${line.slice(4)}`;
    } else {
      lines[lineIdx] = `[x] ${line}`;
    }
    const nextBody = lines.join("\n");
    setBody(nextBody);
    void saveNote(selectedId, title, nextBody, isChecklist, pinned);
  };

  return (
    <div className="widget-card notes-layout">
      <div className="notes-sidebar">
        <div className="notes-actions">
          <button
            type="button"
            className="status-chip status-chip--primary"
            onClick={() => void handleNew(false)}
          >
            <Plus size={10} aria-hidden="true" />
            <span>Note</span>
          </button>
          <button
            type="button"
            className="status-chip status-chip--btn"
            onClick={() => void handleNew(true)}
          >
            <CheckSquare size={10} aria-hidden="true" />
            <span>List</span>
          </button>
        </div>

        <div className="timer-list">
          {notes.length === 0 ? (
            <span className="shelf-path">No notes yet</span>
          ) : (
            notes.map((n) => (
              <button
                key={n.id}
                type="button"
                className={`note-list-item ${selectedId === n.id ? "note-list-item--active" : ""}`}
                onClick={() => selectNote(n.id)}
              >
                <span className="shelf-name">{n.title}</span>
                {n.pinned && <Pin size={10} className="shelf-icon" />}
              </button>
            ))
          )}
        </div>
      </div>

      <div className="notes-editor">
        <div className="notes-editor-top">
          <input
            type="text"
            value={title}
            onChange={(e) => {
              const v = e.target.value;
              setTitle(v);
              scheduleAutosave(selectedId, v, body, isChecklist, pinned);
            }}
            placeholder="Note title..."
            aria-label="Note title"
            className="shelf-input"
          />
          <button
            type="button"
            className={`island-icon-btn`}
            title={pinned ? "Unpin note" : "Pin note"}
            onClick={() => {
              const next = !pinned;
              setPinned(next);
              void saveNote(selectedId, title, body, isChecklist, next);
            }}
          >
            <Pin size={12} className={pinned ? "shelf-icon" : ""} />
          </button>
          {selectedId && (
            <button
              type="button"
              className="island-icon-btn"
              title="Delete note"
              onClick={() => {
                const delId = selectedId;
                setSelectedId(null);
                setTitle("");
                setBody("");
                void deleteNote(delId);
              }}
            >
              <Trash2 size={12} />
            </button>
          )}
        </div>

        {isChecklist ? (
          <div className="checklist-wrap">
            <div className="timer-list">
              {body.split("\n").map((line, idx) => {
                const checked = line.startsWith("[x] ") || line.startsWith("[X] ");
                const clean = line.replace(/^\[(x|X| )\]\s*/, "");
                return (
                  <button
                    key={idx}
                    type="button"
                    className={`checklist-item ${checked ? "checklist-item--done" : ""}`}
                    onClick={() => toggleChecklistLine(idx)}
                  >
                    <span>{checked ? "☑" : "☐"}</span>
                    <span>{clean || "(empty)"}</span>
                  </button>
                );
              })}
            </div>
            <textarea
              value={body}
              onChange={(e) => {
                const v = e.target.value;
                setBody(v);
                scheduleAutosave(selectedId, title, v, isChecklist, pinned);
              }}
              placeholder="Use [ ] item per line..."
              aria-label="Checklist items"
              className="notes-textarea notes-textarea--compact"
            />
          </div>
        ) : (
          <textarea
            value={body}
            onChange={(e) => {
              const v = e.target.value;
              setBody(v);
              scheduleAutosave(selectedId, title, v, isChecklist, pinned);
            }}
            placeholder="Write a quick note — auto-saves to SQLite..."
            aria-label="Note body"
            className="notes-textarea"
          />
        )}
      </div>
    </div>
  );
}
