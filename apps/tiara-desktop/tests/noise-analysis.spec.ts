import { expect, test, type Page } from "@playwright/test";
import type { AnalysisRun } from "../src/analysis";
import type { NoiseSettings } from "../src/noise-analysis/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, format: "tsm" | "tsc")
{
  await mockTauri(page, ({ snapshot }) =>
  {
    let session = 0;
    let runNumber = 0;
    let settings: NoiseSettings = { startFrequency: "20", endFrequency: "2k", points: "100", signalAmplitude: "1m", diagrams: ["output"] };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const resultPages: AnalysisRun[] = [];
    let result: AnalysisRun | null = null;
    let saved: AnalysisRun | null = null;
    const status = () => ({ sources: ["V1"], canRepeat: runNumber > 0, repeatNoise: runNumber > 0, result, helpAvailable: false,
      pages: resultPages.map((page) => ({ id: page.id, name: page.title, title: page.title, summary: page.summary })) });
    const views = { output: "Output Noise", input: "Input Noise", total: "Total Noise", signalToNoise: "Signal to Noise" };
    Object.assign(window, { isTauri: true, calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      switch (command)
      {
        case "analysis_status": return status();
        case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", page: null, running: false, busy: false, session: null, notice: null, analysis: status() };
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "open_noise_analysis": return { session: `noise-${++session}`, settings, helpAvailable: false };
        case "cancel_noise_analysis": return null;
        case "accept_noise_analysis": {
          const draft = args.settings as NoiseSettings;
          if (draft.endFrequency === "1") { throw new Error("End frequency must be greater than a positive start frequency."); }
          settings = draft;
          return null;
        }
        case "run_noise_analysis": {
          if (document.querySelector("dialog[open]")) { throw new Error("The noise dialog is still open."); }
          ++runNumber;
          for (const [view, title] of Object.entries(views))
          {
            if (!settings.diagrams.includes(view as keyof typeof views)) { continue; }
            const units = view === "signalToNoise" ? "dB" : view === "total" ? "V" : "V/√Hz";
            result = { id: `noise-run-${runNumber}-${view}`, title, domain: "frequency", summary: "2 points",
              noiseAnalysis: { diagram: view as keyof typeof views },
              engine: "Built-in solver", table: { columns: ["Frequency [Hz]", `Out [${units}]`], rows: [[20, 1], [200, 2]] },
              plots: [{ title, xLabel: "Frequency [Hz]", yLabel: `${title} [${units}]`, logarithmic: true,
                curves: [{ name: "Out", points: [[20, 1], [200, 2]] }] }] };
            if (view === "signalToNoise" && result.plots)
            {
              const zero = settings.signalAmplitude === "0";
              // Flat 2 µV/√Hz output spectrum integrated from 20 Hz.
              const frequencies = Array.from({ length: 21 }, (_, i) => 20 * 10 ** (i / 20));
              result.summary = "1 curve over 21 points";
              result.table.rows = frequencies.map(hz => {
                if (hz === 20) { return [hz, zero ? "Undefined" : "+∞"]; }
                return [hz, zero ? "−∞" : 20 * Math.log10(2 / (2e-6 * Math.sqrt(hz - 20)))];
              });
              result.plots[0].curves[0].points = result.table.rows.map(([hz, ratio]) => typeof ratio === "number" ? [hz, ratio] : null);
            }
            resultPages.push(result);
          }
          return status();
        }
        case "change_result_page":
          result = resultPages.find((page) => page.id === (args.action as { id: string }).id) ?? null;
          return status();
        case "export_result": {
          if (!(args instanceof Uint8Array)) { throw new Error("Missing export frame."); }
          const end = 4 + new DataView(args.buffer, args.byteOffset).getUint32(0, true);
          Reflect.set(window, "noiseText", new TextDecoder().decode(args.subarray(end)));
          return null;
        }
        case "save_result_archive":
          saved = resultPages.find((page) => page.id === args.pageId) ?? null;
          return status();
        case "open_result_archive":
          if (!saved?.plots) { throw new Error("Missing saved noise archive."); }
          result = { ...saved, id: "opened-noise", title: "Saved Signal to Noise", domain: "archive", plots: undefined, noiseAnalysis: undefined,
            archive: { plots: structuredClone(saved.plots) } };
          if (result.archive) { result.archive.plots[0].curves[0].points[0] = [20, -100]; }
          resultPages.push(result);
          return status();
        default: return snapshot;
      }
    } } });
  }, { snapshot: { ...emptySnapshot, format, documentId: "noise-document", interactiveOwner: "noise-owner" } });

  await page.goto("/");
}

