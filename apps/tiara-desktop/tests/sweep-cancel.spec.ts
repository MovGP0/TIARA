import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

interface SweepFixture
{
  runs: { runId: string; request: { type: string } }[];
  stops: string[];
  rejectStop: boolean;
  finishing: boolean;
  finish: () => void;
}

async function setup(page: Page)
{
  await mockTauri(page, (empty) =>
  {
    const snapshot = { ...empty, parts: [{ id: 1, kind: "V", label: "V1", value: "1", at: { x: 12, y: 12 },
      rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
    const sweep: SweepFixture = { runs: [], stops: [], finishing: false, rejectStop: false, finish: () => {} };
    let result: unknown = null;
    let cancelled = false;
    Object.assign(window, { sweep, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "analysis_status": return { sources: ["V1"], canRepeat: !!result, result };
          case "analysis_run":
          {
            sweep.runs.push({ runId: String(args.runId), request: args.request as { type: string } });
            cancelled = false;
            await new Promise<void>(resolve => { sweep.finish = resolve; });
            if (cancelled) { throw "Analysis cancelled."; }
            result = { title: "Transfer", engine: "Built-in solver", summary: "2 points", plots: [],
              table: { columns: ["Input", "V(out)"], rows: [[0, 0], [1, 0.5]] } };
            return result;
          }
          case "cancel_analysis_run":
            sweep.stops.push(String(args.runId));
            if (sweep.rejectStop) { throw "Cannot reach the worker."; }
            if (sweep.finishing || args.runId !== sweep.runs.at(-1)?.runId) { return false; }
            cancelled = true;
            return true;
          default: return snapshot;
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeEnabled();
}

function finish(page: Page)
{
  return page.evaluate(() => (window as unknown as { sweep: SweepFixture }).sweep.finish());
}

for (const mode of ["AC", "DC"])
{
  test(mode + " cancellation waits for workers, retains inputs and lets a new run retry", async ({ page }) =>
  {
    await setup(page);
    await page.keyboard.press(mode === "AC" ? "Control+Alt+a" : "Control+Alt+r");
    const dialog = page.getByRole("dialog", { name: mode + " Transfer Characteristic" });
    const start = dialog.getByRole("button", { name: "OK", exact: true });
    const points = dialog.getByLabel("Number of points");
    await points.fill("2500");
    await start.click();
    const progress = page.getByRole("dialog", { name: "Analysis in progress" });
    const stop = progress.getByRole("button", { name: "Cancel analysis" });
    await expect(stop).toBeFocused();
    if (mode === "AC" && process.env.TIARA_THREAD_SCREENSHOTS)
    {
      await page.screenshot({ path: process.env.TIARA_THREAD_SCREENSHOTS + "/cancel-analysis.png" });
    }
    if (mode === "AC") { await stop.click(); }
    else { await page.keyboard.press("Escape"); }
    await expect(progress.getByRole("status")).toHaveText("Cancelling analysis…");
    await expect(stop).toBeDisabled();
    await page.keyboard.press("Escape");
    await finish(page);
    await expect(dialog.getByRole("alert")).toHaveText("Analysis cancelled.");
    await expect(points).toHaveValue("2500");
    await expect(page.getByRole("tab", { name: "Table", includeHidden: true, exact: true })).toHaveCount(0);
    await start.click();
    await expect(stop).toBeEnabled();
    await finish(page);
    await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("V(out)");
    await page.keyboard.press("Control+Alt+l");
    await stop.click();
    await finish(page);
    await expect(page.getByRole("alert")).toContainText("Analysis cancelled.");
    await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("V(out)");
    const { runs, stops } = await page.evaluate(() =>
    {
      const { runs, stops } = (window as unknown as { sweep: SweepFixture }).sweep;
      return { runs, stops };
    });
    const type = mode === "AC" ? "acTransfer" : "dcTransfer";
    expect(runs.map(run => run.request.type)).toEqual([type, type, "repeat"]);
    expect(runs[0].request).toEqual(runs[1].request);
    expect(new Set(runs.map(run => run.runId)).size).toBe(3);
    expect(stops).toEqual([runs[0].runId, runs[2].runId]);
  });
}

test("a failed stop is retryable and a completed sweep wins a late cancellation", async ({ page }) =>
{
  await setup(page);
  await page.keyboard.press("Control+Alt+r");
  await page.getByRole("dialog").getByRole("button", { name: "OK", exact: true }).click();
  const progress = page.getByRole("dialog", { name: "Analysis in progress" });
  const stop = progress.getByRole("button", { name: "Cancel analysis" });
  await page.evaluate(() => { (window as unknown as { sweep: SweepFixture }).sweep.rejectStop = true; });
  await stop.click();
  await expect(progress.getByRole("alert")).toContainText("Cannot reach the worker.");
  await page.evaluate(() =>
  {
    const { sweep } = window as unknown as { sweep: SweepFixture };
    sweep.rejectStop = false;
    sweep.finishing = true;
  });
  await stop.click();
  await expect(progress.getByRole("status")).toHaveText("Finishing analysis…");
  await finish(page);
  await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("V(out)");
  await expect(page.getByRole("alert")).toHaveCount(0);
});
