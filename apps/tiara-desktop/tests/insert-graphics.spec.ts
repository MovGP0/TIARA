import { expect, test, type Page } from "@playwright/test";
import mainUi from "../src/reference/main-ui.json" with { type: "json" };
import { emptySnapshot } from "../src/types";
import type { SheetPicture } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

interface ReferenceItem { id?: string; label?: string; shortcut?: string }
interface Call { command: string; args: Record<string, unknown> }
type Mode = "picture" | "cancel" | "error";

/** Find a recovered menu entry by its original command ID. */
function searchJson(value: unknown, id: string): ReferenceItem | undefined
{
  if (Array.isArray(value)) { return value.map((item) => searchJson(item, id)).find(Boolean); }
  if (value && typeof value === "object")
  {
    const item = value as ReferenceItem & Record<string, unknown>;
    if (item.id === id && typeof item.label === "string") { return item; }
    return Object.values(item).map((child) => searchJson(child, id)).find(Boolean);
  }
  return undefined;
}

const reference = searchJson(mainUi, "mnGraphics");
const UNSUPPORTED = "UnsupportedGraphics: C:\\Pictures\\scan.tif is not a picture TIARA can insert.";

/**
 * Three empty sheets: two editable, one opened for inspection only. The native
 * picker is replaced by a mode switch; everything else goes through the real UI.
 */
async function openWorkbench(page: Page)
{
  await mockTauri(page, ({ empty, unsupported }) =>
  {
    const tabs = [
      { id: "document-1", name: "Graphics sheet", modified: false },
      { id: "document-2", name: "Second sheet", modified: false },
      { id: "document-3", name: "Locked sheet", modified: false },
    ];
    const access = ["edit", "edit", "inspect"];
    const placed: Record<string, SheetPicture[]> = { "document-1": [], "document-2": [], "document-3": [] };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const clipboard: string[] = [];
    const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jC90AAAAASUVORK5CYII=";
    let active = 0;
    let staged = 0;
    let nextId = 20;
    let selected: number[] = [];
    let mode = "picture";
    const pending = (id: number): SheetPicture => ({ id, x: 0, y: 0, width: 8, height: 6,
      inset: 0, borderWidth: 0, background: null, border: null, media: "metafile" });
    const owner = () => `${tabs[active].id}:[]`;
    const snapshot = () => ({ ...empty, format: "tsc", access: access[active], name: tabs[active].name,
      documentId: tabs[active].id, interactiveOwner: owner(), documents: tabs,
      pictures: placed[tabs[active].id], selected, canUndo: placed[tabs[active].id].length > 0 });
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      write: async () => { clipboard.push("write"); },
      writeText: async () => { clipboard.push("writeText"); },
      read: async () => { clipboard.push("read"); return []; },
      readText: async () => { clipboard.push("readText"); return ""; },
    } });
    for (const event of ["copy", "cut", "paste"]) { document.addEventListener(event, () => clipboard.push(`${event}-event`), true); }
    Object.assign(window, { isTauri: true, __calls: calls, __clipboard: clipboard,
      __setGraphicsMode: (next: string) => { mode = next; },
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (/clipboard|copy/i.test(command)) { clipboard.push(command); }
        switch (command)
        {
          case "activate_document":
            active = tabs.findIndex((tab) => tab.id === args.id);
            selected = [];
            return snapshot();
          case "insert_graphics":
            calls.push({ command, args });
            if (args.owner !== owner()) { throw new Error("StaleSchematic: The schematic changed before the picture was inserted."); }
            if (access[active] !== "edit") { throw new Error("ReadOnlySchematic: This schematic cannot be edited."); }
            if (mode === "cancel") { return null; }
            if (mode === "error") { throw new Error(unsupported); }
            return { ...snapshot(), pendingPicture: pending(++staged) };
          case "schematic_picture_preview":
            calls.push({ command, args });
            return Uint8Array.from(atob(png), (byte) => byte.charCodeAt(0)).buffer;
          case "discard_schematic_picture":
            calls.push({ command, args });
            return;
          case "place_schematic_picture":
          {
            calls.push({ command, args });
            const at = args.at as { x: number; y: number };
            if (args.owner !== owner() || args.id !== staged) { throw new Error("StalePlacement: The picture is no longer pending."); }
            const picture = { ...pending(nextId++), x: at.x, y: at.y };
            placed[tabs[active].id].push(picture);
            selected = [picture.id];
            return snapshot();
          }
          case "edit":
          {
            calls.push({ command, args });
            const action = args.edit as { type: string; id?: number | null };
            if (["copy", "cut", "paste"].includes(action.type)) { clipboard.push(`edit:${action.type}`); }
            if (action.type === "select") { selected = action.id == null ? [] : [action.id]; }
            return snapshot();
          }
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          default: return snapshot();
        }
      } } });
  }, { empty: emptySnapshot, unsupported: UNSUPPORTED });
  await page.goto("/");
  await expect(page.getByRole("tab", { name: "Graphics sheet" })).toBeVisible();
}

