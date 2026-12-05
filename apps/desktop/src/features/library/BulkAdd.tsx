// SPDX-License-Identifier: GPL-3.0-or-later
import {
  useEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import {
  cancelBulkAdd,
  confirmBulkAdd,
  prepareBulkAdd,
  type BulkPreview,
} from "../../ipc/bulkAdd";
import { LibraryError } from "../../ipc/library";

function discard(token: string) {
  // The backend binds cancellation to this token, including during navigation.
  void cancelBulkAdd(token).catch(() => undefined);
}

export function BulkAdd({
  disabled,
  changed,
}: {
  disabled: boolean;
  changed: () => void;
}) {
  const active = useRef(false);
  const pending = useRef(false);
  const token = useRef<string | null>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const [preview, setPreview] = useState<BulkPreview | null>(null);
  const [selected, setSelected] = useState<Set<number>>(() => new Set());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
      if (token.current) discard(token.current);
      token.current = null;
    };
  }, []);

  async function pick() {
    if (disabled || pending.current || token.current) return;
    pending.current = true;
    setBusy(true);
    setNotice("");
    try {
      const result = await prepareBulkAdd();
      if (!active.current) {
        if (result) discard(result.token);
        return;
      }
      token.current = result?.token ?? null;
      setPreview(result);
      setSelected(new Set());
      setError("");
    } catch (failure) {
      if (active.current)
        setError(
          failure instanceof LibraryError
            ? failure.message
            : "Could not prepare the executable preview.",
        );
    } finally {
      pending.current = false;
      if (active.current) setBusy(false);
    }
  }

  async function confirm() {
    if (!preview || !selected.size || pending.current) return;
    pending.current = true;
    token.current = null;
    setBusy(true);
    try {
      const { created } = await confirmBulkAdd(preview.token, [...selected]);
      if (!active.current) return;
      changed();
      setNotice(`Added ${created} ${created === 1 ? "game" : "games"}.`);
    } catch (failure) {
      // A confirmation token is single-use. A new selection must be reviewed.
      discard(preview.token);
      if (active.current)
        setError(
          failure instanceof LibraryError && failure.code === "CONFLICT"
            ? "The preview is stale. Choose the executables again to review the current library."
            : "Could not confirm the additions. Check the library before choosing executables again.",
        );
    } finally {
      pending.current = false;
      if (active.current) {
        setBusy(false);
        setPreview(null);
        setSelected(new Set());
      }
    }
  }

  function close() {
    if (pending.current) return;
    if (token.current) discard(token.current);
    token.current = null;
    setPreview(null);
    setSelected(new Set());
    setError("");
  }

  return (
    <div className="bulk-add">
      <button
        ref={opener}
        className="check-button"
        disabled={disabled || busy}
        onClick={() => void pick()}
      >
        Add executables
      </button>
      {notice && <div role="status">{notice}</div>}
      {(preview || error) && (
        <ReviewDialog close={close} opener={opener}>
          <h2 id="bulk-add-title">Review executables</h2>
          {error && <p role="alert">{error}</p>}
          {preview ? (
            <>
              <p>Select the executables you want to add to the library.</p>
              <ul className="bulk-add-candidates">
                {preview.candidates.map((entry) => (
                  <li key={entry.id}>
                    <label>
                      <input
                        type="checkbox"
                        checked={selected.has(entry.id)}
                        disabled={busy || entry.status !== "eligible"}
                        onChange={(e) => {
                          const checked = e.currentTarget.checked;
                          setSelected((current) => {
                            const next = new Set(current);
                            if (checked) next.add(entry.id);
                            else next.delete(entry.id);
                            return next;
                          });
                        }}
                      />
                      <span>
                        <strong>{entry.name || "Executable"}</strong>
                        <code>{entry.path}</code>
                        {entry.status !== "eligible" && (
                          <span className="muted">
                            {entry.status === "duplicate"
                              ? "Duplicate"
                              : "Unavailable"}
                            {entry.message ? ` · ${entry.message}` : ""}
                          </span>
                        )}
                      </span>
                    </label>
                  </li>
                ))}
              </ul>
              <p role="status">{selected.size} selected</p>
              <button
                type="button"
                disabled={busy || disabled || selected.size === 0}
                onClick={() => void confirm()}
              >
                {busy ? "Adding games…" : "Add selected games"}
              </button>
            </>
          ) : (
            <button
              type="button"
              disabled={busy || disabled}
              onClick={() => void pick()}
            >
              Choose executables again
            </button>
          )}
          <button
            type="button"
            data-bulk-cancel
            disabled={busy}
            onClick={close}
          >
            Cancel
          </button>
        </ReviewDialog>
      )}
    </div>
  );
}

function ReviewDialog({
  close,
  opener,
  children,
}: {
  close: () => void;
  opener: RefObject<HTMLButtonElement | null>;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    const trigger = opener.current;
    element?.showModal();
    element?.querySelector<HTMLElement>("[data-bulk-cancel]")?.focus();
    return () => {
      element?.close();
      if (trigger?.isConnected) trigger.focus();
    };
  }, [opener]);
  return (
    <dialog
      ref={dialog}
      className="manual-editor bulk-add-review"
      aria-labelledby="bulk-add-title"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      {children}
    </dialog>
  );
}
