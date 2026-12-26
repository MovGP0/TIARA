import { test, expect, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { NetlistEditorAction } from "../src/netlist-editor/types";
import type { PeriodicReport } from "../src/netlist-editor/PeriodicAnalysis";
import { mockTauri } from "./fixtures/tauri";

const rc = "Charge\nV1 in 0 5\nR1 in out 1k\nC1 out 0 1u\n.end";
const ac = "Tone\nV1 in 0 SIN(0 4 1k)\nR1 in out 1k\nR2 out 0 1k\n.tran 1u 1m\n.end";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty, ac, rc }) =>
  {
    const snapshot = { ...empty, format: "tsm", access: "edit", name: "Circuit", documentId: "a", interactiveOwner: "a:[]",
      documents: [{ id: "a", name: "Circuit", modified: false }] };
    const info = { session: "one", revision: 1, generation: 1, pendingAction: null, openReady: false, warningsVisible: true,
      fileName: "edited.cir", modified: false, readOnly: false, text: "Untouched\n.end", selectionMode: "normal",
      selection: { start: 0, end: 0 }, search: { open: false, replaceOpen: false, options: {}, replaceOptions: {} } };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (method: string, args: Record<string, unknown> = {}) =>
      {
        if (method === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
        if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (method !== "netlist_editor_dialog") { return snapshot; }
        const action = args.action as NetlistEditorAction;
        if (action.type !== "change") { return { ...info }; }
        if (action.session !== info.session || action.revision !== info.revision) { throw new Error("Stale revision"); }
        const command = action.command;
        info.revision++;
        if (command.type === "text") { info.text = command.text; info.modified = true; return { ...info }; }
        if (command.type !== "analyze" || command.request.family !== "periodic") { throw new Error("Unexpected analysis"); }
        if (command.text !== info.text || command.generation !== info.generation || !info.modified) { throw new Error("Wrong draft"); }
        const settings = command.request.settings;
        const { kind } = settings;
        const success = (data: PeriodicReport) => ({ ...info, compilation: { success: true, message: kind, transfer: { type: "periodic", data } } });
        const setup = success({ ...settings, outputs: [], result: null });
        if (info.text.startsWith("Replaced")) { return { ...setup, generation: info.generation + 1 }; }
        if (info.text.startsWith("Invalid")) { return { ...info, compilation: { success: false, message: "Invalid edited element." } }; }
        if (kind === "steadyState")
        {
          if (info.text !== rc) { throw new Error("Expected the edited RC network."); }
          if (!settings.steady) { return setup; }
          const draft = settings.steady;
          if (draft.values[2] !== "30m" || draft.transientControl !== "zeroInitialValues" || draft.integrationMethod !== "gear"
            || draft.integrationOrder !== 2 || !draft.drawExcitation) { throw new Error("Incorrect steady-state controls"); }
          const rows = [0, 0.001, 0.01, 0.03].map(t => [t, 5 * (1 - Math.exp(-t / 0.001)), 5]);
          return success({ ...settings, outputs: [], result: { columns: ["time", "V(out)", "V(in)"], rows, start: 0, stop: 0.03, thdPercent: null } });
        }
        const outputs = ["V(in)", "V(out)"];
        const interval = { start: 0, stop: 0.001 };
        if (kind === "fourierSeries")
        {
          if (info.text !== ac.replace(".tran 1u 1m\n", "")) { throw new Error("Expected no .TRAN"); }
          if (!settings.transient) { return setup; }
          if (settings.transient.endDisplay !== "1m" || settings.series?.harmonics !== 2 || settings.series.format !== "sineCosine"
            || settings.series.baseFrequency !== "1k") { throw new Error("Incorrect Fourier series controls"); }
          const output = settings.series.output || outputs[0];
          const rows = [[0, 0, 0], [1000, 0, output === outputs[0] ? 4 : 2], [2000, 0, 0]];
          return success({ ...settings, series: { ...settings.series, output }, outputs, result: {
            ...interval, thdPercent: 0, columns: ["Frequency [Hz]", "Cosine [V]", "Sine [V]"], rows } });
        }
        if (info.text !== ac || settings.transient) { throw new Error("Expected the edited .TRAN"); }
        const spectrum = settings.spectrum ?? { output: "V(out)", start: "", stop: "", samples: 4096,
          mode: "spectralDensity", window: "uniform", phaseCorrection: true };
        const density = spectrum.mode === "spectralDensity";
        if (!density && (spectrum.samples !== 256 || spectrum.phaseCorrection || spectrum.window !== "hanning"))
        { throw new Error("Incorrect spectrum controls"); }
        return success({ ...settings, spectrum, outputs, result: { ...interval, thdPercent: null,
          columns: ["Frequency [Hz]", density ? "Complex magnitude [V/Hz]" : "Complex magnitude [V]", "Phase [deg]"],
          rows: [[0, 0, 0], [1000, density ? 0.001 : 1, -90], [2000, 0, 0]] } });
      }
    } });
  }, { empty: emptySnapshot, ac, rc });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSPiceEditor"]').click();
});

