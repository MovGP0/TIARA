import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisPlot, PlotAxesData } from "../src/analysis";
import type { AxisFormatting, AxisPresentation } from "../src/analysis-results/axes";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, variant: "single" | "split" | "mixed" | "fixed" = "single")
{
  await mockTauri(page, ({ variant, empty }) =>
  {
    const font = { family: "Arial", sizePoints: 11, bold: false, italic: false, underline: false, strikeout: false, color: null };
    const format: AxisFormatting = { divisions: 4, precision: 0, numberFormat: "decimal", divideByFactor: 1, axisFont: font, numberFont: font };
    const axes: PlotAxesData = { xLabel: "Frequency [Hz]", xRange: [1, 5], xFormatting: format, xAxis: 1,
      yLabel: "Gain [dB]", yRange: [-40, 40], yFormatting: format, yAxis: 2, logarithmic: false, decibelsY: true };
    const raw: [number, number][] = [[1, 0.01], [2, 0.1], [3, 0], [4, 1], [5, 10]];
    const db: ([number, number] | null)[] = [[1, -40], [2, -20], null, [4, 0], [5, 20]];
    const plot: AnalysisPlot = { title: "AC amplitude", ...axes,
      curves: [{ name: "V(out)", amplitudePoints: variant === "fixed" ? undefined : raw, points: db }] };
    const plots = [plot];
    if (variant === "split")
    {
      plot.curves.push({ name: "V(in)", amplitudePoints: raw, points: raw });
      plot.savedRows = [{ ...axes, indexes: [1], yAxis: 3, decibelsY: false, yLabel: "Input", yRange: [0, 10] },
        { ...axes, indexes: [0] }];
    }
    if (variant === "mixed") { plots.push({ ...plot, title: "Different analysis", xAxis: 8, curves: [{ name: "Other", points: db }] }); }
    let id = "gain";
    let active = structuredClone(plots);
    let saved = structuredClone(plots);
    const status = () =>
    {
      const result = { id, title: "AC frequency response", curveWidth: 1, domain: "archive", engine: "TDR", summary: "Filter.tdr",
        table: { columns: [], rows: [] }, archive: { plots: active } };
      return structuredClone({ sources: [], canRepeat: false, helpAvailable: true, result, pages: [{ id, name: result.title, title: result.title, summary: result.summary }] });
    };
    const stages: unknown[] = [];
    Object.assign(window, { isTauri: true, stages, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return status(); }
        if (command === "interactive_status") { return { owner: "fixture:[]", epoch: "1", mode: "dc", running: false, busy: false, analysis: status() }; }
        if (command === "result_defaults") { return { curveWidth: 1, vectorStyle: 0 }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "validate_axis_presentation") { return structuredClone(args.presentation); }
        if (command === "copy_result_selection" && args instanceof Uint8Array)
        {
          const length = new DataView(args.buffer, args.byteOffset, args.byteLength).getUint32(0, true);
          Reflect.set(window, "copied", JSON.parse(new TextDecoder().decode(args.subarray(4, 4 + length))).text);
          return "token";
        }
        if (command === "stage_result_archive_axis")
        {
          const row = active[0].savedRows?.[(args.axis as { rowY: number }).rowY];
          if (args.pageId !== id || args.plot !== 0 || (!row && args.axis !== "y")) { throw new Error("Wrong target"); }
          const target = row ?? active[0];
          const previous = args.previous as AxisPresentation;
          if (previous.title !== target.yLabel || previous.scale !== (target.decibelsY ? "decibels" : target.logarithmicY ? "logarithmic" : "linear"))
          {
            throw new Error("Stale axis");
          }
          stages.push(args);
          const next = args.presentation as AxisPresentation;
          target.yLabel = next.title;
          target.yRange = [next.lower, next.upper];
          target.decibelsY = next.scale === "decibels";
          target.logarithmicY = next.scale === "logarithmic";
          active[0].curves[row?.indexes[0] ?? 0].points = target.decibelsY ? db : raw;
          return;
        }
        if (command === "save_result_archive") { saved = structuredClone(active); return status(); }
        if (command === "open_result_archive") { active = structuredClone(saved); id = "reopened"; return status(); }
        return { ...structuredClone(empty), interactiveOwner: "fixture:[]", documentId: "fixture" };
      },
    } });
  }, { variant, empty: emptySnapshot });
  await page.goto("/");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const toolbar = results.getByRole("toolbar", { name: "Results tools" });
  async function edit(axis = "y")
  {
    await results.getByLabel("Result axis", { exact: true }).selectOption(axis);
    await results.getByRole("button", { name: "Axis properties...", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: axis.toUpperCase() + " axis properties" });
    return { dialog, scale: dialog.getByLabel("Scale", { exact: true }), title: dialog.getByLabel("Title", { exact: true }),
      apply: async () => { await dialog.getByRole("button", { name: "OK", exact: true }).click(); await expect(dialog).toBeHidden(); } };
  }
  async function reopen()
  {
    await toolbar.getByRole("button", { name: "Save", exact: true }).click();
    await toolbar.getByRole("button", { name: "Open", exact: true }).click();
  }
  return { results, toolbar, edit, reopen };
}

