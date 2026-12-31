import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { defaultAc, defaultDc, defaultTemperature, defaultTransient, type AcTransferSettings } from "../src/analysis";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty, retained }) =>
  {
    let result: unknown = null;
    const calls: { command: string; args: unknown }[] = [];
    const state = { ...empty, parts: [{ id: 1, kind: "V", label: "V1", value: "1", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
    Object.assign(window, { isTauri: true, __calls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "analysis_status") { return { loopGainAvailable: !(window as unknown as { noLoopProbe?: boolean }).noLoopProbe, sources: ["V1"], canRepeat: result !== null, result, settings: retained, helpAvailable: true }; }
      if (command === "analysis_run")
      {
        const request = args.request as { type: string; settings?: AcTransferSettings };
        if (request.settings?.loopGainOnly)
        {
          retained.acTransfer.loopGainOnly = true;
          throw new Error("Show Loop Gain output only requires a loop-gain probe.");
        }
        const settings = request.settings;
        if (settings)
        {
          retained.acTransfer = settings;
          const log = settings.sweepType === "logarithmic";
          const plot = (title: string, yLabel: string) => ({ title, xLabel: "Frequency [Hz]", yLabel, logarithmic: log, curves: [{ name: "V(out)", points: [[10, 2], [100, 1], [1000, 0.5]] }] });
          const plots = settings.diagrams.flatMap((diagram) =>
          {
            if (diagram === "bode") { return [plot("Bode amplitude", "Amplitude [dBV]"), plot("Phase", "Phase [deg]")]; }
            if (diagram === "nyquist") { return [{ ...plot("Nyquist", "Imaginary [V]"), xLabel: "Real [V]", logarithmic: false }]; }
            return [plot(diagram === "groupDelay" ? "Group Delay" : diagram === "phase" ? "Phase" : "Amplitude", diagram === "groupDelay" ? "Group delay [s]" : diagram === "phase" ? "Phase [deg]" : "Amplitude [V]")];
          });
          result = { title: "AC Transfer Characteristic", engine: "Built-in solver", summary: "2 curves over 3 points", table: { columns: ["frequency", "V(out)", "P(out)"], rows: [[10, 2, -10], [100, 1, -45], [1000, 0.5, -80]] }, plots: (window as unknown as { __plots?: unknown }).__plots ?? plots };
        }
        return result;
      }
      if (command === "help_contents") { return; }
      return structuredClone(state);
    } } });
  }, { empty: emptySnapshot, retained: { acTransfer: defaultAc, dcTransfer: defaultDc, transient: defaultTransient, temperature: defaultTemperature } });
  await page.goto("/");
});

async function openAc(page: import("@playwright/test").Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="ACAnalysis"]').hover();
  await page.locator('[data-command-id="ACTransferCharateristic"]').click();
  await expect(page.getByRole("dialog", { name: "AC Transfer Characteristic" })).toBeVisible();
}

test("AC defaults and all controls produce exact settings and real logarithmic diagram coordinates", async ({ page }) =>
{
  await openAc(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Start frequency [Hz]")).toHaveValue("10");
  await expect(dialog.getByLabel("End frequency [Hz]")).toHaveValue("1meg");
  await expect(dialog.getByLabel("Number of points")).toHaveValue("100");
  await expect(dialog.getByLabel("Number of points")).toHaveAccessibleDescription(/Total samples across the sweep/);
  await expect(dialog.getByLabel("Logarithmic", { exact: true })).toBeChecked();
  await expect(dialog.getByLabel("Ampl & Phase (Bode)", { exact: true })).toBeChecked();
  for (const label of ["Amplitude", "Phase", "Nyquist", "Group Delay", "Show Loop Gain output only"])
  {
    await expect(dialog.getByLabel(label, { exact: true })).not.toBeChecked();
  }
  await dialog.getByLabel("Number of points").fill("invalid");
  await dialog.getByLabel("Start frequency [Hz]").focus();
  await expect(dialog.getByLabel("Number of points")).toHaveValue("100");
  await dialog.getByLabel("End frequency [Hz]").fill("1k");
  await dialog.getByLabel("End frequency [Hz]").press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("img", { name: "Bode amplitude" })).toBeVisible();
  await expect(page.getByText("Amplitude [dBV]", { exact: true })).toBeVisible();
  await expect(page.getByRole("img", { name: "Phase", exact: true })).toBeVisible();
  const points = (await page.getByRole("img", { name: "Bode amplitude" }).locator("polyline").getAttribute("points"))!.split(" ").map((point) => point.split(",").map(Number));
  expect(points[1][0]).toBeCloseTo((points[0][0] + points[2][0]) / 2);
  expect(await page.evaluate(() => (window as unknown as { __calls: unknown[] }).__calls)).toContainEqual({ command: "analysis_run", args: { runId: expect.any(String), request: { type: "acTransfer", settings: {
    startFrequency: "10", endFrequency: "1k", points: "100", sweepType: "logarithmic", diagrams: ["bode"], loopGainOnly: false,
  } } } });
});

