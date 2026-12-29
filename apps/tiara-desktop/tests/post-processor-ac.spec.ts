import { expect, test, type Page } from "@playwright/test";
import type { AnalysisRun, CurveDefinition, PostProcessor } from "../src/analysis";
import type { processResultCurves } from "../src/bridge";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, initial: CurveDefinition[] = [], nyquist = false)
{
  await mockTauri(page, ({ empty, initial, nyquist }) =>
  {
    let active = "source";
    let documentId = "fixture";
    let revision = 1;
    let modified = false;
    let definitions = initial;
    let saved: CurveDefinition[] = [];
    const snapshot = () => ({ ...structuredClone(empty), interactiveOwner: "fixture:[]", documentId, modified, name: "RC.tsm" });
    // Independent analytic response of the example divider with a capacitive load.
    const samples = Array.from({ length: 61 }, (_, i) =>
    {
      const hz = 10 ** (1 + i / 20);
      const x = 2 * Math.PI * hz * 0.0005;
      return { hz, volts: 5 / Math.hypot(1, x), phase: -Math.atan(x) * 180 / Math.PI,
        real: 0.5 / (1 + x * x), imaginary: -0.5 * x / (1 + x * x) };
    });
    function evaluate(item: CurveDefinition)
    {
      if (item.xExpression != null) { throw new Error("AC needs the original frequency axis"); }
      const points: [number, number][] = [];
      if (item.expression === "V(2)/V(1)")
      {
        return { unit: "", points: samples.map(({ hz, real }): [number, number] => [hz, real]), imaginary: samples.map(s => s.imaginary) };
      }
      const phase = item.expression === "phase(V(2)/V(1))" || item.expression === "phase(Transfer)";
      if (!phase && item.expression !== "mag(V(2))") { throw new Error("Unsupported expression in " + item.name); }
      for (const sample of samples) { points.push([sample.hz, phase ? sample.phase : sample.volts]); }
      return { unit: phase ? "deg" : "V", points, imaginary: undefined };
    }
    function status()
    {
      const common = { engine: "Built-in solver", summary: "RC.tsm", sampleRevision: String(revision), domain: "frequency" as const };
      const acSignals: NonNullable<PostProcessor["acSignals"]> = ["V(1)", "V(2)"].map(name => ({ name, unit: "V", complex: true }));
      const errors: string[] = [];
      const source: AnalysisRun = { ...common, id: "source", title: "AC transfer",
        table: { columns: ["frequency", "V(1)", "P(1)", "V(2)", "P(2)"], rows: samples.map(s => [s.hz, 10, 0, s.volts, s.phase]) },
        plots: ["Amplitude", "Phase"].map((title, index) => ({ title, xLabel: "Frequency [Hz]", logarithmic: true,
          yLabel: index ? "Phase [deg]" : "Amplitude [V]", curves: [
            { name: "V(1)", points: samples.map(s => [s.hz, index ? 0 : 10]) },
            { name: "V(2)", points: samples.map(s => [s.hz, index ? s.phase : s.volts]) },
          ] })),
        postProcessor: { definitions, acSignals, sourceColumns: 5, errors } };
      if (nyquist)
      {
        source.plots = [{ title: "Nyquist", xLabel: "Real [V]", yLabel: "Imaginary [V]", logarithmic: false,
          curves: [
            { name: "V(1)", points: samples.map(() => [10, 0]) },
            { name: "V(2)", points: samples.map(s => [10 * s.real, 10 * s.imaginary]) },
          ] }];
      }
      const pages = [source];
      for (const item of definitions)
      {
        try
        {
          const { points, unit, imaginary } = evaluate(item);
          const { name } = item;
          acSignals.push({ name, unit, complex: !!imaginary });
          const suffix = unit ? " [" + unit + "]" : "";
          const curves = [{ name: imaginary ? "Real(" + name + ")" : name, points }];
          if (imaginary) { curves.push({ name: "Imag(" + name + ")", points: points.map(([f], i) => [f, imaginary[i]]) }); }
          pages.push({ ...common, id: name, title: "AC - " + name,
            table: { columns: ["frequency", ...curves.map(c => c.name + suffix)],
              rows: points.map(([f, re], i) => imaginary ? [f, re, imaginary[i]] : [f, re]) },
            plots: [{ title: "AC function", xLabel: "Frequency [Hz]", yLabel: name + suffix, logarithmic: true, curves }],
            postProcessor: { sourceColumns: 0, trajectory: true, errors: [], definitions: [] } });
        }
        catch (error) { errors.push(String(error)); }
      }
      return structuredClone({ canRepeat: true, helpAvailable: true, sources: [], result: pages.find(p => p.id === active) ?? null,
        pages: active ? pages.map(({ title, id }) => ({ title, name: title, id, summary: common.summary })) : [] });
    }
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return status(); }
        if (command === "interactive_status") { return { owner: "fixture:[]", epoch: "1", mode: "dc", running: false, busy: false, analysis: status() }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "result_defaults") { return { curveWidth: 1, vectorStyle: 0 }; }
        if (command === "change_result_page") { active = (args.action as { id: string }).id; return status(); }
        if (command === "save_document") { saved = structuredClone(definitions); modified = false; return snapshot(); }
        if (command === "open_document")
        {
          definitions = structuredClone(saved); documentId = "reopened"; active = ""; modified = false; return snapshot();
        }
        if (command === "analysis_run" && (args.request as { type: string }).type === "repeat")
        {
          active = "source"; revision++; return status().result;
        }
        if (command === "process_result_curves")
        {
          const request = args.request as Parameters<typeof processResultCurves>[0];
          if (request.sampleRevision !== String(revision) || request.id !== active || active !== "source" || request.name !== "AC transfer"
            || Reflect.get(window, "sourceChanged"))
          {
            throw new Error("Stale source");
          }
          if (request.selected.length || ![0, 1].includes(request.plot)) { throw new Error("Unexpected projection"); }
          const old = request.edit ?? request.remove;
          const index = old ? definitions.findIndex(item => item.name === old) : definitions.length;
          if (index < 0) { throw new Error("Unknown function"); }
          const item = request.definitions[0];
          if (request.preview) { return { type: "preview", ...evaluate(item), ...(nyquist ? { logarithmic: true } : {}) }; }
          if (request.remove) { definitions.splice(index, 1); }
          else { evaluate(item); definitions[index] = item; active = item.name; }
          modified = true; revision++;
          return { type: "applied", status: status() };
        }
        return snapshot();
      },
    } });
  }, { empty: emptySnapshot, initial, nyquist });
  await page.goto("/");
  const show = page.getByRole("button", { name: "Open Analysis results", exact: true });
  await show.click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const dialog = results.getByRole("dialog", { name: "Post-processor" });
  async function command(name = "Evaluate...")
  {
    await results.getByRole("menuitem", { name: "Process", exact: true }).click();
    await results.getByRole("menuitem", { name, exact: true }).click();
  }
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const tab = (name: string) => results.getByRole("tab", { name, exact: true });
  const input = dialog.getByLabel("Line Edit", { exact: true });
  const signals = dialog.getByRole("listbox", { name: "Available curves" });
  const dirty = page.locator(".editor-tab.active .dirty-dot");
  return { results, dialog, input, signals, dirty, button, tab, command, show };
}

