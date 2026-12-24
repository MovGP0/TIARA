import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";
import type { IbisDraft, IbisSelection } from "../src/ibis/types";

async function open(page: Page, mode = "normal")
{
  await mockTauri(page, ({ empty, mode }) =>
  {
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const snapshot = { ...empty, format: mode === "native" ? "tsc" : "tsm", access: "edit", interactiveOwner: "a:[]",
      name: "Circuit", documentId: "a", documents: [{ id: "a", name: "Circuit", modified: false }] };
    const draft: IbisDraft = {
      token: "ibis-1", file: "D:/models/example.ibs",
      components: [
        { name: "Buffer", pins: [{ number: "1", signal: "OUT", model: "DRIVER" }, { number: "2", signal: "CLK", model: "RX" }] },
        { name: "Module", pins: [{ number: "A1", signal: "D", model: "RX" }, { number: "B3", signal: "D", model: "BANK" }] },
      ],
      models: [["DRIVER", "3-state"], ["RX", "Input"], ["FAST", "Input"]],
      selectors: [{ name: "BANK", choices: [["DRIVER", "Output"], ["RX", "Standard"], ["FAST", "Fast receiver"]] }],
    };
    const preview = { part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
      value: "RX", hidden: false, locked: false, pins: [] }, symbol: { id: 1, name: "RX", available: true, class: null,
        bounds: { left: 0, top: 0, right: 6, bottom: 3 }, notices: [], primitives: [
          { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 3 }, stroke: [0,0,0], fill: null, width: 1 }] } };
    Object.assign(window, { isTauri: true, __ibis: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        calls.push({ command, args });
        const first = calls.filter(c => c.command === command).length === 1;
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "begin_ibis_import": return mode === "cancel" && first ? null : draft;
          case "inspect_ibis_receiver": {
            const spec = args.spec as IbisSelection;
            if (spec.model === "DRIVER") { throw new Error("Unsupported Model_type '3-state'."); }
            if (spec.corner === "minimum")
            {
              await new Promise<void>(resolve => Object.assign(window, { releaseInspection: resolve }));
              throw new Error("No minimum corner.");
            }
            return { ground: 0, power: spec.model === "FAST" ? 3.3 : null, inputLow: 0.8, inputHigh: 2,
              resistance: 0.04, inductance: 6e-9, capacitance: 1e-12, dieCapacitance: 5e-12 };
          }
          case "stage_ibis_receiver":
            if (mode === "stale") { throw new Error("The IBIS file changed. Import it again."); }
            return preview;
          case "place_new_macro": return { ...snapshot, parts: [{ ...preview.part, at: args.at }], symbols: [preview.symbol], selected: [1] };
          default: return snapshot;
        }
      }
    } });
  }, { empty: emptySnapshot, mode });
  await page.goto("/");
}

async function entry(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.getByRole("menu", { name: "File", exact: true }).locator('[data-command-id="Import"]').click();
  return page.getByRole("menu", { name: "Import", exact: true }).locator('[data-command-id="ImportIbis"]');
}

function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { __ibis: { command: string; args: unknown }[] })
    .__ibis.filter(c => c.command === command).map(c => c.args), name);
}

const dialog = (page: Page) => page.getByRole("dialog", { name: "Import IBIS input" });
const place = (page: Page) => dialog(page).getByRole("button", { name: "Place receiver" });

test("choose physical pin, selector and corner, then place the embedded load once", async ({ page }) =>
{
  await open(page);
  await (await entry(page)).click();
  const panel = dialog(page);
  const pin = panel.getByLabel("Pin and signal");
  await expect(pin).toHaveValue("1");
  await expect(panel).toContainText("40 mΩ");
  await expect(panel).toContainText("6 nH");
  await expect(panel).toContainText("5 pF");
  await expect(panel.getByText("HI", { exact: true })).toHaveCount(0);
  await pin.selectOption("0");
  await expect(panel.getByRole("alert")).toContainText("3-state");
  await expect(place(page)).toBeDisabled();
  await panel.getByLabel("Component").selectOption("1");
  await pin.selectOption({ label: "B3 · D" });
  await expect(panel.getByLabel("Model")).toHaveValue("1");
  await panel.getByLabel("Model").selectOption("2");
  await panel.getByLabel("Process corner").selectOption("maximum");
  await expect(panel).toContainText("Supply · 3.3 V");
  await expect(panel).toContainText("Fast receiver");
  await place(page).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect(await calls(page, "begin_ibis_import")).toEqual([{ owner: "a:[]" }]);
  expect(await calls(page, "stage_ibis_receiver")).toEqual([{ spec: {
    token: "ibis-1", component: "Module", pin: "B3", model: "FAST", corner: "maximum",
  } }]);
  expect(await calls(page, "place_new_macro")).toEqual([]);
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.click({ position: { x: 140, y: 150 } });
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  await sheet.click({ position: { x: 230, y: 130 } });
  expect(await calls(page, "place_new_macro")).toEqual([{ token: "ibis-1", at: expect.any(Object) }]);
});

test("cancel the picker or dialog and retry without leaving a placement", async ({ page }) =>
{
  await open(page, "cancel");
  await (await entry(page)).click();
  await expect.poll(() => calls(page, "begin_ibis_import")).toHaveLength(1);
  await expect(dialog(page)).toHaveCount(0);
  await (await entry(page)).click();
  await expect(place(page)).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toEqual([{ token: "ibis-1" }]);
  await (await entry(page)).click();
  await place(page).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  expect(await calls(page, "place_new_macro")).toEqual([]);
});

test("ignore a late inspection and show a changed file error before placement", async ({ page }) =>
{
  await open(page, "stale");
  await (await entry(page)).click();
  await expect(place(page)).toBeEnabled();
  const corner = dialog(page).getByLabel("Process corner");
  await corner.selectOption("minimum");
  await expect(place(page)).toBeDisabled();
  await page.waitForFunction(() => "releaseInspection" in window);
  await corner.selectOption("maximum");
  await expect(place(page)).toBeEnabled();
  await page.evaluate(() => (window as unknown as { releaseInspection: () => void }).releaseInspection());
  await place(page).click();
  await expect(dialog(page).getByRole("alert")).toContainText("file changed");
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  expect(await calls(page, "place_new_macro")).toEqual([]);
});

test("IBIS import requires an editable TIARA draft", async ({ page }) =>
{
  await open(page, "native");
  await expect(await entry(page)).toBeDisabled();
});