for (const format of ["tsm", "tsc"] as const)
test(`Noise Analysis on ${format} opens from the menu and shortcut, validates, shows selected results, and repeats`, async ({ page }) =>
{
  await open(page, format);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="Noise"]').click();
  const dialog = page.getByRole("dialog", { name: "Noise Analysis", exact: true });
  await expect(dialog.getByLabel("Start frequency [Hz]")).toHaveValue("20");
  await dialog.getByLabel("Start frequency [Hz]").fill("30");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await page.keyboard.press("Control+Alt+n");
  await expect(dialog.getByLabel("Start frequency [Hz]")).toHaveValue("20");
  await dialog.getByLabel("End frequency [Hz]").fill("1");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("End frequency");
  await dialog.getByLabel("End frequency [Hz]").fill("200");
  for (const label of ["Input Noise", "Total Noise", "Signal to Noise"]) { await dialog.getByLabel(label, { exact: true }).check(); }
  await dialog.getByLabel("S/N signal amplitude").fill("2");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await expect(results.getByRole("tab", { name: "Signal to Noise", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(results.getByRole("note")).toContainText("+∞ dB for zero integrated noise");
  await expect(results.getByRole("img", { name: "Signal to Noise interactive plot" })).toBeVisible();
  if (format === "tsm" && process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await results.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/noise-analysis.png" });
  }
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(results.getByRole("cell", { name: "+∞", exact: true })).toBeVisible();
  await results.getByRole("tab", { name: "Total Noise", exact: true }).click();
  await expect(results.getByRole("img", { name: "Total Noise interactive plot" })).toBeVisible();
  for (const label of ["Output Noise", "Input Noise"]) { await expect(results.getByRole("tab", { name: label, exact: true })).toBeVisible(); }
  await results.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await expect(results.getByRole("tab", { name: "Signal to Noise", exact: true })).toHaveCount(2);
  await results.getByRole("menuitem", { name: "File", exact: true }).click();
  await results.getByRole("menuitem", { name: /^Save As/ }).click();
  await expect(results.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  await results.getByRole("button", { name: "Save", exact: true }).click();
  await expect(results.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  await results.getByRole("menuitem", { name: "File", exact: true }).click();
  await results.getByRole("menuitem", { name: /^Open/ }).click();
  await expect(results.getByRole("tab", { name: "Saved Signal to Noise", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(results.getByRole("note")).toHaveCount(0);
  await expect(results.getByRole("img", { name: "Signal to Noise interactive plot" })).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { calls: { command: string; args: unknown }[] }).calls);
  expect(calls.filter(({ command }) => command === "run_noise_analysis").map(({ args }) => args)).toEqual([
    { session: "noise-2" }, { session: null },
  ]);
  expect(calls.filter(({ command }) => command === "accept_noise_analysis").at(-1)?.args).toMatchObject({
    settings: { endFrequency: "200", signalAmplitude: "2", diagrams: ["output", "input", "total", "signalToNoise"] },
  });
  const saves = calls.filter(({ command }) => command === "save_result_archive");
  expect(saves).toHaveLength(2);
  expect(saves[0].args).toMatchObject({ pageId: "noise-run-2-signalToNoise", saveAs: true,
    plots: [{ x: { scale: "logarithmic", title: "Frequency [Hz]" }, y: { title: "Signal to Noise [dB]" }, curves: [{ title: "Out" }] }] });
  expect(saves[1].args).toMatchObject({ pageId: "noise-run-2-signalToNoise", saveAs: false });
});

test("zero signal keeps 0/0 and negative infinity distinct in curves, table and text", async ({ page }) =>
{
  await open(page, "tsm");
  await page.keyboard.press("Control+Alt+n");
  const dialog = page.getByRole("dialog", { name: "Noise Analysis", exact: true });
  await dialog.getByLabel("Signal to Noise", { exact: true }).check();
  await dialog.getByLabel("Output Noise", { exact: true }).uncheck();
  await dialog.getByLabel("S/N signal amplitude").fill("0");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await expect(results.getByRole("note")).toContainText("−∞ dB for zero signal");
  await expect(results.getByRole("note")).toContainText("Undefined for zero signal and noise (0/0)");
  await expect(results.getByRole("img", { name: "Signal to Noise interactive plot" })).toHaveCount(0);
  for (const mode of ["Curves", "Table"])
  {
    await results.getByRole("tab", { name: mode, exact: true }).click();
    if (mode === "Table")
    {
      await expect(results.getByRole("cell", { name: "Undefined" })).toHaveCount(1);
      await expect(results.getByRole("cell", { name: "−∞" })).toHaveCount(20);
    }
    await page.evaluate(() => Reflect.deleteProperty(window, "noiseText"));
    await results.getByRole("menuitem", { name: "File", exact: true }).click();
    await results.getByRole("menuitem", { name: "Export", exact: true }).click();
    await results.getByRole("menuitem", { name: "As Text...", exact: true }).click();
    await expect.poll(() => page.evaluate(() => Reflect.get(window, "noiseText"))).toContain("20\tUndefined\r\n");
    expect(await page.evaluate(() => Reflect.get(window, "noiseText"))).toContain("200\t−∞\r\n");
  }
});
