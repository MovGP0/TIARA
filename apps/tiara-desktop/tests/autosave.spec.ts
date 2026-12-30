import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import type { RecoveryEntry } from "../src/autosave/RecoveryDialog";
import type { SchematicEditorOptions } from "../src/editor-options/EditorOptionsDialog";
import type { PcbView } from "../src/pcb-design/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const copies: RecoveryEntry[] = [
  { id: "v1", name: "Divider.tsm", source: "D:/Circuits/Divider.tsm", kind: "schematic",
    savedAt: Date.UTC(2026, 8, 24, 10, 5), interrupted: false },
  { id: "pcb", name: "Divider.tiara-pcb", source: "D:/Boards/Divider.tiara-pcb", kind: "board",
    savedAt: Date.UTC(2026, 8, 24, 10, 12), interrupted: true },
  { id: "v2", name: "Divider.tsm", source: "D:/Circuits/Divider.tsm", kind: "schematic",
    savedAt: Date.UTC(2026, 8, 24, 10, 15), interrupted: true },
];

async function start(page: Page, entries: RecoveryEntry[] = [])
{
  await mockTauri(page, ({ entries, snapshot, analysis }) =>
  {
    let options: SchematicEditorOptions = { acBaseFunction: "sine", renumberOnPaste: false, savePictureAsGif: true,
      autosaveMinutes: 5, autosaveHistory: 5, bomHeadings: ["Brand", "Cost", "", ""] };
    const calls: Record<string, unknown>[] = [];
    Object.assign(window, { isTauri: true, autosaveCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "schematic_editor_options") { return structuredClone(options); }
        if (command === "set_schematic_editor_options")
        {
          calls.push(args);
          options = structuredClone(args.options as SchematicEditorOptions);
          return;
        }
        if (command === "autosave_history") { return entries; }
        if (command === "recover_autosave")
        {
          calls.push(args);
          if (args.id === "v1") { throw new Error("Autosave file no longer exists."); }
          if (args.id === "pcb")
          {
            const board: PcbView = {
              session: "board-4", revision: 1, name: "Recovered board",
              layout: { width: 60, height: 32, parts: [], tracks: [] },
              setup: { width: 60, height: 32, unit: "mm", template: false, autoPlace: true, autoRoute: false },
              template: null, dirty: true, canUndo: false, canRedo: false, message: null, issues: [], projects: [], footprints: [],
            };
            return { type: "board", board };
          }
          return { type: "schematic", document: { ...snapshot, documentId: "copy", interactiveOwner: "sheet-2",
            name: "Recovered divider", modified: true } };
        }
        return snapshot;
      },
    } });
  }, { entries, snapshot: { ...emptySnapshot, interactiveOwner: "sheet-1", documentId: "original" }, analysis: emptyAnalysis });
  await page.goto("/");
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { autosaveCalls: Record<string, unknown>[] }).autosaveCalls);
}

async function editorOptions(page: Page)
{
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="mnEditorOptions"]').click();
  return page.getByRole("dialog", { name: "Editor Options" });
}

async function history(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="recover-autosave"]').click();
  return page.getByRole("dialog", { name: "Recover autosave" });
}

test("TSC compression defaults on and changes only after accepting Editor Options", async ({ page }) =>
{
  await start(page);
  const options = await editorOptions(page);
  const search = options.getByRole("searchbox");
  const compress = options.getByRole("checkbox", { name: "Compress TSC project files" });
  await search.fill("tsc zlib");
  await search.press("Enter");
  await expect(compress).toBeFocused();
  await expect(compress).toBeChecked();
  await compress.uncheck();
  await options.getByRole("button", { name: "Cancel" }).click();
  expect(await calls(page)).toEqual([]);
  await editorOptions(page);
  await expect(compress).toBeChecked();
  await compress.uncheck();
  await options.getByRole("button", { name: "OK" }).click();
  await editorOptions(page);
  await expect(compress).not.toBeChecked();
  await compress.check();
  await options.getByRole("button", { name: "OK" }).click();
  await expect(options).toBeHidden();
  const changes = await calls(page);
  expect(changes).toHaveLength(2);
  expect(changes[0]).toMatchObject({ options: { compressTsc: false, savePictureAsGif: true } });
  expect(changes[1]).toMatchObject({ options: { compressTsc: true, autosaveHistory: 5 } });
});