test("evaluate phasors from a phase plot, keep both components, save, reopen and use the derived signal", async ({ page }) =>
{
  const { results, dialog, input, signals, dirty, button, tab, command, show } = await open(page);
  await results.getByLabel("Result diagram").selectOption({ label: "Phase" });
  await command();
  await expect(dialog.getByLabel("Signal filter")).toHaveCount(0);
  await expect(dialog.getByLabel("XY Plot")).toHaveCount(0);
  await dialog.getByLabel("New function name").fill("Transfer");
  await signals.selectOption({ label: "V(2) · complex V" });
  await button("Add curve").click();
  await dialog.getByLabel("Built-in functions").selectOption({ label: "/" });
  await signals.selectOption({ label: "V(1) · complex V" });
  await button("Add curve").click();
  await expect(input).toHaveValue("V(2)/V(1)");
  await button("Preview").click();
  const preview = dialog.getByRole("img", { name: "AC preview" });
  await expect(preview).toBeVisible();
  await expect(dialog.locator(".curve-legend label")).toHaveText(["Real(Transfer)", "Imag(Transfer)"]);
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/ac-transfer.png" }); }
  await button("Create").click();
  await expect(dirty).toHaveCount(0);
  await button("OK").click();
  await expect(tab("AC - Transfer")).toHaveAttribute("aria-selected", "true");
  await expect(results.getByLabel("Show Imag(Transfer)", { exact: true })).toBeChecked();
  await expect(dirty).toHaveCount(1);
  await command("Add curves...");
  await expect(dialog).toContainText("Edit this AC function on its original analysis page.");
  await button("Cancel").click();
  await results.getByRole("button", { name: "Close Analysis results" }).click();
  await page.getByRole("button", { name: "Save circuit", exact: true }).click();
  await expect(dirty).toHaveCount(0);
  await page.getByRole("button", { name: "Open circuit", exact: true }).click();
  await expect(page.locator(".editor-tab.active")).toBeEnabled();
  await page.keyboard.press("Control+Alt+l");
  await show.click();
  await expect(tab("AC - Transfer")).toBeVisible();
  await tab("Table").click();
  const row = results.getByRole("table", { name: "Analysis values" }).locator("tbody tr").first().locator("td");
  const x = Math.PI / 100;
  await expect(row).toHaveText([10, 10, 0, 5 / Math.hypot(1, x), -Math.atan(x) * 180 / Math.PI].map(n => n.toPrecision(7)));
  await tab("AC - Transfer").click();
  await tab("Table").click();
  await expect(row).toHaveText([10, 0.5 / (1 + x * x), -0.5 * x / (1 + x * x)].map(n => n.toPrecision(7)));
  await tab("AC transfer").click();
  await command();
  await dialog.getByLabel("New function name").fill("Lag");
  await dialog.getByLabel("Built-in functions").selectOption({ label: "phase" });
  await signals.selectOption({ label: "Transfer · complex" });
  await expect(button("Add >>")).toBeDisabled();
  await button("Add curve").click();
  await expect(input).toHaveValue("phase(Transfer)");
  await button("Preview").click();
  await expect(preview).toContainText("Lag [deg]");
});

