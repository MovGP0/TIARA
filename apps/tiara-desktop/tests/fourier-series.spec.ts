import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const calls: { command: string; args: unknown }[] = [];
    const state = { ...empty, documentId: "fourier-document", interactiveOwner: "fourier-owner",
      parts: [{ id: 1, kind: "V", label: "V1", value: "10", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [{ name: "1", offset: { x: 0, y: -3 } }, { name: "2", offset: { x: 0, y: 3 } }] }] };
    const selected = new URLSearchParams(location.search).has("time");
    if (new URLSearchParams(location.search).has("catalogue")) { Object.assign(state.parts[0], { catalogue: { model: "Owned model" } }); }
    const timeRun = { id: "time-provider", curveWidth: 0, title: "Owned transient", domain: "time", engine: "Built-in solver", summary: "Owned time source", table: { columns: ["time", "V(out)"], rows: [[0, 5], [0.001, 5]] } };
    const pages: { id: string; name: string; title: string; summary: string }[] = selected ? [{ id: timeRun.id, name: timeRun.title, title: timeRun.title, summary: timeRun.summary }] : [];
    let result: unknown = selected ? timeRun : null;
    let counter = 0; let session = ""; let calculation = "";
    let saved = { startTime: "", baseFrequency: "", samples: "128", harmonics: "", format: "cosinePhase", output: "V(out)", startingPoint: "calculateOperatingPoint" };
    let chosen = { ...saved };
    let openedSource: unknown = null; let repeatSeries: { source: unknown } | null = null;
    const headings: Record<string, [string, string]> = { cosinePhase: ["Amplitude (D)", "Phase [deg]"], complexPhase: ["Amplitude (C)", "Phase [deg]"], sineCosine: ["Cosine component (A)", "Sine component (B)"], rmsPhase: ["RMS amplitude", "Phase [deg]"], effectiveComponents: ["RMS cosine (Aeff)", "RMS sine (Beff)"] };
    const status = () => ({ sources: ["V1"], canRepeat: !!repeatSeries, repeatSeries, result, pages, helpAvailable: true });
    Object.assign(window, { isTauri: true, __calls: calls, __clipboard: "Unchanged", __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "analysis_status") { return structuredClone(status()); }
      if (command === "interactive_status")
      {
        return { owner: state.interactiveOwner, epoch: "1", mode: "dc", page: null,
          running: false, busy: false, session: null, notice: null, analysis: structuredClone(status()) };
      }
      if (command === "result_defaults") { return { curveWidth: 0, vectorStyle: 0 }; }
      if (command === "open_fourier_series")
      {
        session = `session-${++counter}`;
        openedSource = args.source;
        return { id: session, settings: { ...saved }, outputs: (window as unknown as { __empty?: boolean }).__empty ? [] : args.source ? ["V(out)"] : ["V(1)", "V(out)"], sourceName: args.source ? "Owned transient · V(out)" : null };
      }
      if (command === "calculate_fourier_series")
      {
        if ((window as unknown as { __delay?: boolean }).__delay) { await new Promise((resolve) => Object.assign(window, { __finish: resolve })); }
        chosen = args.settings as typeof saved;
        if (chosen.startTime === "invalid") { throw new Error("Sampling start time must be a finite number"); }
        saved = { ...chosen }; calculation = `calculation-${counter}`;
        const values: Record<string, [number, number]> = { cosinePhase: [5, -36.86989764584402], complexPhase: [2.5, -36.86989764584402], sineCosine: [4, 3], rmsPhase: [5 / Math.sqrt(2), -36.86989764584402], effectiveComponents: [4 / Math.sqrt(2), 3 / Math.sqrt(2)] };
        const rows = Array.from({ length: Number(chosen.harmonics) + 1 }, (_, order) => ({ harmonic: order, frequency: order * 1000, values: order === 0 ? [3, 0] : order === 1 ? values[chosen.format] : order === 3 ? [2, 0] : [0, null] }));
        Object.assign(window, { __clipboard: `V(out)\r\nHarmonic\t${headings[chosen.format].join("\t")}\r\n` });
        return { id: calculation, columns: headings[chosen.format], rows, thdPercent: 40 };
      }
      if (command === "draw_fourier_series")
      {
        if ((window as unknown as { __drawError?: boolean }).__drawError) { throw new Error("The Fourier source changed"); }
        if (args.session !== session || args.calculation !== calculation) { throw new Error("Expired calculation"); }
        result = {
          id: `fourier-result-${counter}`, curveWidth: 0, title: "Fourier Series", domain: "frequency", engine: "Built-in solver", summary: "Owned coefficients",
          fourierSeries: { xLabel: "Base frequency 1kHz" },
          table: { columns: ["Harmonic", "Frequency [Hz]", "Real coefficient", "Imaginary coefficient"], rows: [[0, 0, 3, 0], [1, 1000, 2, -1.5]] },
          plots: headings[chosen.format].map((title, column) => ({ title, xLabel: "Harmonic number", yLabel: column ? "Phase [deg]" : "Voltage [V]", logarithmic: false, curves: [{ name: "V(out)", points: [[0, 3], [1, column ? -36.86989764584402 : 5], [3, 2]] }] })),
        };
        pages.push({ id: `fourier-result-${counter}`, name: "Fourier Series", title: "Fourier Series", summary: "Owned coefficients" });
        repeatSeries = { source: openedSource };
        return structuredClone(status());
      }
      if (command === "open_result_archive")
      {
        const archive = {
          id: "series-archive", title: "Saved Series", domain: "archive", engine: "TINA diagram archive",
          summary: "series.tdr", table: { columns: [], rows: [] },
          archive: { plots: [{
            title: "Phase [deg]", xLabel: "Saved harmonic order", yLabel: "Phase [deg]", logarithmic: false,
            harmonicStems: true, xRange: [0, 4], yRange: [-3, 2],
            curves: [{ name: "V(out)", points: [[0, 2], [1, -3], null, [4, 1]] }],
          }] },
        };
        result = archive;
        pages.push({ id: archive.id, name: archive.title, title: archive.title, summary: archive.summary });
        return structuredClone(status());
      }
      if (command === "save_result_archive") { return structuredClone(status()); }
      if (command === "cancel_fourier_series" || command === "help_contents") { return; }
      return structuredClone(state);
    } } });
  }, emptySnapshot);
});

