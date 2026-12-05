// SPDX-License-Identifier: GPL-3.0-or-later
import { invoke } from "@tauri-apps/api/core";
import { LibraryError } from "./library";

const MAX_CANDIDATES = 100;

export interface BulkCandidate {
  id: number;
  name: string;
  path: string;
  status: "eligible" | "duplicate" | "invalid";
  message?: string;
}
export interface BulkPreview {
  token: string;
  candidates: BulkCandidate[];
}

async function call<T>(command: string, args?: Record<string, unknown>) {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (
      typeof error === "object" &&
      error !== null &&
      "code" in error &&
      typeof error.code === "string" &&
      "message" in error &&
      typeof error.message === "string"
    )
      throw new LibraryError(error.code, error.message);
    throw new LibraryError(
      "CONNECTION",
      "Could not reach the desktop library.",
    );
  }
}

export async function prepareBulkAdd(): Promise<BulkPreview | null> {
  const value = await call<BulkPreview | null>("bulk_add_prepare");
  if (value === null) return null;
  if (
    !value ||
    typeof value.token !== "string" ||
    !value.token ||
    value.token.length > 128 ||
    !Array.isArray(value.candidates) ||
    value.candidates.length < 1 ||
    value.candidates.length > MAX_CANDIDATES ||
    value.candidates.some(
      (entry) =>
        !entry ||
        !Number.isSafeInteger(entry.id) ||
        entry.id < 0 ||
        typeof entry.name !== "string" ||
        typeof entry.path !== "string" ||
        !["eligible", "duplicate", "invalid"].includes(entry.status) ||
        (entry.message != null && typeof entry.message !== "string"),
    ) ||
    new Set(value.candidates.map((entry) => entry.id)).size !==
      value.candidates.length
  )
    throw new LibraryError(
      "INVALID_RESPONSE",
      "Could not read the executable preview.",
    );
  return value;
}

export async function confirmBulkAdd(token: string, selectedIds: number[]) {
  const value = await call<{ created: number }>("bulk_add_confirm", {
    request: { token, selectedIds },
  });
  if (value?.created !== selectedIds.length)
    throw new LibraryError(
      "INVALID_RESPONSE",
      "Could not verify the addition result.",
    );
  return value;
}

export function cancelBulkAdd(token: string) {
  return call<void>("bulk_add_cancel", { token });
}
