import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

function repeatedSheet(): Snapshot
{
  const sheet: Snapshot = {
    ...emptySnapshot, name: "Channels.tsm", documentId: "channels", modified: true, interactiveOwner: "channels:[]",
    documents: [{ id: "original", name: "Original.tsm", modified: true }, { id: "channels", name: "Channels.tsm", modified: true }],
    notices: ["KiCad import placed 3 sheet instances side by side in one editable draft.",
      "Ignored non-electrical annotations on the root sheet."],
    parts: [], symbols: [], wires: [], netNames: [],
  };
  for (const id of [1, 2])
  {
    const x = id === 1 ? 76 : 102;
    sheet.parts.push({ id, label: "R" + id, kind: "R", value: "10k", at: { x, y: 8 }, rotation: "None", mirrored: false,
      hidden: false, locked: false, pins: [{ name: "1", offset: { x: -4, y: 0 } }, { name: "2", offset: { x: 4, y: 0 } }] });
    sheet.symbols.push({ id, name: "Device:R", class: null, available: true, notices: [],
      bounds: { left: -4, top: -0.75, right: 4, bottom: 0.75 },
      primitives: [
        { type: "line", from: { x: -4, y: 0 }, to: { x: -2, y: 0 } },
        { type: "line", from: { x: 2, y: 0 }, to: { x: 4, y: 0 } },
        { type: "shape", mode: "rectangle", from: { x: -2, y: -0.75 }, to: { x: 2, y: 0.75 }, stroke: [0, 0, 0], fill: null, width: 0 },
      ] });
    sheet.wires.push({ id: 2 + id, kind: "Wire", from: { x: x - 10, y: 8 }, to: { x: x - 4, y: 8 } },
      { id: 4 + id, kind: "Wire", from: { x: x + 4, y: 8 }, to: { x: x + 10, y: 8 } });
    sheet.netNames!.push({ wire: 2 + id, name: "VCC", at: { x: x - 10, y: 8 }, visible: true },
      { wire: 4 + id, name: "OUT" + id, at: { x: x + 6, y: 8 }, visible: true });
  }
  return sheet;
}

type Call = { command: string; args: Record<string, unknown> };

async function setup(page: Page, owner = true)
{
  await mockTauri(page, ({ original, imported, analysis }) =>
  {
    let current = original;
    const calls: Call[] = [];
    Object.assign(window, { isTauri: true, requests: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status")
        {
          return { owner: current.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "snapshot") { return structuredClone(current); }
        if (command === "edit" || command === "save_document")
        {
          calls.push({ command, args });
          return structuredClone(current);
        }
        if (command !== "import_kicad_schematic") { return null; }
        calls.push({ command, args });
        if (calls.length === 1) { return null; }
        if (calls.length === 2) { throw new Error("Missing child sheet Channel.kicad_sch"); }
        current = imported;
        return structuredClone(imported);
      },
    } });
  }, { original: {
    ...emptySnapshot, documentId: "original", name: "Original.tsm", modified: true,
    selected: [12], interactiveOwner: owner ? "original:[]" : undefined,
    wires: [{ id: 12, kind: "Wire", from: { x: 4, y: 4 }, to: { x: 20, y: 4 } }],
  } as Snapshot, imported: repeatedSheet(), analysis: emptyAnalysis });
  await page.goto("/");
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
  return () => page.evaluate(() => (window as unknown as { requests: Call[] }).requests);
}

async function entry(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Import"]').hover();
  const menu = page.getByRole("menu", { name: "Import", exact: true });
  await expect(menu.locator('[data-command-id="ImportPSpice"]')).toBeDisabled();
  return menu.getByRole("menuitem", { name: "KiCad schematic…", exact: true });
}

test("KiCad import keeps the original through cancel and errors, then shows the tiled draft and notices", async ({ page }) =>
{
  const calls = await setup(page);
  const item = await entry(page);
  await expect(item).toHaveAccessibleDescription(/root .*kicad_sch.*side by side/);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await item.hover();
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/kicad-import.png" });
  }
  await item.click();
  const request = { command: "import_kicad_schematic", args: { owner: "original:[]" } };
  await expect.poll(calls).toEqual([request]);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.locator('[data-wire-id="12"]')).toHaveClass(/selected/);
  await (await entry(page)).click();
  await expect(page.getByRole("alert")).toContainText("Missing child sheet Channel.kicad_sch");
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator('[data-wire-id="12"]')).toHaveClass(/selected/);
  await (await entry(page)).click();
  await expect(page.getByRole("tab", { name: /Channels/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "false");
  await expect(page.getByLabel("Unsaved changes")).toHaveCount(2);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.locator(".notice")).toContainText("3 sheet instances side by side");
  await expect(page.getByRole("tabpanel", { name: "Output" })).toContainText("Ignored non-electrical annotations");
  await expect(page.locator(".schematic .part-label")).toHaveText(["R1", "R2"]);
  await expect(page.locator(".schematic .net-name").filter({ hasText: "VCC" })).toHaveCount(2);
  await expect(page.locator('.schematic [data-part-id="2"]')).toBeInViewport();
  expect(await calls()).toEqual([request, request, request]);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/kicad-hierarchy.png" });
  }
});

test("KiCad import is disabled without a current owner", async ({ page }) =>
{
  const calls = await setup(page, false);
  await expect(await entry(page)).toBeDisabled();
  expect(await calls()).toEqual([]);
});

test("disabled AI shortcut cannot dispatch Select All while Ctrl+A still works", async ({ page }) =>
{
  const calls = await setup(page);
  await page.locator(".schematic").focus();
  await page.keyboard.press("Control+Shift+a");
  expect(await calls()).toEqual([]);
  await expect(page.locator('[data-wire-id="12"]')).toHaveClass(/selected/);
  await page.keyboard.press("Control+a");
  await expect.poll(calls).toEqual([{ command: "edit", args: { edit: { type: "selectAll" } } }]);
});