async function open(page: Page)
{
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="FourierAnalysis"]').hover();
  await page.locator('[data-command-id="FourierSeries"]').click();
  const dialog = page.getByRole("dialog", { name: "Fourier Series", exact: true });
  await expect(dialog.getByLabel("Sampling start time", { exact: true })).toBeFocused();
  return dialog;
}

test("series preserves every reference field and Calculate does not publish before Draw", async ({ page }) =>
{
  const dialog = await open(page);
  expect(await dialog.getByLabel("Number of samples", { exact: true }).locator("option").allTextContents()).toEqual(["128", "256", "512", "1024", "2048", "4096", "8192", "16384", "32768", "65536"]);
  expect(await dialog.getByLabel("Format", { exact: true }).locator("option").allTextContents()).toEqual(["D * cos(kwt + fi)", "C * exp(j * (kwt + fi))", "A * cos(kwt) + B * sin(kwt)", "RMS, fi", "Aeff, Beff"]);
  await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeDisabled();
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("0");
  await dialog.getByLabel("Base frequency", { exact: true }).fill("1k");
  await dialog.getByLabel("Number of harmonics", { exact: true }).fill("4");
  await dialog.getByLabel("Number of samples", { exact: true }).selectOption("512");
  await dialog.getByLabel("Zero initial values", { exact: true }).check();
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await expect(dialog.getByRole("region", { name: "Fourier coefficients", exact: true })).toContainText("40.000%");
  await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeEnabled();
  await expect(page.getByRole("dialog", { name: "Analysis results", exact: true })).toHaveCount(0);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.find((call) => call.command === "calculate_fourier_series")?.args).toEqual({ session: "session-1", settings: { startTime: "0", baseFrequency: "1k", samples: "512", harmonics: "4", format: "cosinePhase", output: "V(out)", startingPoint: "zeroInitialValues" } });
  expect(await page.evaluate(() => (window as unknown as { __clipboard: string }).__clipboard)).toContain("Harmonic\tAmplitude (D)");
  await dialog.getByRole("button", { name: "Draw", exact: true }).click();
  await expect(dialog).not.toBeVisible();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await expect(results.getByRole("img")).toHaveAttribute("aria-label", "Amplitude (D) interactive plot");
  await expect(results.getByRole("img").locator("[data-result-stems]")).toHaveAttribute("d", /^M78,340V154 M[\d.]+,340V30 M818,340V216$/);
  await expect(results.getByRole("img").locator(".curve-line")).toHaveCount(1);
  await results.getByRole("toolbar").getByRole("button", { name: "Cursor", exact: true }).click();
  await results.getByRole("button", { name: "Cursor A", exact: true }).click();
  const at = await results.getByRole("img").evaluate((element) =>
  {
    const point = new DOMPoint(78 + 740 / 3, 30).matrixTransform((element as SVGSVGElement).getScreenCTM()!);
    return { x: point.x, y: point.y };
  });
  await page.mouse.click(at.x, at.y);
  const readout = results.getByRole("region", { name: "Cursor A readout", exact: true });
  await expect(readout.locator('dt:has-text("Base frequency") + dd')).toHaveText("1.000000000");
  await expect(readout.locator("dd").last()).toHaveText("1000.000000");
  await results.getByRole("menuitem", { name: "File", exact: true }).click();
  await results.getByRole("menuitem", { name: "Save As...", exact: false }).click();
  await expect.poll(async () => page.evaluate(() =>
    (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls.find((call) => call.command === "save_result_archive")?.args
  )).toMatchObject({
    pageId: "fourier-result-1",
    saveAs: true,
    plots: [
      { x: { title: "Base frequency 1kHz" }, y: { title: "Voltage [V]" } },
      { x: { title: "Base frequency 1kHz" }, y: { title: "Phase [deg]" } },
    ],
  });
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(results.getByRole("table")).toContainText("Real coefficient");
  await expect(results.getByRole("table").locator('td[title="-1.5"]')).toHaveCount(1);
  await results.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel("Base frequency", { exact: true })).toHaveValue("1k");
  expect(await page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls.some((call) => call.command === "analysis_run"))).toBe(false);
});

