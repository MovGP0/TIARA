import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { TinaImportAction } from "../src/tina-import/types";
import { mockTauri } from "./fixtures/tauri";

async function start(page: Page)
{
  await mockTauri(page, ({ document, analysis }) =>
  {
    const calls: TinaImportAction[] = [];
    const library = { installed: false, totalModels: 0, categories: [], groups: [] };
    const choice = { name: "TINA 15", hint: "D:/TINA 15", available: true };
    const browsed = { name: "TINA 14", hint: "D:/TINA 14", available: true };
    const info = { session: 8, installations: [choice], browsed: null };
    let browsing = 0;
    let imported = false;
    Object.assign(window, { isTauri: true, __tinaImportCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return library; }
        if (command === "reload_library")
        {
          Object.assign(window, { __tinaLibraryReloaded: args.mode === null });
          return { library, document, message: "TINA libraries reloaded." };
        }
        if (command !== "tina_library_import") { return document; }
        const action = args.action as TinaImportAction;
        calls.push(action);
        switch (action.type)
        {
          case "open": return { type: "dialog", info, browseSelected: false };
          case "browse": return ++browsing === 1
            ? { type: "dialog", info, browseSelected: false }
            : { type: "dialog", info: { ...info, browsed }, browseSelected: true };
          case "import":
            if (!action.includeExamples) { throw new Error("Cannot read catalogue D:/TINA 14"); }
            if (imported) { return { type: "nothingToCopy" }; }
            imported = true;
            return { type: "copied", count: 4 };
          case "close": return { type: "closed" };
        }
      },
    } });
  }, { document: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
}

async function openTinaImportFromFile(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Import"]').hover();
  await page.getByRole("menuitem", { name: "Import TINA Libraries and Designs...", exact: true }).click();
  return page.getByRole("dialog", { name: "Select Tina folder", exact: true });
}

test("TINA-FOLDER-INSTALL-001 and TINA-FOLDER-GO-001 import on an empty sheet and offer the owned log", async function opensTinaMigrationDialog({ page })
{
  await start(page);
  const dialog = await openTinaImportFromFile(page);
  const earlier = dialog.getByLabel("Earlier TINA installation");
  const go = dialog.getByRole("button", { name: "Go!", exact: true });
  await expect(go).toBeDisabled();
  await earlier.selectOption("0");
  await expect(go).toBeEnabled();
  const browse = dialog.getByRole("button", { name: "Browse…" });
  await browse.click();
  await expect(earlier).toHaveValue("0");
  await browse.click();
  await expect(earlier).toHaveValue("1");
  await expect(earlier.getByRole("option", { name: "TINA 14" })).toHaveCount(1);
  await go.click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot read catalogue");
  await dialog.getByRole("checkbox", { name: "Include Examples and Designs" }).check();
  await go.click();
  const completed = page.getByRole("dialog", { name: "Library import complete" });
  await expect(completed.getByRole("status")).toContainText("4 files copied");
  await completed.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(completed).toHaveCount(0);
  const actions = await page.evaluate(() => (window as unknown as { __tinaImportCalls: TinaImportAction[] }).__tinaImportCalls);
  expect(actions).toContainEqual({ type: "import", session: 8, selection: 1, includeExamples: true });
  expect(actions.at(-1)).toEqual({ type: "close", session: 8, openLog: true });
  expect(await page.evaluate(() => (window as unknown as { __tinaLibraryReloaded?: boolean }).__tinaLibraryReloaded)).toBe(true);
  await expect(page.locator("[data-part-id]")).toHaveCount(0);
});

test("TINA-FOLDER-CANCEL-001 closes from Escape before any copy", async ({ page }) =>
{
  await start(page);
  const dialog = await openTinaImportFromFile(page);
  await dialog.getByLabel("Earlier TINA installation").selectOption("0");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  const actions = await page.evaluate(() => (window as unknown as { __tinaImportCalls: TinaImportAction[] }).__tinaImportCalls);
  expect(actions).toEqual([{ type: "open" }, { type: "close", session: 8, openLog: false }]);
});
