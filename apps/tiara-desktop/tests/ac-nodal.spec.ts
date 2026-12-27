import { expect, test } from "@playwright/test";
import type { SchematicEditorOptions } from "../src/editor-options/EditorOptionsDialog";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("nodal menus probe wires and meters, retain frequency and basis, and invalidate readings on edit", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    let frequency = "50";
    let last: "acNodal" | "operatingPoint" | undefined;
    let result: unknown = null;
    let nodalProbePage: string | undefined;
    let resultBasis = "cosine";
    const calls: unknown[] = [];
    const snapshot = { ...empty, documentId: "rc", format: "tsc", access: "edit", canUndo: true, canSolveDraftNodal: true, parts: [
      { id: 1, kind: "VG", label: "VG1", value: "0", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] },
      { id: 3, kind: "Ammeter", label: "AM1", value: "", at: { x: 6, y: 8 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] },
      { id: 4, kind: "PowerMeter", label: "PM1", value: "", at: { x: 12, y: 8 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] },
      { id: 5, kind: "ImpedanceMeter", label: "ZM1", value: "", at: { x: 20, y: 8 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [],
        registry: { code: 98, handler: "TImpedanceMeter", library: "AnaComps.dll" } },
      { id: 6, kind: "VS", label: "Supply", value: "10", at: { x: 32, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false,
        pins: [{ name: "1", offset: { x: 0, y: -3 } }, { name: "2", offset: { x: 0, y: 3 } }] },
    ], wires: [{ id: 2, kind: "Wire", from: { x: 2, y: 2 }, to: { x: 10, y: 2 } }] };
    Object.assign(window, { isTauri: true, __requests: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "analysis_status") { return { sources: ["VG1"], canRepeat: !!last, result, helpAvailable: false, acNodalFrequency: frequency }; }
      if (command === "schematic_editor_options")
      {
        return {
          acBaseFunction: localStorage.getItem("test-ac-base-function") ?? "cosine",
          renumberOnPaste: localStorage.getItem("test-renumber-on-paste") !== "false",
          savePictureAsGif: localStorage.getItem("test-save-picture-as-gif") === "true",
        };
      }
      if (command === "set_schematic_editor_options")
      {
        const options = args.options as SchematicEditorOptions;
        if (typeof options.savePictureAsGif !== "boolean") { throw new Error("savePictureAsGif must be sent as a boolean"); }
        localStorage.setItem("test-ac-base-function", options.acBaseFunction);
        localStorage.setItem("test-renumber-on-paste", String(options.renumberOnPaste));
        localStorage.setItem("test-save-picture-as-gif", String(options.savePictureAsGif));
        return;
      }
      if (command === "analysis_run")
      {
        const request = args.request as { type: "acNodal" | "operatingPoint" | "repeat"; frequency?: string };
        calls.push(request);
        if (request.type === "acNodal")
        {
          if (!Number(request.frequency)) { throw new Error("Frequency must be greater than zero"); }
          frequency = request.frequency!;
        }
        if (request.type !== "repeat") { last = request.type; }
        nodalProbePage = String(calls.length);
        resultBasis = localStorage.getItem("test-ac-base-function") ?? "cosine";
        result = last === "acNodal"
          ? { id: nodalProbePage, title: "AC Nodal Voltages", engine: "Built-in solver", summary: `${frequency} Hz · Voltage [V RMS] · Phase [deg, ${resultBasis} basis]`, domain: "frequency", plots: [], table: { columns: ["frequency", "V(2)", "P(2)"], rows: [[Number(frequency), 0.5, resultBasis === "sine" ? 45 : -45]] } }
          : { id: nodalProbePage, title: "DC operating point", engine: "Built-in solver", summary: "One point", domain: "point", table: { columns: ["V(2)", "I(Supply)"], rows: [[0, -0.02]] } };
        return result;
      }
      if (command === "probe_nodal_voltage")
      {
        const target = args.target as { resultId: string; wire?: number; part?: number };
        if (target.resultId !== nodalProbePage) { throw new Error("Stale probe"); }
        const phase = resultBasis === "sine" ? 45 : -45;
        const reference = { basis: resultBasis, phase, reference: "VG1", relativePhase: -45 };
        if (target.part === 6 && last === "operatingPoint") { return { kind: "dcMeter", meter: "Supply", unit: "A", value: -0.02 }; }
        if (target.part === 3)
        {
          return last === "acNodal"
            ? { kind: "acMeter", meter: "AM1", unit: "A", frequency: Number(frequency), rms: 0.02, peak: 0.0282843, real: 0.02, imaginary: Math.sign(phase) * 0.02, ...reference }
            : { kind: "dcMeter", meter: "AM1", unit: "A", value: -0.03 };
        }
        if (target.part === 4) { return { kind: "acPower", meter: "PM1", frequency: Number(frequency), watts: 0.1, vars: 0.1, voltAmperes: 0.141421, phase: 45, powerFactor: 0.707107 }; }
        if (target.part === 5)
        {
          return last === "acNodal"
            ? { kind: "impedance", meter: "ZM1", frequency: Number(frequency), impedance: { real: 0, imaginary: -20, magnitude: 20, phase: -90 }, admittance: { real: 0, imaginary: 0.05, magnitude: 0.05, phase: 90 } }
            : { kind: "impedance", meter: "ZM1", frequency: null, impedance: null, admittance: { real: 0, imaginary: 0, magnitude: 0, phase: 0 } };
        }
        if (target.wire !== 2) { return null; }
        return last === "acNodal"
          ? { kind: "ac", node: "2", frequency: Number(frequency), rms: 0.5, peak: 0.7071068, real: 0.5, imaginary: Math.sign(phase) * 0.5, ...reference }
          : { kind: "dc", node: "2", voltage: 0 };
      }
      if (command === "edit") { nodalProbePage = undefined; snapshot.format = "tsm"; }
      return structuredClone({ ...snapshot, nodalProbePage });
    } } });
  }, emptySnapshot);
  await page.goto("/");
  async function openNodal()
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="ACAnalysis"]').hover();
    await page.locator('[data-command-id="CalculateNodalVoltages"]').click();
    return page.getByRole("dialog", { name: "AC Nodal Voltages" });
  }
  const dialog = await openNodal();
  const input = dialog.getByLabel("Frequency [Hz]");
  await expect(input).toHaveValue("50");
  await input.fill("0");
  await input.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("Frequency must be greater than zero");
  await input.fill("200");
  await input.press("Enter");
  await expect(dialog).toHaveCount(0);
  const table = page.getByRole("table", { name: "Analysis values" });
  await expect(table.getByRole("columnheader", { name: "P(2)", exact: true })).toBeVisible();
  await expect(table).toContainText("-45");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const probe = page.getByRole("region", { name: "Voltage probe" });
  const reading = probe.getByRole("status");
  async function pick(x: number, y: number)
  {
    const point = await page.getByTestId("world").evaluate((world, { x, y }) =>
    {
      const location = new DOMPoint(x, y).matrixTransform((world as unknown as SVGGElement).getScreenCTM()!);
      return { x: location.x, y: location.y };
    }, { x, y });
    await page.mouse.click(point.x, point.y);
  }
  await expect(sheet).toBeFocused();
  await expect(reading).toContainText("Click a wire or terminal");
  await pick(72, 24);
  await expect(reading).toContainText("0.707107 V peak");
  await expect(reading).toContainText("-45° (cosine basis)");
  await expect(reading).toContainText("-45° relative to VG1");
  await pick(72, 96);
  await expect(reading).toContainText("AM1");
  await expect(reading).toContainText("0.02 A RMS");
  await pick(144, 96);
  await expect(reading).toContainText("PM1");
  await expect(reading).toContainText("0.1 W");
  await expect(reading).toContainText("0.1 var");
  await expect(reading).toContainText("0.141421 VA");
  await expect(reading).toContainText("Power factor 0.707107");
  await pick(240, 96);
  await expect(reading).toContainText("ZM1");
  await expect(reading).toContainText("Z 0 − j20 Ω");
  await expect(reading).toContainText("Y 0 + j0.05 S");
  await pick(240, 36);
  await expect(reading).toHaveText("No electrical node at this point.");

  await openNodal();
  await expect(input).toHaveValue("200");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  await expect(table).toContainText("-45");
  await expect(reading).toContainText("Click a wire or terminal");
  await pick(72, 24);
  await expect(reading).toContainText("0.5 V RMS");
  await sheet.press("Escape");
  await expect(probe).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="DCAnalysis"]').hover();
  await page.locator('[data-command-id="CalculateOperatingPoint"]').click();
  await expect(page.getByText("DC operating point", { exact: false }).first()).toBeVisible();
  await expect(reading).toContainText("voltage source body for current");
  await expect(page.getByRole("tabpanel", { name: "Output" })).toContainText(/I\(Supply\)\s*-0\.020000/);
  await pick(384, 144);
  await expect(reading).toContainText("Supply");
  await expect(reading).toContainText("-0.02 A DC");
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(table.getByRole("columnheader", { name: "I(Supply)", exact: true })).toBeVisible();
  await expect(table).toContainText("-0.02000000");
  await page.getByRole("tab", { name: "Output", exact: true }).click();
  await pick(72, 24);
  await expect(reading).toContainText("0 V DC");
  await pick(72, 96);
  await expect(reading).toContainText("-0.03 A DC");
  await pick(240, 96);
  await expect(reading).toContainText("Open circuit (∞ Ω)");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(probe).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __requests: unknown[] }).__requests)).toEqual([
    { type: "acNodal", frequency: "0" }, { type: "acNodal", frequency: "200" }, { type: "repeat" }, { type: "operatingPoint" },
  ]);
  await expect(await openNodal()).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  const options = page.getByRole("dialog", { name: "Editor Options" });
  async function openEditorOptions()
  {
    await page.getByRole("menuitem", { name: "View", exact: true }).click();
    await expect(page.getByRole("menuitem", { name: "Drawing Preferences...", exact: true })).toBeVisible();
    await page.locator('[data-command-id="mnEditorOptions"]').click();
    await expect(options).toBeVisible();
  }
  await openEditorOptions();
  await expect(options.getByLabel("Cosine", { exact: true })).toBeChecked();
  const renumberOnPaste = options.getByRole("checkbox", { name: "Renumber Components on Paste" });
  await expect(renumberOnPaste).toBeChecked();
  const savePictureAsGif = options.getByRole("checkbox", { name: "Save new bitmap pictures as GIF" });
  await expect(savePictureAsGif).not.toBeChecked();
  await expect(savePictureAsGif).toHaveAccessibleDescription(/raster pictures imported or bitmaps pasted from now on/);
  await expect(savePictureAsGif).toHaveAccessibleDescription(/limited palette/);
  await options.getByLabel("Sine", { exact: true }).check();
  await renumberOnPaste.uncheck();
  await savePictureAsGif.check();
  await options.getByRole("button", { name: "Cancel", exact: true }).click();
  await openEditorOptions();
  await expect(options.getByLabel("Cosine", { exact: true })).toBeChecked();
  await expect(renumberOnPaste).toBeChecked();
  await expect(savePictureAsGif).not.toBeChecked();
  await options.getByLabel("Sine", { exact: true }).check();
  await renumberOnPaste.uncheck();
  await savePictureAsGif.check();
  await options.getByRole("button", { name: "OK", exact: true }).click();
  await expect(options).toHaveCount(0);
  await openNodal();
  await input.press("Enter");
  await expect(table.getByRole("cell", { name: /^45(?:\.0+)?$/ })).toBeVisible();
  await pick(72, 24);
  await expect(reading).toContainText("45° (sine basis)");
  await expect(reading).toContainText("-45° relative to VG1");
  await page.reload();
  await openEditorOptions();
  await expect(options.getByLabel("Sine", { exact: true })).toBeChecked();
  await expect(renumberOnPaste).not.toBeChecked();
  await expect(savePictureAsGif).toBeChecked();
  // Clearing the GIF choice alone keeps the other accepted options.
  await savePictureAsGif.uncheck();
  await options.getByRole("button", { name: "OK", exact: true }).click();
  await expect(options).toHaveCount(0);
  await page.reload();
  await openEditorOptions();
  await expect(options.getByLabel("Sine", { exact: true })).toBeChecked();
  await expect(renumberOnPaste).not.toBeChecked();
  await expect(savePictureAsGif).not.toBeChecked();
});