test("AC retains the loop-gain preference after a missing probe and keeps diagram choices, table-only and repeat", async ({ page }) =>
{
  await openAc(page);
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Show Loop Gain output only").check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("loop-gain probe");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await openAc(page);
  await expect(dialog.getByLabel("Show Loop Gain output only")).toBeChecked();
  await dialog.getByLabel("Show Loop Gain output only").uncheck();
  await dialog.getByLabel("Ampl & Phase (Bode)", { exact: true }).uncheck();
  for (const label of ["Amplitude", "Phase", "Nyquist", "Group Delay"]) { await dialog.getByLabel(label, { exact: true }).check(); }
  await dialog.getByLabel("Linear", { exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByRole("img", { name: "Nyquist", exact: true })).toBeVisible();
  await expect(page.getByText("Real [V]", { exact: true })).toBeVisible();
  await expect(page.getByText("Imaginary [V]", { exact: true })).toBeVisible();
  await expect(page.getByRole("img", { name: "Group Delay", exact: true })).toBeVisible();
  const points = (await page.getByRole("img", { name: "Amplitude", exact: true }).locator("polyline").getAttribute("points"))!.split(" ").map((point) => point.split(",").map(Number));
  expect((points[1][0] - points[0][0]) / (points[2][0] - points[0][0])).toBeCloseTo((100 - 10) / (1000 - 10));
  await page.keyboard.press("Control+Alt+l");
  expect(await page.evaluate(() => (window as unknown as { __calls: unknown[] }).__calls)).toContainEqual({ command: "analysis_run", args: { runId: expect.any(String), request: { type: "repeat" } } });
  await openAc(page);
  await dialog.getByLabel("Start frequency [Hz]").fill("123");
  await page.keyboard.press("Escape");
  await openAc(page);
  await expect(dialog.getByLabel("Start frequency [Hz]")).toHaveValue("10");
  for (const label of ["Amplitude", "Phase", "Nyquist", "Group Delay"]) { await dialog.getByLabel(label, { exact: true }).uncheck(); }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByRole("tab", { name: "Table", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("P(out)");
});

test("AC curves preserve sampled extrema and gaps and draw isolated values as points", async ({ page }) =>
{
  await page.evaluate(() =>
  {
    const points: ([number, number] | null)[] = Array.from({ length: 3000 }, (_, index) => [index + 1, 0]);
    points[1500] = null; points[99] = [100, 10]; points[2999] = [3000, -10];
    Object.assign(window, { __plots: [{ title: "Phase", xLabel: "Frequency [Hz]", yLabel: "Phase [deg]", logarithmic: false,
      curves: [{ name: "V(out)", points }, { name: "V(single)", points: [[1, 5], null, [3000, -5]] }] }] });
  });
  await page.keyboard.press("Control+Alt+a");
  await page.getByRole("dialog").getByRole("button", { name: "OK", exact: true }).click();
  const plot = page.getByRole("img", { name: "Phase", exact: true });
  await expect(plot).toBeVisible();
  const lines = await plot.locator("polyline").evaluateAll((elements) => elements.map((element) => element.getAttribute("points")!.split(" ").map((point) => point.split(",").map(Number))));
  expect(lines).toHaveLength(2);
  expect(lines.flat().length).toBeLessThanOrEqual(2000);
  expect(lines.flat().some((point) => Math.abs(point[1] - 26) < 1e-8)).toBe(true);
  expect(lines.flat().some((point) => Math.abs(point[1] - 154) < 1e-8)).toBe(true);
  expect(lines[0].at(-1)![0]).toBeLessThan(lines[1][0][0]);
  await expect(plot.locator("circle")).toHaveCount(2);
  await expect(page.getByText("Undefined values leave gaps.", { exact: false })).toBeVisible();
  await page.getByRole("region", { name: "Phase diagram", exact: true }).getByLabel("V(out)", { exact: true }).uncheck();
  await expect(plot.locator("polyline")).toHaveCount(0);
  await expect(plot.locator("circle")).toHaveCount(2);
});

test("without a loop probe ordinary AC is available and the loop filter is hidden", async ({ page }) =>
{
  await page.evaluate(() => { Object.assign(window, { noLoopProbe: true }); });
  await openAc(page);
  const dialog = page.getByRole("dialog", { name: "AC Transfer Characteristic" });
  await expect(dialog.getByLabel("Show Loop Gain output only")).toHaveCount(0);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const request = await page.evaluate(() =>
    (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls.find(call => call.command === "analysis_run")?.args);
  expect(request).toMatchObject({ request: { settings: { loopGainOnly: false } } });
});