async function calls(page: Page, command?: string)
{
  const all = await page.evaluate(() => (window as unknown as { __calls: Call[] }).__calls);
  return command ? all.filter((call) => call.command === command) : all;
}

async function clipboard(page: Page)
{
  return page.evaluate(() => (window as unknown as { __clipboard: string[] }).__clipboard);
}

async function setMode(page: Page, mode: Mode)
{
  await page.evaluate((next) => (window as unknown as { __setGraphicsMode: (mode: string) => void }).__setGraphicsMode(next), mode);
}

async function openGraphicsItem(page: Page)
{
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  const item = page.getByRole("menu", { name: "Insert", exact: true }).locator('[data-command-id="mnGraphics"]');
  await expect(item).toBeVisible();
  return item;
}

async function insertFromMenu(page: Page)
{
  const before = (await calls(page, "insert_graphics")).length;
  const item = await openGraphicsItem(page);
  await expect(item).toBeEnabled();
  await item.click();
  await expect.poll(async () => (await calls(page, "insert_graphics")).length).toBe(before + 1);
  await expect(page.getByRole("menu")).toHaveCount(0);
}

function sheetParts(page: Page)
{
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  return { sheet, preview: sheet.locator("[data-picture-placement]"), placed: sheet.locator("[data-picture-id]") };
}

test("Insert Graphics is the recovered menu entry, enabled on an empty editable sheet", async ({ page }) =>
{
  expect(reference?.label).toBe("Graphics...");
  expect(reference?.shortcut).toBe("Ctrl+G");
  await openWorkbench(page);
  const item = await openGraphicsItem(page);
  await expect(item.locator(".menu-caption")).toHaveText("Graphics...");
  await expect(item.locator("kbd")).toHaveText("Ctrl+G");
  await expect(item).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  expect(await calls(page, "insert_graphics")).toEqual([]);
});

