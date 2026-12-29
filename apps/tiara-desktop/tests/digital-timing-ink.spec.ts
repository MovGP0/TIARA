import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("the 800 ns HDL comparison keeps tick labels apart and archive colors intact across themes", async ({ page }) =>
{
  await mockTauri(page, empty =>
  {
    const font = { family: "Arial", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: "#000000" };
    const format = { divisions: 10, precision: 3, numberFormat: "engineering", divideByFactor: 1, axisFont: font, numberFont: font };
    const digital = ["Sum_VHDL", "Carry_VHDL", "Sum_Verilog", "Carry_Verilog"].map((name, i) => ({
      name, sourceName: name, yAxis: i + 1, caption: name, unitSuffix: "", sharedAxis: false,
      captionFont: font, yFormatting: format, pen: { lineStyle: "solid", lineWidth: 1, color: "#0048a0" },
      members: [], events: [{ time: 0, value: "0" }, { time: i % 2 ? 317e-9 : 106e-9, value: "1" }],
    }));
    const result = { id: "timing", title: "Digital timing", curveWidth: 1, domain: "archive", engine: "TDR", summary: "CompareAdders",
      table: { columns: [], rows: [] }, archive: { plots: [{ title: "Timing", curves: [], digital, xAxis: 0,
        xLabel: "Time (s)", xRange: [0, 800e-9], xFormatting: format, yLabel: "Logic state", logarithmic: false }] } };
    const analysis = { sources: [], canRepeat: false, result, pages: [{ id: result.id, name: result.title, title: result.title, summary: result.summary }] };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string) =>
      {
        if (command === "analysis_status") return analysis;
        if (command === "interactive_status") return { owner: "fixture:[]", epoch: "1", mode: "dc", running: false, busy: false, analysis };
        if (command === "result_defaults") return { curveWidth: 1, vectorStyle: 0 };
        if (command === "library_snapshot") return { installed: false, totalModels: 0, categories: [], groups: [] };
        if (command === "symbol_libraries") return [];
        return { ...empty, interactiveOwner: "fixture:[]", documentId: "fixture" };
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const plot = page.getByRole("img", { name: "Digital waveforms" });
  const ticks = plot.locator("[data-axis-tick=x]");
  const path = plot.locator(".digital-waveform path").first();
  const caption = plot.locator("[data-lane-axis]").first();
  const theme = page.locator(".results-theme select");
  for (const mode of ["dark", "light", "contrast", "dark"])
  {
    await theme.selectOption(mode);
    await expect(ticks).toHaveCount(11);
    await expect(ticks.last()).toHaveText("800.000n");
    const boxes = await ticks.evaluateAll(nodes => nodes.map(node => node.getBoundingClientRect().toJSON()));
    for (let i = 1; i < boxes.length; i++) expect(boxes[i].left).toBeGreaterThan(boxes[i-1].right);
    expect(boxes.at(-1).right).toBeLessThanOrEqual(await plot.evaluate(node => node.getBoundingClientRect().right));
    if (mode === "light") {
      await expect(caption).toHaveCSS("fill", "rgb(0, 0, 0)");
      await expect(path).toHaveCSS("stroke", "rgb(0, 72, 160)");
    } else {
      await expect(caption).not.toHaveCSS("fill", "rgb(0, 0, 0)");
      await expect(ticks.last()).not.toHaveCSS("fill", "rgb(0, 0, 0)");
      await expect(path).not.toHaveCSS("stroke", "rgb(0, 72, 160)");
    }
  }
  await page.emulateMedia({ media: "print" });
  await expect(caption).toHaveCSS("fill", "rgb(0, 0, 0)");
  await expect(path).toHaveCSS("stroke", "rgb(0, 72, 160)");
});
