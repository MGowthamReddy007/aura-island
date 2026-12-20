import { ShieldAlert } from "lucide-react";
import { useShelfLauncherStore } from "../store/shelfLauncherStore";

export function ConfirmDialog() {
  const { pendingConfirm, confirmPending, cancelPending } =
    useShelfLauncherStore();

  if (!pendingConfirm) {
    return null;
  }

  return (
    <div
      className="confirm-backdrop"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-dialog-title"
    >
      <div className="confirm-card">
        <div className="confirm-header">
          <ShieldAlert
            size={16}
            className={pendingConfirm.destructive ? "confirm-icon--danger" : "confirm-icon"}
            aria-hidden="true"
          />
          <h2 id="confirm-dialog-title" className="confirm-title">
            {pendingConfirm.title}
          </h2>
        </div>

        <p className="confirm-body">{pendingConfirm.body}</p>

        <div className="confirm-actions">
          <button
            type="button"
            className="status-chip status-chip--btn"
            onClick={cancelPending}
          >
            Cancel
          </button>
          <button
            type="button"
            className={`status-chip ${
              pendingConfirm.destructive
                ? "status-chip--danger"
                : "status-chip--primary"
            }`}
            onClick={() => void confirmPending()}
          >
            Confirm
          </button>
        </div>
      </div>
    </div>
  );
}
