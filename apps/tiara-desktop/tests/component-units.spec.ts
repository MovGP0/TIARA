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