test("the menu stages a real picture preview that is placed and selected with one click", async ({ page }) =>
{
  await openWorkbench(page);
  const { sheet, preview, placed } = sheetParts(page);
  await insertFromMenu(page);
  expect(await calls(page, "insert_graphics")).toEqual([{ command: "insert_graphics", args: { owner: "document-1:[]" } }]);

  await expect(preview.locator("image")).toHaveAttribute("href", /^data:image\/png;base64,/);
  await expect(preview.locator("image")).toHaveAttribute("width", "96");
  await expect(preview.getByText("Picture unavailable")).toHaveCount(0);
  await expect(placed).toHaveCount(0);
  await expect.poll(() => calls(page, "schematic_picture_preview"))
    .toContainEqual(expect.objectContaining({ args: expect.objectContaining({ owner: "document-1:[]", id: 1, pending: true }) }));

  await sheet.hover({ position: { x: 168, y: 120 } });
  await expect(preview).toHaveAttribute("transform", "translate(120 72)");
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(preview).toHaveCount(0);
  await expect(placed).toHaveCount(1);
  const picture = sheet.locator("[data-picture-id='20']");
  await expect(picture).toHaveAttribute("transform", "translate(120 72)");
  await expect(picture).toHaveAttribute("data-picture-selected", "true");
  await expect(picture.locator("image")).toHaveAttribute("href", /^data:image\/png;base64,/);
  await expect(picture.getByText("Picture unavailable")).toHaveCount(0);
  expect(await calls(page, "place_schematic_picture")).toEqual([
    { command: "place_schematic_picture", args: { owner: "document-1:[]", id: 1, at: { x: 10, y: 6 } } },
  ]);
  expect(await calls(page, "discard_schematic_picture")).toEqual([]);

  // The pointer is back to selection: another click places nothing more.
  await sheet.click({ position: { x: 300, y: 200 } });
  expect(await calls(page, "place_schematic_picture")).toHaveLength(1);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await clipboard(page)).toEqual([]);
});

test("Ctrl+G inserts graphics and Escape discards the pending picture", async ({ page }) =>
{
  await openWorkbench(page);
  const { sheet, preview, placed } = sheetParts(page);
  await sheet.focus();
  await page.keyboard.press("Control+g");
  await expect.poll(() => calls(page, "insert_graphics")).toEqual([{ command: "insert_graphics", args: { owner: "document-1:[]" } }]);
  await expect(preview.locator("image")).toHaveAttribute("href", /^data:image\/png;base64,/);
  await sheet.hover({ position: { x: 168, y: 120 } });
  await expect(preview).toHaveAttribute("transform", "translate(120 72)");

  await page.keyboard.press("Escape");
  await expect(preview).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_schematic_picture"))
    .toEqual([{ command: "discard_schematic_picture", args: { owner: "document-1:[]", id: 1 } }]);
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(placed).toHaveCount(0);
  expect(await calls(page, "place_schematic_picture")).toEqual([]);

  // A second shortcut stages a fresh picture which can still be placed.
  await sheet.focus();
  await page.keyboard.press("Control+g");
  await expect(preview).toBeVisible();
  await sheet.hover({ position: { x: 168, y: 120 } });
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(sheet.locator("[data-picture-id='20']")).toHaveAttribute("data-picture-selected", "true");
  expect(await calls(page, "place_schematic_picture")).toEqual([
    { command: "place_schematic_picture", args: { owner: "document-1:[]", id: 2, at: { x: 10, y: 6 } } },
  ]);
  expect(await calls(page, "discard_schematic_picture")).toHaveLength(1);
  expect(await clipboard(page)).toEqual([]);
});

