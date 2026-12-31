// SPDX-License-Identifier: GPL-3.0-or-later
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

const pageSize = 100;
interface Preview {
  token: string;
  offset: number;
  total: number;
  eligible: number;
  rows: {
    index: number;
    title: string;
    installations: number;
    profiles: number;
    exampleExecutable?: string | null;
    eligible: boolean;
  }[];
}
interface Selection {
  mode: "selected" | "allEligible";
  indices: ReadonlySet<number>;
}

const emptySelection: Selection = { mode: "selected", indices: new Set() };

function discard(token: string) {
  void invoke("library_exchange_cancel", { token }).catch(() => undefined);
}

export function LibraryExchange() {
  const [preview, setPreview] = useState<Preview | null>(null);
  const [selection, setSelection] = useState<Selection>(emptySelection);
  const allEligible = selection.mode === "allEligible";
  const selectedCount = allEligible
    ? (preview?.eligible ?? 0) - selection.indices.size
    : selection.indices.size;
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const active = useRef(false);
  const token = useRef<string | null>(null);
  const running = useRef(false);

  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
      if (token.current) discard(token.current);
      token.current = null;
    };
  }, []);

  async function perform(action: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError("");
    setMessage("");
    try {
      await action();
    } catch (cause) {
      if (active.current) {
        setError(
          typeof cause === "object" &&
            cause !== null &&
            "message" in cause &&
            typeof cause.message === "string"
            ? cause.message
            : "The library operation could not be completed.",
        );
      }
    } finally {
      running.current = false;
      if (active.current) setBusy(false);
    }
  }

  function openFile() {
    void perform(async () => {
      const result = await invoke<Preview | null>("library_exchange_prepare");
      if (!active.current) {
        if (result) discard(result.token);
        return;
      }
      token.current = result?.token ?? null;
      setPreview(result);
      setSelection(emptySelection);
    });
  }

  function exportFile() {
    void perform(async () => {
      const result = await invoke<{ games: number; skipped: number } | null>(
        "library_exchange_export",
      );
      if (result && active.current)
        setMessage(exportedText(result.games, result.skipped));
    });
  }

  function changePage(offset: number) {
    if (!preview) return;
    void perform(async () => {
      const page = await invoke<Preview>("library_exchange_page", {
        token: preview.token,
        offset,
      });
      if (active.current) setPreview(page);
    });
  }

  function confirm() {
    if (!preview || !selectedCount) return;
    void perform(async () => {
      const indices = [...selection.indices].sort((a, b) => a - b);
      const request = {
        token: preview.token,
        selection: allEligible
          ? { mode: "allEligible", excluded: indices }
          : { mode: "selected", indices },
      };
      token.current = null;
      try {
        const count = await invoke<number>("library_exchange_confirm", {
          request,
        });
        if (active.current)
          setMessage(
            count === 1 ? "Imported 1 game." : "Imported " + count + " games.",
          );
      } finally {
        discard(preview.token);
        if (active.current) {
          setPreview(null);
          setSelection(emptySelection);
        }
      }
    });
  }

  function cancel() {
    if (!preview) return;
    discard(preview.token);
    token.current = null;
    setPreview(null);
    setSelection(emptySelection);
    setError("");
  }

  return (
    <section
      className="backup-panel placeholder-panel"
      aria-labelledby="exchange-title"
      aria-busy={busy}
    >
      <div className="panel-heading">
        <h2 id="exchange-title">Library export and import</h2>
      </div>
      <div className="backup-content">
        <p>
          Share or transfer manual library records as JSON. The file can contain
          local paths and launch arguments. Keep it private where appropriate.
          Game files and artwork are separate from the exchange.
        </p>
        <div className="flex flex-wrap gap-2">
          <button
            className="check-button"
            disabled={busy || !!preview}
            onClick={exportFile}
          >
            Export manual library
          </button>
          <button
            className="check-button"
            disabled={busy || !!preview}
            onClick={openFile}
          >
            Choose library file
          </button>
        </div>
        {busy && <p role="status">Working…</p>}
        {message && <p role="status">{message}</p>}
        {error && <p role="alert">{error}</p>}
        {preview && (
          <section aria-labelledby="exchange-review">
            <h3 id="exchange-review">Review import</h3>
            <p>
              Existing games and matching executable paths are skipped. Select
              individual games or all eligible games across every page.
            </p>
            <p role="status">
              {selectedCount} selected · {preview.eligible} eligible of{" "}
              {preview.total}
            </p>
            <div className="flex flex-wrap gap-2">
              <button
                className="check-button"
                disabled={busy || selectedCount === preview.eligible}
                onClick={() =>
                  setSelection({ mode: "allEligible", indices: new Set() })
                }
              >
                Select all eligible
              </button>
              <button
                className="check-button"
                disabled={busy || (!allEligible && selectedCount === 0)}
                onClick={() => setSelection(emptySelection)}
              >
                Clear selection
              </button>
            </div>
            <ul className="bulk-add-candidates">
              {preview.rows.map((row) => (
                <li key={row.index}>
                  <label>
                    <input
                      type="checkbox"
                      disabled={busy || !row.eligible}
                      checked={
                        row.eligible &&
                        (allEligible
                          ? !selection.indices.has(row.index)
                          : selection.indices.has(row.index))
                      }
                      onChange={(event) => {
                        const checked = event.currentTarget.checked;
                        setSelection((previous) => {
                          const indices = new Set(previous.indices);
                          if (checked !== (previous.mode === "allEligible"))
                            indices.add(row.index);
                          else indices.delete(row.index);
                          return { ...previous, indices };
                        });
                      }}
                    />
                    <span>
                      <strong>{row.title}</strong>
                      {row.exampleExecutable && (
                        <code>{row.exampleExecutable}</code>
                      )}
                      <span className="muted">
                        {row.installations} installations · {row.profiles}{" "}
                        launch profiles{row.eligible ? "" : " · Duplicate"}
                      </span>
                    </span>
                  </label>
                </li>
              ))}
            </ul>
            <div className="flex flex-wrap gap-2">
              <button
                className="check-button"
                disabled={busy || preview.offset === 0}
                onClick={() => changePage(preview.offset - pageSize)}
              >
                Previous page
              </button>
              <button
                className="check-button"
                disabled={busy || preview.offset + pageSize >= preview.total}
                onClick={() => changePage(preview.offset + pageSize)}
              >
                Next page
              </button>
              <button
                className="check-button"
                disabled={busy || !selectedCount}
                onClick={confirm}
              >
                Import selected games
              </button>
              <button className="check-button" disabled={busy} onClick={cancel}>
                Cancel review
              </button>
            </div>
          </section>
        )}
      </div>
    </section>
  );
}

function exportedText(games: number, skipped: number) {
  return (
    "Exported " +
    games +
    (games === 1 ? " manual game." : " manual games.") +
    (skipped
      ? " Skipped " + skipped + " records outside the manual exchange scope."
      : "")
  );
}
