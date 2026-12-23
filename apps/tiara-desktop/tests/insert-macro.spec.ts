import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Mode = "normal" | "cancel" | "bad" | "native";

async function open(page: Page, mode: Mode = "normal")
{
  await mockTauri(page, ({ empty, mode }) =>
  {
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const tabs = [{ id: "a", name: "Circuit", modified: false }];
    const snapshot = { ...empty, format: mode === "native" ? "tsc" : "tsm", access: "edit", interactiveOwner: "a:[]",
      name: "Circuit", documentId: "a", documents: tabs };
    const preview = { part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
      value: "Buf", hidden: false, locked: false, pins: [] }, symbol: { id: 1, name: "Buf", available: true, class: null,
        bounds: { left: 0, top: 0, right: 6, bottom: 3 }, notices: [], primitives: [
          { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 3 }, stroke: [0,0,0], fill: null, width: 1 }] } };
    Object.assign(window, { isTauri: true, __macroCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command.includes("macro")) { calls.push({ command, args }); }
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "begin_insert_macro":
            if (mode === "bad") { throw new Error("Buf.mac is not a valid TIARA macro."); }
            return mode === "cancel" ? null : { token: "insert-1", preview };
          case "place_new_macro": return { ...snapshot, parts: [{ ...preview.part, at: args.at }], symbols: [preview.symbol], selected: [1] };
          default: return snapshot;
        }
      }
    } });
  }, { empty: emptySnapshot, mode });
  await page.goto("/");
}

async function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { __macroCalls: { command: string; args: Record<string, unknown> }[] })
    .__macroCalls.filter(c => c.command === command).map(c => c.args), name);
}

const sheet = (page: Page) => page.getByRole("application", { name: "Schematic sheet" });
const ghost = (page: Page) => page.locator(".pending-macro");

async function insertFromMenu(page: Page)
{
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnMacro"]').click();
}

test("Insert > Macro… previews the picked macro and a click places it selected", async ({ page }) =>
{
  await open(page);
  await insertFromMenu(page);
  await expect(ghost(page)).toBeVisible();
  expect(await calls(page, "begin_insert_macro")).toEqual([{ owner: "a:[]" }]);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
  await sheet(page).click({ position: { x: 200, y: 160 } });
  await expect(ghost(page)).toHaveCount(0);
  await expect(page.locator('[data-part-id="1"]')).toHaveClass(/selected/);
  expect(await calls(page, "place_new_macro")).toEqual([expect.objectContaining({ token: "insert-1" })]);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

test("Ctrl+M opens the picker and Enter places the macro", async ({ page }) =>
{
  await open(page);
  await sheet(page).focus();
  await page.keyboard.press("Control+m");
  await expect(ghost(page)).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(ghost(page)).toHaveCount(0);
  await expect(page.locator('[data-part-id="1"]')).toHaveClass(/selected/);
  expect(await calls(page, "place_new_macro")).toEqual([expect.objectContaining({ token: "insert-1" })]);
});

test("cancelling the picker leaves the sheet unchanged", async ({ page }) =>
{
  await open(page, "cancel");
  await insertFromMenu(page);
  await expect.poll(async () => (await calls(page, "begin_insert_macro")).length).toBe(1);
  await expect(ghost(page)).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await sheet(page).click({ position: { x: 200, y: 160 } });
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

test("an invalid macro file shows the error without a preview", async ({ page }) =>
{
  await open(page, "bad");
  await insertFromMenu(page);
  await expect(page.getByRole("alert")).toContainText("not a valid TIARA macro");
  await expect(ghost(page)).toHaveCount(0);
  await sheet(page).click({ position: { x: 200, y: 160 } });
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("Escape discards the pending macro", async ({ page }) =>
{
  await open(page);
  await insertFromMenu(page);
  await expect(ghost(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ghost(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toEqual([{ token: "insert-1" }]);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("switching tools discards the pending macro", async ({ page }) =>
{
  await open(page);
  await insertFromMenu(page);
  await expect(ghost(page)).toBeVisible();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnShape"]').hover();
  await page.locator('[data-command-id="mnRectangle"]').click();
  await expect(ghost(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toEqual([{ token: "insert-1" }]);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("native sheets disable Insert > Macro… and Ctrl+M", async ({ page }) =>
{
  await open(page, "native");
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await expect(page.locator('[data-command-id="mnMacro"]')).toBeDisabled();
  await page.keyboard.press("Escape");
  await sheet(page).focus();
  await page.keyboard.press("Control+m");
  await expect(ghost(page)).toHaveCount(0);
  expect(await calls(page, "begin_insert_macro")).toHaveLength(0);
});