test("cancelling the native picker is silent and the command can be retried", async ({ page }) =>
{
  await openWorkbench(page);
  const { sheet, preview, placed } = sheetParts(page);
  await setMode(page, "cancel");
  await insertFromMenu(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(preview).toHaveCount(0);
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(placed).toHaveCount(0);
  expect(await calls(page, "schematic_picture_preview")).toEqual([]);
  expect(await calls(page, "place_schematic_picture")).toEqual([]);
  expect(await calls(page, "discard_schematic_picture")).toEqual([]);

  await sheet.focus();
  await page.keyboard.press("Control+g");
  await expect.poll(async () => (await calls(page, "insert_graphics")).length).toBe(2);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(preview).toHaveCount(0);

  await setMode(page, "picture");
  await insertFromMenu(page);
  await expect(preview).toBeVisible();
  await sheet.hover({ position: { x: 168, y: 120 } });
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(sheet.locator("[data-picture-id='20']")).toHaveAttribute("transform", "translate(120 72)");
  expect((await calls(page, "insert_graphics")).map(({ args }) => args)).toEqual(Array(3).fill({ owner: "document-1:[]" }));
  expect(await clipboard(page)).toEqual([]);
});

test("a named native error is reported, nothing is staged and a retry succeeds", async ({ page }) =>
{
  await openWorkbench(page);
  const { sheet, preview, placed } = sheetParts(page);
  await setMode(page, "error");
  await insertFromMenu(page);
  await expect(page.getByRole("alert")).toContainText("UnsupportedGraphics");
  await expect(page.getByRole("alert")).toContainText("is not a picture TIARA can insert");
  await expect(preview).toHaveCount(0);
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(placed).toHaveCount(0);
  expect(await calls(page, "place_schematic_picture")).toEqual([]);

  await setMode(page, "picture");
  await insertFromMenu(page);
  await expect(preview.locator("image")).toHaveAttribute("href", /^data:image\/png;base64,/);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await sheet.hover({ position: { x: 168, y: 120 } });
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(placed).toHaveCount(1);
  expect(await calls(page, "place_schematic_picture")).toEqual([
    { command: "place_schematic_picture", args: { owner: "document-1:[]", id: 1, at: { x: 10, y: 6 } } },
  ]);
  expect(await clipboard(page)).toEqual([]);
});

test("switching tabs discards a pending picture and later inserts follow the active owner", async ({ page }) =>
{
  await openWorkbench(page);
  const { sheet, preview, placed } = sheetParts(page);
  await insertFromMenu(page);
  await expect(preview).toBeVisible();

  await page.getByRole("tab", { name: "Second sheet" }).click();
  await expect(preview).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_schematic_picture"))
    .toEqual([{ command: "discard_schematic_picture", args: { owner: "document-1:[]", id: 1 } }]);
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(placed).toHaveCount(0);
  expect(await calls(page, "place_schematic_picture")).toEqual([]);

  await sheet.focus();
  await page.keyboard.press("Control+g");
  await expect.poll(async () => (await calls(page, "insert_graphics")).at(-1)?.args).toEqual({ owner: "document-2:[]" });
  await expect(preview).toBeVisible();
  await expect.poll(() => calls(page, "schematic_picture_preview"))
    .toContainEqual(expect.objectContaining({ args: expect.objectContaining({ owner: "document-2:[]", id: 2, pending: true }) }));
  await sheet.hover({ position: { x: 168, y: 120 } });
  await sheet.click({ position: { x: 168, y: 120 } });
  await expect(sheet.locator("[data-picture-id='20']")).toHaveAttribute("data-picture-selected", "true");
  expect(await calls(page, "place_schematic_picture")).toEqual([
    { command: "place_schematic_picture", args: { owner: "document-2:[]", id: 2, at: { x: 10, y: 6 } } },
  ]);

  // The placed picture belongs to the second sheet only.
  await page.getByRole("tab", { name: "Graphics sheet" }).click();
  await expect(placed).toHaveCount(0);
  await page.getByRole("tab", { name: "Second sheet" }).click();
  await expect(sheet.locator("[data-picture-id='20']")).toBeVisible();
  expect(await calls(page, "discard_schematic_picture")).toHaveLength(1);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await clipboard(page)).toEqual([]);
});

test("Insert Graphics is unavailable from menu and shortcut on a sheet that cannot be edited", async ({ page }) =>
{
  await openWorkbench(page);
  const { sheet, preview } = sheetParts(page);
  await page.getByRole("tab", { name: "Locked sheet" }).click();
  const item = await openGraphicsItem(page);
  await expect(item).toBeDisabled();
  await item.click({ force: true });
  await page.keyboard.press("Escape");
  await sheet.focus();
  await page.keyboard.press("Control+g");
  await expect(preview).toHaveCount(0);
  expect(await calls(page, "insert_graphics")).toEqual([]);

  // Returning to an editable sheet enables the command again.
  await page.getByRole("tab", { name: "Graphics sheet" }).click();
  await insertFromMenu(page);
  expect((await calls(page, "insert_graphics")).map(({ args }) => args)).toEqual([{ owner: "document-1:[]" }]);
  await expect(preview).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});