test("startup restore is opt-in and cancelling it leaves the saved choice intact", async ({ page }) =>
{
  await start(page);
  const options = await editorOptions(page);
  const search = options.getByRole("searchbox");
  await search.fill("resume tabs");
  const resume = options.getByRole("checkbox", { name: "Continue where you left off" });
  await search.press("Enter");
  await expect(resume).toBeFocused();
  await expect(resume).not.toBeChecked();
  await resume.check();
  await options.getByRole("button", { name: "Cancel" }).click();
  expect(await calls(page)).toEqual([]);
  await editorOptions(page);
  await expect(resume).not.toBeChecked();
  await resume.check();
  await options.getByRole("button", { name: "OK" }).click();
  await editorOptions(page);
  await expect(resume).toBeChecked();
  await resume.uncheck();
  await options.getByRole("button", { name: "Cancel" }).click();
  await editorOptions(page);
  await expect(resume).toBeChecked();
  await resume.uncheck();
  await options.getByRole("button", { name: "OK" }).click();
  await expect(options).toBeHidden();
  const changes = await calls(page);
  expect(changes).toHaveLength(2);
  expect(changes[0]).toMatchObject({ options: { resumeWorkspace: true, autosaveMinutes: 5 } });
  expect(changes[1]).toMatchObject({ options: { resumeWorkspace: false, autosaveMinutes: 5 } });
});

test("autosave options cancel, validate and retain a disabled interval with its history depth", async ({ page }) =>
{
  await start(page);
  const dialog = await editorOptions(page);
  const interval = dialog.getByLabel("Interval (minutes)");
  const depth = dialog.getByLabel("Copies per document");
  await expect(interval).toHaveValue("5");
  await expect(depth).toHaveValue("5");
  await interval.fill("30");
  await depth.fill("9");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await editorOptions(page);
  await expect(interval).toHaveValue("5");
  await expect(depth).toHaveValue("5");
  const save = dialog.getByRole("button", { name: "OK" });
  await interval.fill("1441");
  await save.click();
  await expect(interval).toBeFocused();
  await interval.fill("0");
  await depth.fill("0");
  await save.click();
  await expect(depth).toBeFocused();
  expect(await calls(page)).toEqual([]);
  await depth.fill("12");
  await save.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([{ options: { acBaseFunction: "sine", renumberOnPaste: false, savePictureAsGif: true,
    autosaveMinutes: 0, autosaveHistory: 12, bomHeadings: ["Brand", "Cost", "", ""] } }]);
  await editorOptions(page);
  await expect(interval).toHaveValue("0");
  await expect(depth).toHaveValue("12");
});

test("interrupted history offers the newest interrupted copy first and can be reopened after cancel", async ({ page }) =>
{
  await start(page, copies);
  const dialog = page.getByRole("dialog", { name: "Recover autosave" });
  await expect(dialog.getByRole("radio")).toHaveCount(3);
  await expect(dialog.getByRole("radio").first()).toBeChecked();
  await expect(dialog.getByRole("radio").first()).toHaveAccessibleName(/Divider.tsm.*Interrupted session/);
  await expect(dialog.getByRole("radio").nth(1)).toHaveAccessibleName(/PCB board/);
  await expect(dialog.getByText("Save As")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([]);
  await history(page);
  await expect(dialog.getByRole("radio").first()).toBeChecked();
});

test("manual recovery retries a failed copy and opens a separate schematic", async ({ page }) =>
{
  await start(page, copies.map(entry => ({ ...entry, interrupted: false })));
  const dialog = await history(page);
  const open = dialog.getByRole("button", { name: "Open copy" });
  await dialog.getByRole("radio").last().check();
  await open.click();
  await expect(dialog.getByRole("alert")).toContainText("no longer exists");
  await dialog.getByRole("radio").first().check();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await open.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([{ id: "v1", owner: "sheet-1" }, { id: "v2", owner: "sheet-1" }]);
  await expect(page.getByText(/Recovered divider/).first()).toBeVisible();
});

test("board recovery opens the PCB editor", async ({ page }) =>
{
  await start(page, copies);
  const dialog = page.getByRole("dialog", { name: "Recover autosave" });
  await dialog.getByRole("radio", { name: /PCB board/ }).check();
  await dialog.getByRole("button", { name: "Open copy" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("region", { name: "PCB Design" })).toBeVisible();
  expect(await calls(page)).toEqual([{ id: "pcb", owner: "sheet-1" }]);
});

test("empty recovery closes and an autosave failure is visible", async ({ page }) =>
{
  await start(page);
  const dialog = await history(page);
  await expect(dialog.getByText(/No autosave copies/)).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Open copy" })).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await page.evaluate(() => (window as unknown as {
    __TAURI_INTERNALS__: { invoke: (command: string, args: object) => Promise<void> };
  }).__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "tiara:autosave-error", payload: "Could not autosave Divider.tsm." }));
  await expect(page.getByText("Could not autosave Divider.tsm.")).toBeVisible();
});