test("Nyquist-only source previews on its logarithmic Hz sweep and refuses a stale apply", async ({ page }) =>
{
  const { results, dialog, input, signals, dirty, button, tab, command } = await open(page, [], true);
  await expect(results.getByRole("img", { name: "Nyquist interactive plot" })).toBeVisible();
  await command();
  await dialog.getByLabel("New function name").fill("Output");
  await signals.selectOption({ label: "V(2) · complex V" });
  await button("Add curve").click();
  await input.selectText();
  await dialog.getByLabel("Built-in functions").selectOption({ label: "mag" });
  await expect(input).toHaveValue("mag(V(2))");
  await button("Preview").click();
  const preview = dialog.getByRole("img", { name: "AC preview" });
  await expect(preview).toContainText("Frequency [Hz] · logarithmic");
  await expect(preview).toContainText("Output [V]");
  await expect(preview.locator('[data-axis-tick="x"]')).toHaveText(["10 Hz", "100 Hz", "1 kHz", "10 kHz"]);
  await button("Create").click();
  await page.evaluate(() => Reflect.set(window, "sourceChanged", true));
  await button("OK").click();
  await expect(dialog.getByRole("alert")).toContainText("Stale source");
  await expect(dirty).toHaveCount(0);
  await button("Cancel").click();
  await expect(tab("AC - Output")).toHaveCount(0);
  await expect(tab("AC transfer")).toHaveAttribute("aria-selected", "true");
});

test("repair a failed AC function, refuse unsupported syntax without mutation, and delete from the source", async ({ page }) =>
{
  const { results, dialog, input, signals, dirty, button, tab, command } = await open(page, [{ name: "Lag", expression: "phase(Missing)" }]);
  await results.getByRole("button", { name: "Review functions…" }).click();
  await signals.selectOption({ label: "Lag · unavailable" });
  await expect(button("Add curve")).toBeDisabled();
  await button("Edit function").click();
  await expect(input).toHaveValue("phase(Missing)");
  await input.fill("system(1)");
  await button("OK").click();
  await expect(dialog.locator(".dialog-error")).toContainText("Unsupported expression");
  await expect(dirty).toHaveCount(0);
  await input.fill("phase(V(2)/V(1))");
  await button("OK").click();
  await expect(tab("AC - Lag")).toHaveAttribute("aria-selected", "true");
  await tab("AC transfer").click();
  await command();
  await signals.selectOption({ label: "Lag · real deg" });
  await button("Edit function").click();
  await button("Preview").click();
  await expect(dialog.getByRole("img", { name: "AC preview" })).toContainText("Lag [deg]");
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/ac-phase.png" }); }
  await button("Cancel").click();
  await command();
  await signals.selectOption({ label: "Lag · real deg" });
  await button("Delete function").click();
  await button("Delete").click();
  await expect(tab("AC - Lag")).toHaveCount(0);
  await expect(tab("AC transfer")).toHaveAttribute("aria-selected", "true");
  await expect(results.getByLabel("Show V(2)", { exact: true })).toBeChecked();
});
