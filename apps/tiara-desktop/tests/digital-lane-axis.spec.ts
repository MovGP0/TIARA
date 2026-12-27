import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AxisFont, AxisPresentation } from "../src/analysis-results/axes";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, empty =>
  {
    const axisFont: AxisFont = { family: "Verdana", sizePoints: 11, bold: true, italic: false, underline: false, strikeout: false, color: "#7fb4eb" };
    const numberFont: AxisFont = { ...axisFont, family: "Consolas", sizePoints: 10, bold: false, color: "#efc566" };
    const format = { divisions: 3, precision: 0, numberFormat: "decimal", divideByFactor: 0, axisFont, numberFont };
    const events = [{ time: 0, value: "0" }, { time: 1, value: "Z" }, { time: 1, value: "1" }, { time: 2, value: "X" }];
    const lane = (sourceName: string, yAxis: number, caption = "", unitSuffix = "", sharedAxis = false) => ({
      sourceName, name: caption + unitSuffix || sourceName, yAxis, caption, unitSuffix, sharedAxis, yFormatting: format,
      members: [] as string[], events, captionFont: axisFont, pen: { lineStyle: "solid", lineWidth: 1, color: null },
    });
    const lanes = [lane("CLOCK", 73), { ...lane("DATA", 16, "Data", " [bus]"), members: ["D1", "D0"],
      events: [{ time: 0, value: "01" }, { time: 1, value: "X1" }, { time: 2, value: "Z0" }] },
      lane("READY", 22, "Ready", "", true), lane("ACK", 22, "Ready", "", true)];
    let active = structuredClone(lanes);
    let saved = structuredClone(lanes);
    let id = "timing";
    const status = () =>
    {
      const result = { id, title: "Digital timing", curveWidth: 1, domain: "archive", engine: "TDR", summary: "Logic.tdr",
        table: { columns: [], rows: [] }, archive: { plots: [{ title: "Bus timing", curves: [], digital: active, xAxis: 8,
          xLabel: "Time [s]", xRange: [0, 3], xFormatting: { ...format, divideByFactor: 1 }, yLabel: "Logic state", logarithmic: false }] } };
      return structuredClone({ sources: [], canRepeat: false, helpAvailable: true, result, pages: [{ id, name: result.title, title: result.title, summary: result.summary }] });
    };
    const stages: unknown[] = [];
    Object.assign(window, { isTauri: true, stages, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return status(); }
        if (command === "interactive_status")
        {
          return { owner: "fixture:[]", epoch: "1", mode: "dc", running: false, busy: false, analysis: status() };
        }
        if (command === "result_defaults") { return { curveWidth: 1, vectorStyle: 0 }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "validate_axis_presentation") { return structuredClone(args.presentation); }
        if (command === "choose_axis_font") { return { ...numberFont, family: "Georgia", italic: true }; }
        if (command === "stage_result_archive_axis")
        {
          const axis = (args.axis as { lane: number }).lane;
          const current = active.find(item => item.yAxis === axis);
          if (!current || current.sharedAxis || args.pageId !== id || args.plot !== 0) { throw new Error("Wrong lane"); }
          const previous = args.previous as AxisPresentation;
          if (previous.title !== current.caption + current.unitSuffix || previous.axisFont.family !== current.yFormatting.axisFont.family)
          {
            throw new Error("Stale lane properties");
          }
          const next = args.presentation as AxisPresentation;
          if (next.title === "Refuse") { throw new Error("The lane caption cannot be saved."); }
          stages.push(args);
          current.unitSuffix = next.title.endsWith(current.unitSuffix) ? current.unitSuffix : "";
          current.caption = next.title.slice(0, next.title.length - current.unitSuffix.length);
          current.name = next.title || current.sourceName;
          current.yFormatting = { ...format, axisFont: next.axisFont, numberFont: next.numberFont };
          current.captionFont = next.axisFont;
          return;
        }
        if (command === "save_result_archive")
        {
          if (args.pageId !== id || args.plots) { throw new Error("Expected an archive save."); }
          saved = structuredClone(active);
          Reflect.set(window, "savedLanes", saved);
          return status();
        }
        if (command === "open_result_archive")
        {
          active = structuredClone(saved);
          id = "reopened";
          return status();
        }
        return { ...structuredClone(empty), interactiveOwner: "fixture:[]", documentId: "fixture" };
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
});