test("native dB uses linear tick positions, skips zero and restores the original curve after a scale edit", async ({ page }) =>
{
  const { results, toolbar, edit, reopen } = await open(page);
  const ticks = results.locator('[data-axis-tick="y"]');
  const traces = results.locator(".curve-line");
  await expect(ticks).toHaveText(["-40", "-20", "0", "20", "40"]);
  await expect(traces).toHaveCount(2);
  await toolbar.getByRole("button", { name: "Cursor", exact: true }).click();
  await results.getByRole("button", { name: "Cursor A", exact: true }).click();
  const position = await traces.first().evaluate((line: SVGPolylineElement) =>
  {
    const { x, y } = line.points.getItem(1).matrixTransform(line.getScreenCTM()!);
    return { x, y };
  });
  await page.mouse.click(position.x, position.y);
  const readout = results.getByRole("region", { name: "Cursor A readout" });
  await expect(readout).toContainText("Gain [dB]-20.00000000");
  await page.keyboard.press("ArrowRight");
  await expect(readout).toContainText("Sample4");
  await page.keyboard.press("ArrowLeft");
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const table = results.getByRole("table", { name: "Archived analysis values" });
  await expect(table.locator("tbody tr").nth(2).locator("td")).toHaveText(["3", "—"]);
  async function checkCopy(text: string)
  {
    await results.getByRole("menubar").getByRole("menuitem", { name: "Edit", exact: true }).click();
    await results.getByRole("menuitem", { name: /^Copy all\b/ }).click();
    await expect.poll(() => page.evaluate(() => Reflect.get(window, "copied"))).toContain(text);
  }
  await checkCopy("V(out) [dB]\r\n1\t-40\r\n2\t-20\r\n3\t\r\n4\t0\r\n5\t20");
  await results.getByRole("tab", { name: "Curves", exact: true }).click();
  const axis = await edit();
  await expect(axis.scale).toHaveValue("decibels");
  if (process.env.TIARA_TEXT_SCREENSHOTS) { await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/axis-decibels.png" }); }
  await axis.scale.selectOption("linear");
  await expect(axis.title).toHaveValue("Gain");
  await expect(axis.dialog.getByLabel("Lower limit")).toHaveValue("0");
  await expect(axis.dialog.getByLabel("Upper limit")).toHaveValue("10");
  await axis.apply();
  await expect(traces).toHaveCount(1);
  await expect(readout).toContainText("Gain0.1000000000");
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(table.locator("thead th")).toHaveText(["Frequency [Hz]", "Gain"]);
  await expect(table.locator("tbody tr").nth(2).locator("td")).toHaveText(["3", "0"]);
  await checkCopy("V(out)\r\n1\t0.01\r\n2\t0.1\r\n3\t0\r\n4\t1\r\n5\t10");
  await results.getByRole("tab", { name: "Curves", exact: true }).click();
  await reopen();
  await expect(traces).toHaveCount(1);
  await edit();
  await expect(axis.scale).toHaveValue("linear");
  await axis.scale.selectOption("logarithmic");
  await expect(axis.dialog.getByLabel("Lower limit")).toHaveValue("0.01");
  await axis.apply();
  await expect(traces).toHaveCount(2);
  await edit();
  await axis.scale.selectOption("decibels");
  await expect(axis.title).toHaveValue("Gain [dB]");
  await expect(axis.dialog.getByLabel("Lower limit")).toHaveValue("-40");
  await axis.apply();
  await expect(ticks).toHaveText(["-40", "-25", "-10", "5", "20"]);
  await toolbar.getByRole("button", { name: "Zoom in", exact: true }).click();
  const [start, end] = await results.locator("svg.result-canvas").evaluate((svg: SVGSVGElement) =>
    [[120, 107.5], [760, 262.5]].map(([x, y]) =>
    {
      const point = new DOMPoint(x, y).matrixTransform(svg.getScreenCTM()!);
      return { x: point.x, y: point.y };
    }));
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y);
  await page.mouse.up();
  await edit();
  expect(Number(await axis.dialog.getByLabel("Lower limit").inputValue())).toBeCloseTo(-25, 0);
  expect(Number(await axis.dialog.getByLabel("Upper limit").inputValue())).toBeCloseTo(5, 0);
  await axis.dialog.getByRole("button", { name: "Cancel" }).click();
  expect(await page.evaluate(() => Reflect.get(window, "stages"))).toMatchObject([
    { axis: "y", pageId: "gain", previous: { scale: "decibels" }, presentation: { scale: "linear" } },
    { axis: "y", pageId: "reopened", presentation: { scale: "logarithmic" } },
    { axis: "y", pageId: "reopened", presentation: { scale: "decibels" } },
  ]);
});

