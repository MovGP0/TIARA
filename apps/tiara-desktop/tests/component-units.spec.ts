import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page)
{
  const parts: Snapshot["parts"] = [
    ["R", "4.7k"], ["C", "22u"], ["L", "5m"], ["I", "0.01"], ["V", "-3"], ["R", "1meg"],
    ["R", "10 kΩ"], ["C", "2F"], ["D", "1N4007"], ["V", "PULSE(0 1 0 1n 1n 1 2)"], ["R", "{Rload}"],
  ].map(([kind, value], id) => ({ id: id + 1, kind, value, label: kind + (id + 1),
    at: { x: 8 + 14 * (id % 4), y: 8 + 10 * Math.floor(id / 4) }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }));
  const snapshot = { ...emptySnapshot, documentId: "view-units", parts };
  await mockTauri(page, ({ snapshot, analysis }) =>
  {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "schematic_editor_options") { return { acBaseFunction: "sine", autosaveMinutes: 5, autosaveHistory: 5,
        renumberOnPaste: false, savePictureAsGif: false }; }
      if (command === "set_schematic_editor_options" && Reflect.get(window, "rejectSettings")) { throw new Error("Cannot save preferences"); }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "open_print_preview") { return {
        session: "units", document: snapshot,
        page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } },
      }; }
      if (command === "layout_print_preview") { return { revision: "layout", left: 10, top: 10, scale: 0.6 }; }
      return structuredClone(snapshot);
    } } });
  }, { snapshot, analysis: emptyAnalysis });
  await page.goto("/");
}

async function view(page: Page, command: string)
{
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-editor"]').click();
  return page.locator('[data-command-id="' + command + '"]');
}

test("Units annotates bare component quantities on the sheet and print page without changing source text", async ({ page }) =>
{
  await open(page);
  const values = page.locator(".schematic .part-value");
  await expect(values.first()).toHaveText("4.7k");
  const units = await view(page, "mnAppendUnitToLabel");
  await expect(units).toHaveAttribute("aria-checked", "false");
  await units.click();
  const annotated = ["4.7 kΩ", "22 µF", "5 mH", "0.01 A", "-3 V", "1 MΩ", "10 kΩ", "2F", "1N4007", "PULSE(0 1 0 1n 1n 1 2)", "{Rload}"];
  await expect(values).toHaveText(annotated);
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnPrintPreview"]').click();
  const print = page.getByRole("dialog", { name: "Print Preview" });
  await expect(print.locator(".part-value")).toHaveText(annotated);
  await print.getByRole("button", { name: "Close Print Preview" }).click();
  await expect(print).toHaveCount(0);
  await (await view(page, "mnAppendValueToLabel")).click();
  await expect(values.first()).toBeHidden();
  await view(page, "mnAppendUnitToLabel");
  await expect(units).toBeDisabled();
  await expect(units).toHaveAttribute("aria-checked", "false");
  await page.locator('[data-command-id="mnAppendValueToLabel"]').click();
  await expect(values.first()).toHaveText("4.7k");
});

test("settings search finds controls by keyword and preserves staged choices between categories", async ({ page }) =>
{
  await open(page);
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.press("Control+,");
  const options = page.getByRole("dialog", { name: "Editor Options" });
  const search = options.getByRole("searchbox", { name: "Search settings" });
  await expect(search).toBeFocused();
  await search.fill("backup copies");
  const history = options.getByLabel("Copies per document");
  await expect(options.locator("[data-search-match]")).toHaveCount(1);
  await search.press("Enter");
  await expect(history).toBeFocused();
  await history.fill("0");
  await history.press("Control+f");
  await expect(search).toBeFocused();
  await search.fill("BOM");
  await expect(options.getByLabel("Parameter #3")).toBeVisible();
  await expect(history).toHaveCount(0);
  await options.getByRole("button", { name: "Apply" }).click();
  await expect(options.getByRole("alert")).toContainText("100 autosave copies");
  await history.fill("12");
  await search.fill("vhdl font");
  await expect(options.getByLabel("Editor font")).toBeVisible();
  await search.fill("no-results-here");
  await expect(options.getByText("No matching settings")).toBeVisible();
  await search.press("Escape");
  await expect(search).toHaveValue("");
  await expect(history).toHaveValue("12");
  await search.fill("component");
  await search.press("ArrowDown");
  await expect(options.getByRole("button", { name: /Schematic display/ })).toHaveAttribute("aria-current", "true");
  await search.press("ArrowDown");
  await expect(options.getByRole("button", { name: /Editing/ })).toHaveAttribute("aria-current", "true");
  await search.press("Escape");
  await search.press("Escape");
  await expect(options).toHaveCount(0);
});

test("editor options stage display changes until saved and share them with View and print preview", async ({ page }) =>
{
  await open(page);
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const options = page.getByRole("dialog", { name: "Editor Options" });
  const check = (name: string) => options.getByRole("checkbox", { name, exact: true });
  const button = (name: string) => options.getByRole("button", { name, exact: true });
  await sheet.press("Control+,");
  await check("Units").check();
  await check("Labels").uncheck();
  await button("Cancel").click();
  await expect(sheet.locator(".part-label").first()).toHaveText("R1");
  await expect(sheet.locator(".part-value").first()).toHaveText("4.7k");
  await sheet.press("Control+,");
  await check("Labels").uncheck();
  await check("Units").check();
  await page.evaluate(() => Reflect.set(window, "rejectSettings", true));
  await button("OK").click();
  await expect(options.getByRole("alert")).toContainText("Cannot save preferences");
  await expect(sheet.locator(".part-value").first()).toHaveText("4.7k");
  await page.evaluate(() => Reflect.set(window, "rejectSettings", false));
  await button("Apply").click();
  await expect(options.getByRole("status")).toHaveText("Saved");
  await check("Values").uncheck();
  await expect(options.getByRole("checkbox", { name: /Units/ })).toBeDisabled();
  await button("Cancel").click();
  await page.reload();
  await expect(sheet.locator(".part-value").first()).toHaveText("4.7 kΩ");
  await expect(sheet.locator(".part-label")).toHaveCount(0);
  await expect(await view(page, "mnAppendUnitToLabel")).toHaveAttribute("aria-checked", "true");
  await page.locator('[data-command-id="mnShowLabels"]').click();
  await sheet.press("Control+,");
  await expect(check("Labels")).toBeChecked();
  await check("Values").uncheck();
  await button("OK").click();
  await expect(sheet.locator(".part-value")).toHaveCount(0);
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnPrintPreview"]').click();
  const preview = page.getByRole("dialog", { name: "Print Preview" });
  await expect(preview.locator(".part-label").first()).toHaveText("R1");
  await expect(preview.locator(".part-value")).toHaveCount(0);
});