test("reopened harmonic plots draw signed stems and keep sample indices through cursor and zoom", async ({ page }) =>
{
  await page.goto("/?time");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const tools = results.getByRole("toolbar");
  await tools.getByRole("button", { name: "Open", exact: true }).click();
  const canvas = results.getByRole("img", { name: "Phase [deg] interactive plot", exact: true });
  const stems = canvas.locator("[data-result-stems]");
  const original = "M78,154V30 M263,154V340 M818,154V92";
  await expect(stems).toHaveAttribute("d", original);
  await expect(canvas.locator('[data-axis-tick="x"]')).toHaveText(["0", "1", "2", "3", "4"]);
  const screen = (coordinates: [number, number]) => canvas.evaluate((svg, [x, y]) =>
  {
    const point = new DOMPoint(x, y).matrixTransform((svg as SVGSVGElement).getScreenCTM()!);
    return { x: point.x, y: point.y };
  }, coordinates);
  const body = await screen([263, 240]);
  await page.mouse.click(body.x, body.y);
  await expect(canvas.locator("path.result-selection")).toHaveAttribute("d", original);
  await tools.getByRole("button", { name: "Cursor", exact: true }).click();
  await results.getByRole("button", { name: "Cursor A", exact: true }).click();
  const end = await screen([263, 338]);
  await page.mouse.click(end.x, end.y);
  const readout = results.getByRole("region", { name: "Cursor A readout", exact: true });
  await expect(readout.locator('dt:has-text("Phase [deg]") + dd')).toHaveText("-3.000000000");
  await page.keyboard.press("ArrowRight");
  await expect(readout.locator('dt:has-text("Saved harmonic order") + dd')).toHaveText("4.000000000");
  await tools.getByRole("button", { name: "Zoom in", exact: true }).click();
  const start = await screen([160, 90]); const stop = await screen([470, 320]);
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(stop.x, stop.y);
  await page.mouse.up();
  await expect(stems).not.toHaveAttribute("d", original);
  await tools.getByRole("button", { name: "100%", exact: true }).click();
  await expect(stems).toHaveAttribute("d", original);
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const table = results.getByRole("table", { name: "Archived analysis values", exact: true });
  await expect(table.getByRole("row").nth(2)).toHaveText("1-3");
  await expect(table.getByRole("row").nth(3)).toHaveText("——");
  await expect(table.getByRole("row").nth(4)).toHaveText("41");
});

test("all coefficient formats work and every dependency invalidates Draw", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("0"); await dialog.getByLabel("Base frequency", { exact: true }).fill("1k"); await dialog.getByLabel("Number of harmonics", { exact: true }).fill("4");
  for (const [format, heading] of [["cosinePhase", "Amplitude (D)"], ["complexPhase", "Amplitude (C)"], ["sineCosine", "Cosine component (A)"], ["rmsPhase", "RMS amplitude"], ["effectiveComponents", "RMS cosine (Aeff)"]])
  {
    await dialog.getByLabel("Format", { exact: true }).selectOption(format);
    await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeDisabled();
    await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
    await expect(dialog.getByRole("columnheader", { name: heading, exact: true })).toBeVisible();
  }
  for (const [label, value] of [["Sampling start time", "0.1m"], ["Base frequency", "2k"], ["Number of harmonics", "3"]])
  {
    await dialog.getByLabel(label, { exact: true }).fill(value); await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeDisabled();
    await expect(dialog.getByRole("region", { name: "Fourier coefficients", exact: true })).toHaveCount(0);
    await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  }
  await dialog.getByLabel("Output", { exact: true }).selectOption("V(1)"); await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await dialog.getByLabel("Number of samples", { exact: true }).selectOption("256"); await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeDisabled();
});

