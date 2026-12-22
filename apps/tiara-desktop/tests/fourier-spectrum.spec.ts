import { expect, test } from "@playwright/test";
import type { AnalysisOptionsAction, AnalysisOptionsInfo } from "../src/analysis-options/types";
import type { SpectrumSettings } from "../src/fourier-spectrum/FrequencySpectrumDialog";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const snapshot = { ...empty, documentId: "spectrum-document", interactiveOwner: "spectrum-owner",
      parts: [{ id: 1, kind: "V", label: "V1", value: "10", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
    let settings = { startTime: "0", endTime: "1u", minimumFrequency: "0", maximumFrequency: "",
      samples: "4096", window: "uniform", mode: "spectralDensity", scale: "linear", referenceVoltage: "1",
      phaseCorrection: true, diagrams: ["complexAmplitude"], output: "", startingPoint: "calculateOperatingPoint" } as SpectrumSettings;
    const selected = new URLSearchParams(location.search).has("curve");
    const transient = { id: "transient", title: "Existing transient", engine: "Fixture source", summary: "Owned time curve",
      domain: "time", table: { columns: ["time", "V(in)", "V(out)"], rows: [[0, 9, 0], [0.0005, 9, 5], [0.001, 9, 2]] } };
    let result: Record<string, unknown> | null = selected ? transient : null;
    let published = false;
    let session = 0;
    let numericPrecision = 5;
    const status = () => ({ sources: ["V1"], canRepeat: published && !selected, repeatSpectrum: published && !selected, result,
      pages: [
        ...(selected ? [{ id: "transient", name: transient.title, title: transient.title, summary: transient.summary }] : []),
        ...(published ? [{ id: "spectrum", name: "Fourier Spectrum", title: "Fourier Spectrum", summary: "Owned spectrum" }] : []),
      ], helpAvailable: false });
    Object.assign(window, { isTauri: true, calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      switch (command)
      {
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "analysis_status": return status();
        case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", page: null, running: false, busy: false, session: null, notice: null, analysis: status() };
        case "analysis_options_dialog": {
          const action = args.action as AnalysisOptionsAction;
          if (action.type === "open") {
            const info: AnalysisOptionsInfo = {
              session: "analysis-options", options: { numericPrecision, performance: { acceleration: false },
                digital: { glitchControlEnabled: false }, erc: { applyRules: true, warnUnconnectedPins: true, checkUnconnectedWires: true } },
              page: "miscellaneous", pages: [{ value: "miscellaneous", label: "Miscellaneous" }],
              integrationMethod: "trapezoidal", integrationMethods: [{ value: "trapezoidal", label: "Trapezoidal" }],
              integrationOrders: [2], integrationOrder: 2, delayModes: [], delayMode: null, nonlinearSolvers: [],
              nonlinearSolver: null, glitchControlText: "0%", glitchEditorEnabled: false, glitchToggleEnabled: false,
              nonlinearPwlEnabled: false, accelerationControlsEnabled: false, ercGrid: [], ercColumns: [], ercRows: [],
              helpAvailable: false, error: null, advanced: null, runtimeNotice: "",
            };
            return { info, committed: false, document: null };
          }
          if (action.type === "accept") { numericPrecision = action.precision; }
          return { info: null, committed: action.type === "accept", document: null };
        }
        case "open_fourier_spectrum": return selected
          ? { id: `session-${++session}`, settings: { ...settings, endTime: "0.001", output: "V(out)" }, outputs: ["V(out)"], sourceName: "Existing transient · V(out)" }
          : { id: `session-${++session}`, settings, outputs: ["V(1)"] };
        case "run_fourier_spectrum": {
          if (args.session !== `session-${session}`) { throw new Error("Expired Spectrum session"); }
          const draft = args.settings as SpectrumSettings;
          if (draft.maximumFrequency === "9g") { throw new Error("Frequency range exceeds the Nyquist frequency"); }
          if (selected && draft.endTime === "2m") { throw new Error("The source curve does not cover the Fourier sampling interval"); }
          settings = draft;
          published = true;
          result = { id: "spectrum", title: "Fourier Spectrum", engine: "Built-in solver", summary: "Owned spectrum", domain: "frequency",
            table: { columns: ["Frequency [Hz]", `${draft.output} real`, `${draft.output} imaginary`], rows: [[0, 0, 0], [1000, 5, 0]] },
            plots: [{ title: "Phase", xLabel: "Frequency [Hz]", yLabel: "Phase [deg]", logarithmic: false,
              curves: [{ name: draft.output, points: [[0, 0], [1000, 0]] }] }] };
          return status();
        }
        case "change_result_page": {
          if ((args.action as { id: string }).id === "transient") { result = transient; }
          return status();
        }
        case "cancel_fourier_spectrum": return null;
        default: return snapshot;
      }
    } } });
  }, emptySnapshot);
});

