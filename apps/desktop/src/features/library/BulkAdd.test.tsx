// SPDX-License-Identifier: GPL-3.0-or-later
import { invoke } from "@tauri-apps/api/core";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { BulkPreview } from "../../ipc/bulkAdd";
import { BulkAdd } from "./BulkAdd";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const preview: BulkPreview = {
  token: "native-preview",
  candidates: [
    {
      id: 0,
      name: "First Adventure",
      path: "C:\\Games\\first.exe",
      status: "eligible",
    },
    {
      id: 1,
      name: "Second Adventure",
      path: "D:\\Games\\second.exe",
      status: "eligible",
    },
    {
      id: 2,
      name: "Already Added",
      path: "C:\\Games\\existing.exe",
      status: "duplicate",
    },
    {
      id: 3,
      name: "Unavailable Game",
      path: "C:\\Games\\missing.exe",
      status: "invalid",
    },
  ],
};

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "bulk_add_prepare") return structuredClone(preview);
    if (command === "bulk_add_confirm") return { created: 1 };
  });
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

async function open() {
  fireEvent.click(screen.getByRole("button", { name: "Add executables" }));
  return screen.findByRole("dialog", { name: "Review executables" });
}

function candidate(name: string) {
  return screen.getByRole<HTMLInputElement>("checkbox", {
    name: new RegExp(name),
  });
}

it("starts unselected and submits only the eligible subset after confirmation", async () => {
  const changed = vi.fn();
  render(<BulkAdd disabled={false} changed={changed} />);
  await open();
  const confirm = screen.getByRole<HTMLButtonElement>("button", {
    name: "Add selected games",
  });
  expect(confirm.disabled).toBe(true);
  expect(
    screen
      .getAllByRole<HTMLInputElement>("checkbox")
      .every((check) => !check.checked),
  ).toBe(true);
  expect(screen.getByText("D:\\Games\\second.exe")).toBeTruthy();
  expect(candidate("Already Added").disabled).toBe(true);
  expect(candidate("Unavailable Game").disabled).toBe(true);
  fireEvent.click(candidate("Second Adventure"));
  expect(confirm.disabled).toBe(false);
  expect(changed).not.toHaveBeenCalled();
  expect(invoke).toHaveBeenCalledExactlyOnceWith("bulk_add_prepare", undefined);
  fireEvent.click(confirm);
  await screen.findByText("Added 1 game.");
  expect(invoke).toHaveBeenNthCalledWith(2, "bulk_add_confirm", {
    request: { token: "native-preview", selectedIds: [1] },
  });
  expect(changed).toHaveBeenCalledOnce();
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("dismisses a native picker cancellation without showing a preview or sending a write", async () => {
  vi.mocked(invoke).mockResolvedValueOnce(null);
  const changed = vi.fn();
  render(<BulkAdd disabled={false} changed={changed} />);
  const trigger = screen.getByRole<HTMLButtonElement>("button", {
    name: "Add executables",
  });
  fireEvent.click(trigger);
  await waitFor(() => expect(trigger.disabled).toBe(false));
  expect(invoke).toHaveBeenCalledExactlyOnceWith("bulk_add_prepare", undefined);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(changed).not.toHaveBeenCalled();
});

it("cancels a reviewed token, leaves the library alone and returns focus", async () => {
  const changed = vi.fn();
  render(<BulkAdd disabled={false} changed={changed} />);
  const dialog = await open();
  fireEvent.click(candidate("First Adventure"));
  fireEvent(dialog, new Event("cancel", { cancelable: true }));
  expect(invoke).toHaveBeenNthCalledWith(2, "bulk_add_cancel", {
    token: "native-preview",
  });
  expect(invoke).toHaveBeenCalledTimes(2);
  expect(changed).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(
    screen.getByRole("button", { name: "Add executables" }),
  );
});

it("discards a stale confirmation and requires an unselected fresh review", async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "bulk_add_prepare") return structuredClone(preview);
    if (command === "bulk_add_confirm")
      throw { code: "CONFLICT", message: "Stale preview" };
  });
  const changed = vi.fn();
  render(<BulkAdd disabled={false} changed={changed} />);
  await open();
  fireEvent.click(candidate("First Adventure"));
  fireEvent.click(screen.getByRole("button", { name: "Add selected games" }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "preview is stale",
  );
  expect(
    screen.queryByRole("button", { name: "Add selected games" }),
  ).toBeNull();
  expect(changed).not.toHaveBeenCalled();
  fireEvent.click(
    screen.getByRole("button", { name: "Choose executables again" }),
  );
  await screen.findByText("First Adventure");
  expect(candidate("First Adventure").checked).toBe(false);
});

it("reports a write failure without falsely refreshing or reporting success", async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "bulk_add_prepare") return structuredClone(preview);
    if (command === "bulk_add_confirm")
      throw { code: "DATABASE", message: "Write failed" };
  });
  const changed = vi.fn();
  render(<BulkAdd disabled={false} changed={changed} />);
  await open();
  fireEvent.click(candidate("First Adventure"));
  fireEvent.click(screen.getByRole("button", { name: "Add selected games" }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "Could not confirm",
  );
  expect(screen.queryByText(/Added \d/)).toBeNull();
  expect(changed).not.toHaveBeenCalled();
});

it("discards a preview that resolves after navigation", async () => {
  let complete!: (value: BulkPreview) => void;
  vi.mocked(invoke).mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        complete = resolve;
      }),
  );
  const view = render(<BulkAdd disabled={false} changed={vi.fn()} />);
  fireEvent.click(screen.getByRole("button", { name: "Add executables" }));
  view.unmount();
  await act(async () => {
    complete(preview);
  });
  expect(invoke).toHaveBeenNthCalledWith(2, "bulk_add_cancel", {
    token: "native-preview",
  });
  expect(screen.queryByRole("dialog")).toBeNull();
});