test("errors stay in the dialog, Cancel retains defaults and a busy calculation blocks editor shortcuts", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("invalid"); await dialog.getByLabel("Base frequency", { exact: true }).fill("1k"); await dialog.getByLabel("Number of harmonics", { exact: true }).fill("4");
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("finite");
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("0");
  await dialog.getByLabel("Use initial conditions", { exact: true }).check(); await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await expect(dialog.getByRole("region", { name: "Fourier coefficients", exact: true })).toBeVisible();
  await dialog.getByLabel("Calculate operating point", { exact: true }).check();
  await page.evaluate(() => Object.assign(window, { __delay: true }));
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await expect(dialog).toHaveAttribute("aria-busy", "true");
  await page.keyboard.press("Escape"); await page.keyboard.press("Control+n"); await page.keyboard.press("F5");
  await expect(dialog).toBeVisible();
  await page.evaluate(() => (window as unknown as { __finish: () => void }).__finish());
  await expect(dialog).toHaveAttribute("aria-busy", "false");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click(); await page.locator('[data-command-id="FourierAnalysis"]').hover(); await page.locator('[data-command-id="FourierSeries"]').click();
  await expect(dialog.getByLabel("Base frequency", { exact: true })).toHaveValue("1k");
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls);
  expect(calls.filter((call) => call.command === "cancel_fourier_series").length).toBeGreaterThan(0);
  expect(calls.some((call) => ["new_document", "analysis_run", "edit"].includes(call.command))).toBe(false);
});

test("selected time curves use the nested route and fix output and initial conditions", async ({ page }) =>
{
  await page.goto("/?time&catalogue"); await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await results.getByLabel("Select V(out)", { exact: true }).check();
  await results.getByRole("menuitem", { name: "Process", exact: true }).click(); await results.getByRole("menuitem", { name: "Fourier...", exact: true }).hover(); await results.getByRole("menuitem", { name: "Fourier Series...", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Fourier Series", exact: true });
  await expect(dialog.getByLabel("Output", { exact: true })).toBeDisabled();
  await expect(dialog.getByLabel("Calculate operating point", { exact: true })).toBeDisabled();
  const source = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls.find((call) => call.command === "open_fourier_series")?.args);
  expect(source).toEqual({ source: { pageId: "time-provider", curve: 0 } });
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("0"); await dialog.getByLabel("Base frequency", { exact: true }).fill("1k"); await dialog.getByLabel("Number of harmonics", { exact: true }).fill("4");
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click(); await dialog.getByRole("button", { name: "Draw", exact: true }).click();
  await expect(dialog).not.toBeVisible();
  await expect(results.getByRole("tablist", { name: "Result pages", exact: true }).getByRole("tab")).toHaveCount(2);
  await results.getByRole("button", { name: "Close Analysis results", exact: true }).click();
  await page.keyboard.press("Control+Alt+l");
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel("Output", { exact: true })).toBeDisabled();
});

test("no outputs prevent Calculate and changed-source Draw errors preserve the window", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("0"); await dialog.getByLabel("Base frequency", { exact: true }).fill("1k"); await dialog.getByLabel("Number of harmonics", { exact: true }).fill("4");
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await page.evaluate(() => Object.assign(window, { __drawError: true }));
  await dialog.getByRole("button", { name: "Draw", exact: true }).click(); await expect(dialog.getByRole("alert")).toContainText("source changed");
  await expect(dialog.getByRole("button", { name: "Draw", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.evaluate(() => Object.assign(window, { __empty: true }));
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click(); await page.locator('[data-command-id="FourierAnalysis"]').hover(); await page.locator('[data-command-id="FourierSeries"]').click();
  await expect(dialog.getByText("No transient outputs are available.", { exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Calculate", exact: true })).toBeDisabled();
});

test("coefficient pagination keeps every harmonic available", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("Sampling start time", { exact: true }).fill("0"); await dialog.getByLabel("Base frequency", { exact: true }).fill("1k"); await dialog.getByLabel("Number of harmonics", { exact: true }).fill("200");
  await dialog.getByLabel("Number of samples", { exact: true }).selectOption("512");
  await dialog.getByRole("button", { name: "Calculate", exact: true }).click();
  await expect(dialog.locator("tbody tr")).toHaveCount(100);
  await expect(dialog.getByRole("button", { name: "Previous coefficients", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Next coefficients", exact: true }).click();
  await expect(dialog.locator("tbody th").first()).toHaveText("100");
  await dialog.getByRole("button", { name: "Next coefficients", exact: true }).click();
  await expect(dialog.locator("tbody th")).toHaveText(["200"]);
  await expect(dialog.getByRole("button", { name: "Next coefficients", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Previous coefficients", exact: true }).click();
  await expect(dialog.locator("tbody th").last()).toHaveText("199");
});