async function invoke(page: Page, id: string, text: string)
{
  await page.getByLabel("Netlist source", { exact: true }).fill(text);
  await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
  if (id.startsWith("MIFourier")) { await page.locator('[data-command-id="MIFourier"]').hover(); }
  await page.locator('[data-command-id="' + id + '"]').click();
}

test("Fourier Series samples a draft without .TRAN and recomputes only for the selected output", async ({ page }) =>
{
  await invoke(page, "MIFourierSeries", ac.replace(".tran 1u 1m\n", ""));
  const dialog = page.getByRole("dialog", { name: "Fourier Series" });
  await dialog.getByLabel("Base frequency (Hz)").fill("1k");
  await dialog.getByLabel("Last harmonic").fill("2");
  await dialog.getByLabel("Coefficients").selectOption("sineCosine");
  await dialog.getByRole("button", { name: "Run" }).click();
  await expect(dialog.getByRole("columnheader", { name: "Sine [V]", exact: true })).toBeVisible();
  const amplitude = dialog.getByRole("row").nth(2).getByRole("cell").last();
  await expect(amplitude).toHaveText("4");
  await dialog.getByLabel("Output").selectOption("V(out)");
  await expect(dialog.getByRole("table")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Run" }).click();
  await expect(amplitude).toHaveText("2");
  await expect(dialog).toContainText("THD · 0%");
  await dialog.getByRole("button", { name: "Curves" }).click();
  await dialog.getByLabel("Quantity").selectOption("2");
  await expect(dialog.getByRole("img", { name: "Sine [V]" })).toBeVisible();
});

test("Fourier Spectrum honors authored timing and reopens phase and scaling controls", async ({ page }) =>
{
  await invoke(page, "MIFourierSpectrum", ac);
  const dialog = page.getByRole("dialog", { name: "Fourier Spectrum" });
  await expect(dialog.getByRole("img", { name: "Complex magnitude [V/Hz]" })).toBeVisible();
  await expect(dialog.getByLabel("Transient end (s)")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Table" }).click();
  await expect(dialog.getByRole("columnheader", { name: "Complex magnitude [V/Hz]" })).toBeVisible();
  await dialog.getByLabel("Scaling").selectOption("spectrum");
  await dialog.getByLabel("Sample count").selectOption("256");
  await dialog.getByLabel("FFT window").selectOption("hanning");
  await dialog.getByLabel("Phase correction").uncheck();
  await dialog.getByRole("button", { name: "Run" }).click();
  await dialog.getByRole("button", { name: "Table" }).click();
  await expect(dialog.getByRole("columnheader", { name: "Complex magnitude [V]" })).toBeVisible();
  await expect(dialog.getByRole("cell", { name: "-90", exact: true })).toBeVisible();
});

test("Steady State Solver sends the edited RC network and initial conditions to a time plot", async ({ page }) =>
{
  await invoke(page, "MISteadyStateSolver", rc);
  const dialog = page.getByRole("dialog", { name: "Steady State Solver" });
  await dialog.getByLabel("Final checking time (s)").fill("30m");
  await dialog.getByLabel("Integration").selectOption("gear");
  await dialog.getByLabel("Draw excitation").check();
  await dialog.getByRole("button", { name: "Run" }).click();
  await expect(dialog.getByRole("img", { name: "V(out) [V]" })).toBeVisible();
  await dialog.getByLabel("Quantity").selectOption("2");
  await dialog.getByRole("button", { name: "Table" }).click();
  await expect(dialog.getByRole("columnheader", { name: "V(out) [V]" })).toBeVisible();
  await expect(dialog.getByRole("cell", { name: "0.03", exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByLabel("Netlist source", { exact: true })).toHaveValue(rc);
});

for (const id of ["MIFourierSeries", "MIFourierSpectrum", "MISteadyStateSolver"])
{
  test(id + " rejects invalid drafts and replies from a replacement document", async ({ page }) =>
  {
    await invoke(page, id, "Invalid\nR1 a 0 invalid\n.end");
    await expect(page.getByText("Invalid edited element.")).toBeVisible();
    await invoke(page, id, "Replaced\nV1 in 0 2\nR1 in 0 1k\n.end");
    await expect(page.getByText(/result does not belong to this editor revision/)).toBeVisible();
    await expect(page.locator("dialog.netlist-periodic")).toHaveCount(0);
  });
}
