import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// Each record: kind, stored value, value with Units, host tolerance in percent.
const records: [string, string, string, number | undefined][] = [
  ["R", "4.7k", "4.7 kΩ", 5],
  ["R", "1k", "1 kΩ", 0],
  ["C", "22u", "22 µF", 2.5],
  ["R", "10k", "10 kΩ", undefined],
  ["L", "5m", "5 mH", undefined],
];

async function open(page: Page)
{
  const parts: Snapshot["parts"] = records.map(([kind, value, , tolerancePercent], index) => ({ id: index + 1, kind, value, label: kind + (index + 1),
    at: { x: 8 + 14 * index, y: 8 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [], tolerancePercent }));
  const snapshot: Snapshot = { ...emptySnapshot, documentId: "view-tolerance", format: "tsc", parts };
  await mockTauri(page, ({ snapshot, analysis }) =>
  {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "open_print_preview") { return {
        session: "tolerance", document: snapshot,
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

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Expected label texts: the base value followed by "± n %" only for positive tolerances. */
function labels(units: boolean, tolerance: boolean)
{
  return records.map(([, value, unit, percent]) =>
  {
    const base = escape(units ? unit : value);
    return tolerance && typeof percent === "number" && percent > 0
      ? new RegExp("^" + base + "\\s*±\\s*" + escape(String(percent)) + "\\s*%$")
      : new RegExp("^" + base + "$");
  });
}

test("Tolerance is off by default and toggles without changing Units or Values", async ({ page }) =>
{
  await open(page);
  const values = page.locator(".schematic .part-value");
  await expect(values).toHaveText(labels(false, false));
  const tolerance = await view(page, "mnAppendToleranceToLabel");
  await expect(tolerance).toHaveAttribute("aria-checked", "false");
  await tolerance.click();
  await expect(values).toHaveText(labels(false, true));
  await expect(values.nth(1)).not.toContainText("%");
  await expect(values.nth(3)).not.toContainText("%");
  await expect(values.nth(4)).not.toContainText("%");
  await expect(await view(page, "mnAppendUnitToLabel")).toHaveAttribute("aria-checked", "false");
  await expect(page.locator('[data-command-id="mnAppendValueToLabel"]')).toHaveAttribute("aria-checked", "true");
  await expect(tolerance).toHaveAttribute("aria-checked", "true");
  await tolerance.click();
  await expect(values).toHaveText(labels(false, false));
});

test("Tolerance combines with Units and follows through print preview", async ({ page }) =>
{
  await open(page);
  const values = page.locator(".schematic .part-value");
  await (await view(page, "mnAppendToleranceToLabel")).click();
  await (await view(page, "mnAppendUnitToLabel")).click();
  await expect(values).toHaveText(labels(true, true));
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnPrintPreview"]').click();
  const print = page.getByRole("dialog", { name: "Print Preview" });
  await expect(print.locator(".part-value")).toHaveText(labels(true, true));
  await print.getByRole("button", { name: "Close Print Preview" }).click();
  await expect(print).toHaveCount(0);
  await (await view(page, "mnAppendUnitToLabel")).click();
  await expect(values).toHaveText(labels(false, true));
});

test("Turning Values off disables Tolerance and turning it on again does not restore it", async ({ page }) =>
{
  await open(page);
  const values = page.locator(".schematic .part-value");
  await (await view(page, "mnAppendToleranceToLabel")).click();
  await expect(values).toHaveText(labels(false, true));
  await (await view(page, "mnAppendValueToLabel")).click();
  await expect(values).toHaveCount(0);
  const tolerance = await view(page, "mnAppendToleranceToLabel");
  await expect(tolerance).toBeDisabled();
  await expect(tolerance).toHaveAttribute("aria-checked", "false");
  await page.locator('[data-command-id="mnAppendValueToLabel"]').click();
  await expect(values).toHaveText(labels(false, false));
  await view(page, "mnAppendToleranceToLabel");
  await expect(tolerance).toBeEnabled();
  await expect(tolerance).toHaveAttribute("aria-checked", "false");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnPrintPreview"]').click();
  await expect(page.getByRole("dialog", { name: "Print Preview" }).locator(".part-value")).toHaveText(labels(false, false));
});

test("Tolerance persists across reloads until Values clears the preference", async ({ page }) =>
{
  await open(page);
  await (await view(page, "mnAppendToleranceToLabel")).click();
  const values = page.locator(".schematic .part-value");
  await expect(values).toHaveText(labels(false, true));
  await page.reload();
  await expect(values).toHaveText(labels(false, true));
  await (await view(page, "mnAppendValueToLabel")).click();
  await expect(values).toHaveCount(0);
  await page.reload();
  await expect(await view(page, "mnAppendValueToLabel")).toHaveAttribute("aria-checked", "false");
  await page.locator('[data-command-id="mnAppendValueToLabel"]').click();
  await expect(values).toHaveText(labels(false, false));
});

test("A blocked local store still allows the current session to show tolerance", async ({ page }) =>
{
  await page.addInitScript(() => Object.defineProperty(window, "localStorage", {
    get() { throw new DOMException("Storage unavailable", "SecurityError"); },
  }));
  await open(page);
  await (await view(page, "mnAppendToleranceToLabel")).click();
  await expect(page.locator(".schematic .part-value")).toHaveText(labels(false, true));
});
