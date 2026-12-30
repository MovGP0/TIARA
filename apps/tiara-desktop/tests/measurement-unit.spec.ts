import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page)
{
  await mockTauri(page, ({ snapshot, analysis }) => {
    let unit = "mm";
    const edits: unknown[] = [];
    const margins = { left: 12.7, top: 25.4, right: 12.7, bottom: 25.4 };
    function paper() {
      return { setup: { paper: "Letter", orientation: "Portrait", margins: { ...margins } },
        papers: [{ paper: "Letter", widthMm: 215.9, heightMm: 279.4 }], orientations: ["Portrait"],
        printableWidthMm: 215.9 - margins.left - margins.right, printableHeightMm: 279.4 - margins.top - margins.bottom };
    }
    Object.assign(window, { isTauri: true, marginChanges: edits, __TAURI_INTERNALS__: {
      invoke: async (name: string, args: { options: { measurementUnit: string };
        change: { edge: keyof typeof margins; value: string; unit: string } }) => {
        if (name === "analysis_status") { return analysis; }
        if (name === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (name === "schematic_editor_options") { return { measurementUnit: unit, acBaseFunction: "sine",
          renumberOnPaste: false, savePictureAsGif: false, autosaveMinutes: 5, autosaveHistory: 5 }; }
        if (name === "set_schematic_editor_options") {
          if (Reflect.get(window, "failSave")) { throw new Error("Cannot write preferences"); }
          unit = args.options.measurementUnit;
          return;
        }
        if (name === "page_setup") { return paper(); }
        if (name === "change_page_setup") {
          const { edge, value, unit } = args.change;
          edits.push(args.change);
          margins[edge] = Number(value) * (unit === "inch" ? 25.4 : 1);
          return paper();
        }
        return snapshot;
      },
    } });
  }, { analysis: emptyAnalysis, snapshot: { ...emptySnapshot, documentId: "units", parts: [
    { id: 1, kind: "R", label: "R1", value: "1k", at: { x: 9, y: 8 }, rotation: "None", mirrored: false,
      hidden: false, locked: false, pins: [] },
  ] } });
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.hover({ position: { x: 120, y: 84 } });
  await expect(page.locator(".coordinates")).toHaveText("X 6 Y 3");
  return sheet;
}

async function setup(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="PrintSetup"]').click();
  return page.getByRole("dialog", { name: "Page Setup" });
}

test("unit changes preserve grid coordinates and paper, and convert edited margins exactly once", async ({ page }) =>
{
  const sheet = await open(page);
  const position = page.locator(".sheet-position");
  await expect(position).toHaveText("X 25.4 Y 12.7 mm");
  const original = await page.getByTestId("world").getAttribute("transform");
  const options = page.getByRole("dialog", { name: "Editor Options" });
  await sheet.press("Control+,");
  await options.getByRole("searchbox").fill("measurement units");
  await expect(options.locator("[data-search-match]")).toHaveCount(1);
  await options.getByRole("searchbox").press("Enter");
  await expect(options.getByRole("radio", { name: "Inches" })).toBeFocused();
  await expect(options.getByRole("radio", { name: "Millimetres" })).toBeChecked();
  await options.getByRole("radio", { name: "Inches" }).check();
  await options.getByRole("button", { name: "OK" }).click();
  await expect(position).toHaveText("X 1 Y 0.5 in");
  await expect(page.locator(".coordinates")).toHaveText("X 6 Y 3");
  await expect(page.getByTestId("world")).toHaveAttribute("transform", original!);
  const dialog = await setup(page);
  await expect(dialog.getByRole("option", { name: "Letter (8.5 × 11 in)" })).toHaveCount(1);
  await expect(dialog.getByLabel("Top margin (in)")).toHaveValue("1");
  await expect(dialog.getByLabel("Left margin (in)")).toHaveValue("0.5");
  await expect(dialog.locator(".page-setup-summary")).toContainText("7.5 × 9 in");
  await dialog.getByLabel("Left margin (in)").fill("0.25");
  await expect(dialog.locator(".page-setup-summary")).toContainText("7.75 × 9 in");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await sheet.press("Control+,");
  await options.getByRole("radio", { name: "Millimetres" }).check();
  await options.getByRole("button", { name: "OK" }).click();
  await setup(page);
  await expect(dialog.getByLabel("Left margin (mm)")).toHaveValue("6.35");
  await expect(dialog.getByLabel("Top margin (mm)")).toHaveValue("25.4");
  expect(await page.evaluate(() => Reflect.get(window, "marginChanges"))).toEqual([
    { type: "margin", edge: "left", value: "0.25", unit: "inch" },
  ]);
});

test("cancelled and failed unit changes do not affect page setup", async ({ page }) =>
{
  const sheet = await open(page);
  const options = page.getByRole("dialog", { name: "Editor Options" });
  for (const fail of [false, true])
  {
    await sheet.press("Control+,");
    await options.getByRole("radio", { name: "Inches" }).check();
    if (fail)
    {
      await page.evaluate(() => Reflect.set(window, "failSave", true));
      await options.getByRole("button", { name: "Apply" }).click();
      await expect(options.getByText("Cannot write preferences")).toBeVisible();
    }
    await options.getByRole("button", { name: "Cancel" }).click();
    await expect(options).toBeHidden();
  }
  await expect((await setup(page)).getByLabel("Left margin (mm)")).toHaveValue("12.7");
  expect(await page.evaluate(() => Reflect.get(window, "marginChanges"))).toEqual([]);
});
