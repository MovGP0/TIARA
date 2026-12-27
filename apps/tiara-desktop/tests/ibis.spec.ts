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
        { name: "Demo", pins: [{ number: "1", signal: "OUT", model: "TX" }, { number: "2", signal: "BUS", model: "TRI" }] },
        { name: "Line", pins: [{ number: "1", signal: "LOAD", model: "Split" }, { number: "2", signal: "PAD", model: "TERM" }] },
        { name: "Bus", pins: [{ number: "1", signal: "BUS", model: "IO" }] },
      ],
      models: [["DRIVER", "3-state"], ["RX", "Input"], ["FAST", "Input"], ["TX", "Output"],
        ["TRI", "3-state"], ["Split", "Terminator"], ["TERM", "Terminator"], ["IO", "I/O"]],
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
            if (spec.model === "DRIVER") { throw new Error("Missing [Ramp] for 3-state driver."); }
            if (spec.corner === "minimum")
            {
              await new Promise<void>(resolve => Object.assign(window, { releaseInspection: resolve }));
              throw new Error("No minimum corner.");
            }
            const base = { ground: 0, power: 3, resistance: 0, inductance: 0, capacitance: 0, dieCapacitance: 0 };
            if (spec.component === "Demo" || spec.component === "Bus") {
              const io = spec.model === "IO";
              return { ...base, kind: "driver", inverting: false, enableActiveHigh: io ? true : spec.model === "TRI" ? false : null,
                bidirectional: io, inputLow: io ? 0.8 : null, inputHigh: io ? 2 : null,
                resistance: io ? 10 : 0, dieCapacitance: io ? 2e-12 : 0,
                groundClamp: null, powerClamp: null, riseSeconds: 1.3863e-9, fallSeconds: 2.7726e-9, loadOhms: 50 };
            }
            if (spec.component === "Line") {
              const common = { ...base, kind: "terminator", groundReference: null };
              return spec.model === "Split"
                ? { ...common, resistance: 2, inductance: 1e-9, capacitance: 2e-12, dieCapacitance: 3e-12,
                  packageOnly: false, rgnd: 100, rpower: 200, rac: 50, cac: 10e-12 }
                : { ...common, power: null, resistance: 0.005, inductance: 2e-9, capacitance: 1e-12,
                  packageOnly: true, rgnd: null, rpower: null, rac: null, cac: null };
            }
            return { kind: "receiver", ground: 0, power: spec.model === "FAST" ? 3.3 : null, inputLow: 0.8, inputHigh: 2,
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

const dialog = (page: Page) => page.getByRole("dialog", { name: "Import IBIS model" });
const place = (page: Page) => dialog(page).getByRole("button", { name: /^Place (receiver|model|driver|terminator)$/ });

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
  await expect(panel.getByRole("combobox", { name: "Model", exact: true })).toHaveValue("1");
  await panel.getByRole("combobox", { name: "Model", exact: true }).selectOption("2");
  await panel.getByLabel("Process corner").selectOption("maximum");
  await expect(panel).toContainText("Supply · 3.3 V");
  await expect(panel).toContainText("Fast receiver");
  await screenshot(page, "receiver");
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

async function screenshot(page: Page, device: string)
{
  const path = process.env.TIARA_TEXT_SCREENSHOTS;
  if (path) { await dialog(page).screenshot({ path: path + "/ibis-" + device + ".png" }); }
}

test("preview driver timing, then select and stage active-low three-state control", async ({ page }) =>
{
  await open(page);
  await (await entry(page)).click();
  const panel = dialog(page);
  await panel.getByLabel("Component").selectOption({ label: "Demo" });
  await expect(panel).toContainText("Ramp test load");
  await expect(panel).toContainText("50 Ω");
  await expect(panel.getByText("EN", { exact: true })).toHaveCount(0);
  await panel.getByLabel("Pin and signal").selectOption({ label: "2 · BUS" });
  await expect(panel).toContainText("Active low");
  await expect(panel).toContainText("Set EN to 1 V for high impedance");
  await screenshot(page, "driver");
  await panel.getByRole("button", { name: "Place driver" }).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect(await calls(page, "stage_ibis_receiver")).toEqual([{ spec: {
    token: "ibis-1", component: "Demo", pin: "2", model: "TRI", corner: "typical",
  } }]);
});

test("show only the declared termination network and terminals", async ({ page }) =>
{
  await open(page);
  await (await entry(page)).click();
  const panel = dialog(page);
  await panel.getByLabel("Component").selectOption({ label: "Line" });
  await expect(panel).toContainText("200 Ω");
  await expect(panel).toContainText("10 pF");
  await screenshot(page, "terminator");
  await panel.getByLabel("Pin and signal").selectOption({ label: "2 · PAD" });
  await expect(panel).toContainText("package parasitics only");
  await expect(panel.getByText("HI", { exact: true })).toHaveCount(0);
  await expect(panel).not.toContainText("Rpower");
  await panel.getByRole("button", { name: "Place terminator" }).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect(await calls(page, "stage_ibis_receiver")).toEqual([{ spec: {
    token: "ibis-1", component: "Line", pin: "2", model: "TERM", corner: "typical",
  } }]);
});

test("an I/O buffer shows both input thresholds and driver controls on the same pin", async ({ page }) =>
{
  await open(page);
  await (await entry(page)).click();
  const panel = dialog(page);
  await panel.getByLabel("Component").selectOption({ label: "Bus" });
  await expect(panel).toContainText("Active high");
  await expect(panel).toContainText("Set EN to 0 V to receive on SIG");
  await expect(panel).toContainText("800 mV");
  await expect(panel).toContainText("Input high");
  await expect(panel).toContainText("Ramp test load");
  await screenshot(page, "io");
  await panel.getByRole("button", { name: "Place I/O buffer" }).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect(await calls(page, "stage_ibis_receiver")).toEqual([{ spec: {
    token: "ibis-1", component: "Bus", pin: "1", model: "IO", corner: "typical",
  } }]);
});
