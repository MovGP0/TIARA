import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun } from "../src/analysis";
import { mockTauri } from "./fixtures/tauri";

test("CSD exports the active diagram selection, handles cancellation and opens a real-valued table", async ({ page }) =>
{
  await mockTauri(page, empty =>
  {
    const rows = [[0, 0, 0.02], [0.001, 1, 0.01], [0.002, 1.5, 0.005], [0.003, 1.75, 0.0025]];
    const table = { columns: ["Time [s]", "V(out)", "I(V1)"], rows };
    let run: AnalysisRun = { id: "original", title: "Transient", engine: "Built-in solver", summary: "Filter.tsm", sampleRevision: "samples-1",
      domain: "time", table };
    const status = () => structuredClone({ canRepeat: false, helpAvailable: true, sources: [], result: run,
      pages: [{ id: run.id, name: run.title, title: run.title, summary: run.summary }] });
    const exports: unknown[] = [];
    Object.assign(window, { isTauri: true, csdExports: exports, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return status(); }
        if (command === "interactive_status") { return { owner: "fixture:[]", epoch: "1", mode: "dc", running: false, busy: false, analysis: status() }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "result_defaults") { return { curveWidth: 1, vectorStyle: 0 }; }
        if (command === "export_result_csd")
        {
          exports.push(args);
          if (exports.length === 1) { return null; }
          if (run.archive) { throw new Error("Cannot export digital waveforms as CSD."); }
          return "C:/results/filter.csd";
        }
        if (command === "open_result_archive")
        {
          if (Reflect.get(window, "bad")) { throw new Error("Invalid CSD header"); }
          run = Reflect.get(window, "digital") ? {
            id: "recorded", title: "Captured", engine: "TDR", domain: "archive", summary: "Recorded.tdr", table: { columns: [], rows: [] },
            archive: { plots: [
              { title: "Voltages", xLabel: "Time", yLabel: "Voltage", logarithmic: false, curves: [{ name: "V(out)", points: [[0, 0], [1, 1]] }] },
              { title: "Logic", xLabel: "Time", yLabel: "State", logarithmic: false, curves: [],
                digital: [{ name: "Clock", members: [], events: [{ time: 0, value: "0" }, { time: 1, value: "1" }] }] },
            ] },
          } : { id: "imported", title: "CSD transient", engine: "Common Simulation Data", summary: "filter.csd", domain: "time", table };
          return status();
        }
        return structuredClone({ ...empty, documentId: "fixture", interactiveOwner: "fixture:[]" });
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const open = results.getByRole("toolbar").getByRole("button", { name: "Open", exact: true });
  const exportCsd = async (screenshot = false) =>
  {
    await results.getByRole("menuitem", { name: "File", exact: true }).click();
    await results.getByRole("menuitem", { name: "Export", exact: true }).click();
    const item = results.getByRole("menuitem", { name: "Common Simulation Data (.csd)...", exact: true });
    await expect(item).toBeEnabled();
    if (screenshot && process.env.TIARA_TEXT_SCREENSHOTS)
    {
      await item.hover();
      await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/result-csd.png" });
    }
    await item.click();
  };
  const selection = results.getByLabel("Select I(V1)", { exact: true });
  await selection.check();
  await exportCsd(true);
  await expect(results.getByText(/^Saved /)).toHaveCount(0);
  await expect(selection).toBeChecked();
  await selection.uncheck();
  await exportCsd();
  await expect(results.getByRole("status")).toContainText("Saved C:/results/filter.csd");
  const source = { pageId: "original", name: "Transient", sampleRevision: "samples-1", plot: 0 };
  expect(await page.evaluate(() => Reflect.get(window, "csdExports"))).toEqual([{ ...source, selected: [1] }, { ...source, selected: [] }]);

  await expect(open).toHaveAttribute("title", /csd/);
  await open.click();
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const table = results.getByRole("table", { name: "Analysis values" });
  await expect(table.locator("thead th")).toHaveText(["Time [s]", "V(out)", "I(V1)"]);
  await expect(table.locator("tbody tr").nth(2).locator("td")).toHaveText([0.002, 1.5, 0.005].map(v => v.toPrecision(7)));
  await results.getByRole("menuitem", { name: "Process", exact: true }).click();
  await expect(results.getByRole("menuitem", { name: "Evaluate...", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.evaluate(() => Reflect.set(window, "bad", true));
  await open.click();
  await expect(results.getByRole("alert")).toContainText("Invalid CSD header");
  await expect(table).toBeVisible();
  await page.evaluate(() => { Object.assign(window, { bad: false, digital: true }); });
  await open.click();
  await results.getByLabel("Result diagram").selectOption({ label: "Logic" });
  await exportCsd();
  await expect(results.getByRole("alert")).toContainText("Cannot export digital waveforms as CSD.");
  expect(await page.evaluate(() => Reflect.get(window, "csdExports").at(-1))).toMatchObject({ pageId: "recorded", name: "Captured", plot: 1, selected: [] });
});