test("split rows keep separate units and saved raw points when editing a reordered curve", async ({ page }) =>
{
  const { results, edit, reopen } = await open(page, "split");
  const titles = results.locator('[data-axis-title="y"]');
  await expect(titles).toHaveText(["Input", "Gain [dB]"]);
  const axis = await edit();
  await expect(axis.scale).toHaveValue("linear");
  await axis.title.fill("Input response (dB)");
  await axis.scale.selectOption("decibels");
  await axis.apply();
  await expect(titles).toHaveText(["Input response (dB)", "Gain [dB]"]);
  await results.getByLabel("Result row").selectOption({ value: "1" });
  await edit();
  await axis.scale.selectOption("linear");
  await axis.apply();
  await expect(titles).toHaveText(["Input response (dB)", "Gain"]);
  await reopen();
  await expect(titles).toHaveText(["Input response (dB)", "Gain"]);
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const table = results.getByRole("table", { name: "Archived analysis values" });
  await expect(table.locator("tbody tr").nth(1).locator("td")).toHaveText(["2", "0.1"]);
  await results.getByLabel("Curve", { exact: true }).selectOption("1");
  await expect(table.locator("tbody tr").nth(1).locator("td")).toHaveText(["2", "-20"]);
  await expect(table.locator("thead th")).toHaveText(["Frequency [Hz]", "Input response (dB)"]);
  expect(await page.evaluate(() => Reflect.get(window, "stages"))).toMatchObject([
    { axis: { rowY: 0 }, presentation: { scale: "decibels" } }, { axis: { rowY: 1 }, presentation: { scale: "linear" } },
  ]);
});

for (const variant of ["fixed", "mixed"] as const)
{
  test("unsupported " + variant + " axes preserve dB and never expose dB on X", async ({ page }) =>
  {
    const { edit } = await open(page, variant);
    const axis = await edit("x");
    await expect(axis.scale.locator("option")).toHaveText(["Linear", "Logarithmic"]);
    await axis.dialog.getByRole("button", { name: "Cancel" }).click();
    const y = await edit();
    await expect(y.scale).toHaveValue("decibels");
    await expect(y.scale).toBeDisabled();
  });
}