test("open a saved lane, edit its caption and fonts, save and reopen the same transitions", async ({ page }) =>
{
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const toolbar = results.getByRole("toolbar", { name: "Results tools" });
  const dialog = page.getByRole("dialog", { name: "Digital lane axis properties" });
  const lane = results.locator('[data-lane-axis="16"]');
  const scalar = results.locator('[data-lane-axis="73"]');
  const paths = () => results.locator(".digital-waveform path").evaluateAll(items => items.map(item => item.getAttribute("d")));
  await expect(lane).toBeVisible();
  const before = await paths();
  await lane.dblclick();
  await expect(dialog.getByLabel("Caption", { exact: true })).toHaveValue("Data [bus]");
  await expect(dialog.getByLabel("Caption font family")).toHaveValue("Verdana");
  await expect(dialog.getByLabel("State font family")).toHaveValue("Consolas");
  await expect(dialog.getByLabel("Lower limit")).toHaveCount(0);
  await expect(dialog.getByLabel("Number format")).toHaveCount(0);
  await dialog.getByLabel("Caption", { exact: true }).fill("Payload [bus]");
  await dialog.getByRole("button", { name: "Choose caption font" }).click();
  await dialog.getByLabel("State font bold").check();
  await dialog.getByLabel("State font size").fill("12");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/digital-lane-axis.png" });
  }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(lane).toHaveAccessibleName(/Payload \[bus\]/);
  await expect(lane).toHaveCSS("font-family", "Georgia");
  await expect(scalar).toHaveCSS("font-family", "Verdana");
  await expect(results.locator(".digital-waveform").nth(1).locator("text").first()).toHaveCSS("font-weight", "700");
  await expect(results.locator('[data-axis-title="x"]')).toHaveText("Time [s]");
  await expect(results.getByLabel("Show Payload [bus]")).toBeChecked();
  await expect(results.getByText("Automatic axis range")).toBeDisabled();
  expect(await paths()).toEqual(before);
  expect(await page.evaluate(() => Reflect.get(window, "stages"))).toMatchObject([{
    pageId: "timing", plot: 0, axis: { lane: 16 },
    previous: { title: "Data [bus]", lower: 0, upper: 1, manualScale: true, precision: 0, divideByFactor: 0 },
    presentation: { title: "Payload [bus]", axisFont: { family: "Georgia" }, numberFont: { bold: true, sizePoints: 12 } },
  }]);
  await toolbar.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "savedLanes")?.[1].caption)).toBe("Payload");
  await toolbar.getByRole("button", { name: "Open", exact: true }).click();
  await expect(results.getByLabel("Result axis", { exact: true })).toHaveValue("x");
  await expect(lane).toHaveCSS("font-family", "Georgia");
  expect(await paths()).toEqual(before);
  await results.getByLabel("Result axis", { exact: true }).selectOption({ label: "Lane 2 · Payload [bus]" });
  await results.getByRole("button", { name: "Axis properties...", exact: true }).click();
  await expect(dialog.getByLabel("Caption", { exact: true })).toHaveValue("Payload [bus]");
  await expect(dialog.getByLabel("State font bold")).toBeChecked();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  expect(await page.evaluate(() => Reflect.get(window, "stages"))).toHaveLength(1);
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await results.getByLabel("Curve", { exact: true }).selectOption({ label: "Payload [bus]" });
  const table = results.getByRole("table", { name: "Digital transitions" });
  await expect(table.locator("tbody tr")).toHaveText(["001", "1X1", "2Z0"]);
  await results.getByLabel("Curve", { exact: true }).selectOption({ label: "CLOCK" });
  await expect(table.locator("tbody tr")).toHaveText(["00", "1Z", "11", "2X"]);
});

test("empty captions, refused changes and shared Y axes never alter the source signal", async ({ page }) =>
{
  const scalar = page.locator('[data-lane-axis="73"]');
  const dialog = page.getByRole("dialog", { name: "Digital lane axis properties" });
  const caption = dialog.getByLabel("Caption", { exact: true });
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  await scalar.press("Enter");
  await expect(caption).toHaveValue("");
  await caption.fill("Refuse");
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("cannot be saved");
  await page.keyboard.press("Escape");
  await expect(scalar).toHaveAccessibleName(/CLOCK/);
  await page.locator('[data-lane-axis="22"]').first().dblclick();
  await expect(dialog).toContainText("This axis is shared");
  await expect(caption).toBeDisabled();
  await expect(ok).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  expect(await page.evaluate(() => Reflect.get(window, "stages"))).toEqual([]);
  await scalar.dblclick();
  await caption.fill("Oscillator");
  await ok.click();
  await expect(scalar).toHaveAccessibleName(/Oscillator/);
  await scalar.dblclick();
  await expect(caption).toHaveValue("Oscillator");
  await caption.clear();
  await ok.click();
  await expect(scalar).toHaveAccessibleName(/CLOCK/);
  await page.locator('[data-axis-title="x"]').last().dblclick();
  await expect(page.getByRole("dialog", { name: "X axis properties" })).toBeVisible();
});
