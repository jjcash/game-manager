// SPDX-License-Identifier: GPL-3.0-or-later
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { LibraryExchange } from "./LibraryExchange";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const rows = [
  {
    index: 0,
    title: "First game",
    installations: 1,
    profiles: 1,
    eligible: true,
  },
  {
    index: 1,
    title: "Existing game",
    installations: 1,
    profiles: 1,
    eligible: false,
  },
  {
    index: 2,
    title: "Third game",
    installations: 1,
    profiles: 1,
    eligible: true,
  },
];
const preview = { token: "12", rows, offset: 0, total: 3, eligible: 2 };
const choose = () =>
  fireEvent.click(screen.getByRole("button", { name: "Choose library file" }));
const confirm = () =>
  screen.getByRole("button", { name: "Import selected games" });

beforeEach(() => {
  vi.mocked(invoke).mockReset().mockResolvedValue(undefined);
});
afterEach(cleanup);

it("starts with an empty selection and confirms only the selected eligible game", async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "library_exchange_prepare") return preview;
    if (command === "library_exchange_confirm") return 1;
  });
  render(<LibraryExchange />);
  choose();
  const third = await screen.findByRole<HTMLInputElement>("checkbox", {
    name: /Third game/,
  });
  expect(third.checked).toBe(false);
  expect(confirm()).toHaveProperty("disabled", true);
  expect(
    screen.getByRole("checkbox", { name: /Existing game/ }),
  ).toHaveProperty("disabled", true);
  fireEvent.click(third);
  fireEvent.click(confirm());
  expect(await screen.findByText("Imported 1 game.")).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("library_exchange_prepare");
  expect(invoke).toHaveBeenCalledWith("library_exchange_confirm", {
    request: { token: "12", selection: { mode: "selected", indices: [2] } },
  });
});

it("handles picker dismissal and discards a cancelled review without confirming", async () => {
  vi.mocked(invoke).mockResolvedValueOnce(null).mockResolvedValueOnce(preview);
  render(<LibraryExchange />);
  choose();
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "Choose library file" }),
    ).toHaveProperty("disabled", false),
  );
  expect(screen.queryByRole("heading", { name: "Review import" })).toBeNull();
  choose();
  fireEvent.click(
    await screen.findByRole("button", { name: "Select all eligible" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Cancel review" }));
  expect(screen.queryByRole("heading", { name: "Review import" })).toBeNull();
  expect(invoke).toHaveBeenCalledWith("library_exchange_cancel", {
    token: "12",
  });
  expect(invoke).not.toHaveBeenCalledWith(
    "library_exchange_confirm",
    expect.anything(),
  );
});

it("invalidates a stale confirmation and requires a new review", async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "library_exchange_prepare") return preview;
    if (command === "library_exchange_confirm")
      throw {
        message:
          "A selected game now matches the library. Review the file again.",
      };
  });
  render(<LibraryExchange />);
  choose();
  fireEvent.click(
    await screen.findByRole("button", { name: "Select all eligible" }),
  );
  fireEvent.click(confirm());
  await screen.findByRole("alert");
  expect(screen.getByRole("alert").textContent).toContain(
    "Review the file again",
  );
  expect(screen.queryByRole("heading", { name: "Review import" })).toBeNull();
});

it("selects all eligible rows across pages and keeps individual exclusions until confirmation", async () => {
  const firstPage = {
    token: "12",
    total: 102,
    eligible: 100,
    offset: 0,
    rows: Array.from({ length: 100 }, (_, index) => ({
      index,
      title:
        index === 0
          ? "First page eligible"
          : index === 1
            ? "First page duplicate"
            : "Fixture " + index,
      installations: 1,
      profiles: 1,
      eligible: index !== 1,
    })),
  };
  const lastPage = {
    ...firstPage,
    offset: 100,
    rows: [
      { ...firstPage.rows[0], index: 100, title: "Last eligible" },
      { ...firstPage.rows[1], index: 101, title: "Last duplicate" },
    ],
  };
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    if (command === "library_exchange_prepare") return firstPage;
    if (command === "library_exchange_page")
      return args && "offset" in args && args.offset === 100
        ? lastPage
        : firstPage;
    if (command === "library_exchange_confirm") return 99;
  });
  render(<LibraryExchange />);
  choose();
  expect(
    await screen.findByText("0 selected · 100 eligible of 102"),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Select all eligible" }));
  expect(screen.getByText("100 selected · 100 eligible of 102")).toBeTruthy();
  const first = screen.getByRole("checkbox", { name: /First page eligible/ });
  expect(first).toHaveProperty("checked", true);
  expect(
    screen.getByRole("checkbox", { name: /First page duplicate/ }),
  ).toHaveProperty("checked", false);
  fireEvent.click(first);
  fireEvent.click(screen.getByRole("button", { name: "Next page" }));
  const last = await screen.findByRole("checkbox", { name: /Last eligible/ });
  expect(last).toHaveProperty("checked", true);
  expect(
    screen.getByRole("checkbox", { name: /Last duplicate/ }),
  ).toHaveProperty("disabled", true);
  fireEvent.click(last);
  expect(screen.getByText("98 selected · 100 eligible of 102")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Previous page" }));
  const returned = await screen.findByRole("checkbox", {
    name: /First page eligible/,
  });
  expect(returned).toHaveProperty("checked", false);
  fireEvent.click(returned);
  expect(screen.getByText("99 selected · 100 eligible of 102")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalledWith(
    "library_exchange_confirm",
    expect.anything(),
  );
  fireEvent.click(confirm());
  expect(await screen.findByText("Imported 99 games.")).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("library_exchange_confirm", {
    request: {
      token: "12",
      selection: { mode: "allEligible", excluded: [100] },
    },
  });
});

it("clears an all-eligible selection to unchecked without discarding the review", async () => {
  vi.mocked(invoke).mockResolvedValueOnce(preview);
  render(<LibraryExchange />);
  choose();
  fireEvent.click(
    await screen.findByRole("button", { name: "Select all eligible" }),
  );
  expect(screen.getByText("2 selected · 2 eligible of 3")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Clear selection" }));
  expect(screen.getByText("0 selected · 2 eligible of 3")).toBeTruthy();
  for (const checkbox of screen.getAllByRole("checkbox"))
    expect(checkbox).toHaveProperty("checked", false);
  expect(confirm()).toHaveProperty("disabled", true);
  fireEvent.click(screen.getByRole("checkbox", { name: /Third game/ }));
  expect(screen.getByText("1 selected · 2 eligible of 3")).toBeTruthy();
});