test("Analysis Options validates, cancels and submits the Spectrum precision preference", async ({ page }) =>
{
  await page.goto("/");
  const dialog = page.getByRole("dialog", { name: "Analysis Options" });
  const precision = dialog.getByRole("spinbutton", { name: "Numeric precision" });
  const openOptions = async () =>
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="AnalOptions"]').click();
  };
  await openOptions();
  await expect(precision).toHaveValue("5");
  await precision.fill("256");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  expect(await precision.evaluate((field: HTMLInputElement) => field.validity.rangeOverflow)).toBe(true);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();

  await openOptions();
  await expect(precision).toHaveValue("5");
  await precision.fill("4");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const calls = await page.evaluate(() => (window as unknown as { calls: { command: string; args: { action?: AnalysisOptionsAction } }[] }).calls);
  expect(calls.filter(({ command, args }) => command === "analysis_options_dialog" && args.action?.type === "accept"))
    .toMatchObject([{ args: { action: { precision: 4 } } }]);
  await openOptions();
  await expect(precision).toHaveValue("4");
});

test("schematic Fourier Spectrum sends the dialog settings, keeps errors local and owns Repeat", async ({ page }) =>
{
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="FourierAnalysis"]').hover();
  await page.locator('[data-command-id="FourierSpectrum"]').click();
  const dialog = page.getByRole("dialog", { name: "Frequency Spectrum" });
  await expect(dialog.getByLabel("Sampling start time", { exact: true })).toBeFocused();
  await dialog.getByLabel("Sampling end time", { exact: true }).fill("1m");
  await dialog.getByLabel("Maximum frequency", { exact: true }).fill("9g");
  await dialog.getByRole("button", { name: "Run", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Nyquist");
  await expect(page.getByRole("dialog", { name: "Analysis results" })).toHaveCount(0);

  await dialog.getByLabel("Maximum frequency", { exact: true }).fill("4k");
  await dialog.getByLabel("Window function", { exact: true }).selectOption("hamming");
  await dialog.getByLabel("Output", { exact: true }).selectOption("V(1)");
  await dialog.getByLabel("Complex Amplitude", { exact: true }).uncheck();
  await dialog.getByLabel("Phase", { exact: true }).check();
  await dialog.getByRole("button", { name: "Run", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  await expect(results.getByRole("img", { name: "Phase interactive plot" })).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { calls: { command: string; args: unknown }[] }).calls);
  expect(calls.filter(({ command }) => command === "run_fourier_spectrum").at(-1)?.args).toMatchObject({
    session: "session-1", settings: { maximumFrequency: "4k", endTime: "1m", diagrams: ["phase"], window: "hamming", output: "V(1)" },
  });
  await results.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await expect(dialog.getByLabel("Maximum frequency", { exact: true })).toHaveValue("4k");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const commands = await page.evaluate(() => (window as unknown as { calls: { command: string }[] }).calls.map(({ command }) => command));
  expect(commands.filter((command) => command === "open_fourier_spectrum")).toHaveLength(2);
  expect(commands).not.toContain("analysis_run");
});

test("result Spectrum fixes the selected time curve and preserves the source page", async ({ page }) =>
{
  await page.goto("/?curve");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const command = results.getByRole("menuitem", { name: "Fourier Spectrum...", exact: true });
  const openProcess = async () =>
  {
    await results.getByRole("menuitem", { name: "Process", exact: true }).click();
    await results.getByRole("menuitem", { name: "Fourier...", exact: true }).hover();
  };
  await openProcess();
  await expect(command).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await results.getByLabel("Select V(out)", { exact: true }).check();
  await openProcess();
  await command.click();
  const dialog = page.getByRole("dialog", { name: "Frequency Spectrum" });
  await expect(dialog.getByText("Source: Existing transient · V(out)")).toBeVisible();
  await expect(dialog.getByLabel("Output", { exact: true })).toBeDisabled();
  await expect(dialog.getByLabel("Output", { exact: true })).toHaveValue("V(out)");
  await expect(dialog.getByLabel("Calculate operating point", { exact: true })).toBeDisabled();
  await dialog.getByLabel("Sampling end time", { exact: true }).fill("2m");
  await dialog.getByRole("button", { name: "Run", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("does not cover");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(results.getByRole("tab", { name: "Fourier Spectrum", exact: true })).toHaveCount(0);

  await results.getByRole("img", { name: "Existing transient interactive plot" }).click({ button: "right" });
  await results.getByRole("menu", { name: "Selected curve" }).getByRole("menuitem", { name: "Fourier Spectrum..." }).click();
  await expect(dialog.getByLabel("Sampling end time", { exact: true })).toHaveValue("0.001");
  await dialog.getByRole("button", { name: "Run", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(results.getByRole("tab", { name: "Fourier Spectrum", exact: true })).toHaveAttribute("aria-selected", "true");
  await results.getByRole("tab", { name: "Existing transient", exact: true }).click();
  await expect(results.getByLabel("Select V(out)", { exact: true })).toBeChecked();
  const calls = await page.evaluate(() => (window as unknown as { calls: { command: string; args: unknown }[] }).calls);
  expect(calls.filter(({ command }) => command === "open_fourier_spectrum").map(({ args }) => args)).toEqual([
    { source: { pageId: "transient", curve: 1 } }, { source: { pageId: "transient", curve: 1 } },
  ]);
  expect(calls.some(({ command }) => command === "analysis_run")).toBe(false);
});
