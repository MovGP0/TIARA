import { expect, test, type Page } from "@playwright/test";
import { defaultAc, defaultDc, defaultTransient } from "../src/analysis";
import type { AnalysisRun, AnalysisStatus } from "../src/analysis";
import type { BatchSettings } from "../src/batch-simulation/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("Batch Simulation opens by menu and shortcut, then validates and closes before dispatch",
  async ({ page }) => exerciseBatch(page, false));
test("Batch Simulation shows successful results after a skipped AC request",
  async ({ page }) => exerciseBatch(page, true));
test("native Batch Simulation reloads the sheet after collecting the switching selector",
  async ({ page }) => exerciseBatch(page, true, "tsc"));

async function exerciseBatch(page: Page, missingProbe: boolean, format: "tsm" | "tsc" = "tsm")
{
  await mockTauri(page, ({ snapshot, settings }) =>
  {
    let session = 0;
    let accepted: BatchSettings | undefined;
    let status: AnalysisStatus = { sources: ["V1", "I1", "PARAM Gain"], result: null, canRepeat: false, helpAvailable: false, pages: [] };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, { isTauri: true, calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      switch (command)
      {
        case "analysis_status": return status;
        case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", page: null, running: false, busy: false, session: null, notice: null, analysis: status };
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "open_batch_simulation": return { session: `batch-${++session}`, settings, sources: status.sources, helpAvailable: false };
        case "cancel_batch_simulation": return null;
        case "accept_batch_simulation": {
          const draft = args.settings as BatchSettings;
          if (draft.noise.points === "bad") { return [{ analysis: "noise", message: "Number of points must be an integer." }]; }
          accepted = draft;
          return [];
        }
        case "run_batch_simulation": {
          if (!accepted) { throw new Error("Missing accepted batch settings."); }
          if (document.querySelector("dialog[open]")) { throw new Error("The batch dialog is still open."); }
          const result: AnalysisRun = {
            id: "batch-noise", title: "Output Noise", engine: "Built-in solver", summary: "2 points",
            domain: "frequency", table: { columns: ["Frequency [Hz]", "Output [V/√Hz]"], rows: [[20, 1e-9], [200, 1e-9]] },
            plots: [{ title: "Output Noise", xLabel: "Frequency [Hz]", yLabel: "Output noise [V/√Hz]", logarithmic: true,
              curves: [{ name: "Output", points: [[20, 1e-9], [200, 1e-9]] }] }],
          };
          status = { ...status, canRepeat: true, repeatNoise: true, result, pages: [
            { id: "batch-transient", name: "Transient Analysis", title: "Transient Analysis", summary: "2 points" },
            { id: "batch-noise", name: result.title, title: result.title, summary: result.summary },
          ] };
          const issues = accepted.included.acTransfer && accepted.acTransfer.loopGainOnly
            ? [{ analysis: "acTransfer", message: "Show Loop Gain output only requires a loop-gain probe." }] : [];
          return { status, issues };
        }
        default: return snapshot;
      }
    } } });
  }, {
    snapshot: { ...emptySnapshot, format, documentId: "batch-document", interactiveOwner: "batch-owner" },
    settings: {
      transient: defaultTransient, acTransfer: { ...defaultAc, loopGainOnly: missingProbe },
      dcTransfer: { ...defaultDc, main: { ...defaultDc.main, input: "V1" }, nested: { ...defaultDc.nested, input: "I1" } },
      nestedEnabled: false,
      noise: { startFrequency: "10", endFrequency: "1meg", points: "100", signalAmplitude: "1m", diagrams: ["output"] },
      included: { transient: false, acTransfer: false, dcTransfer: false, noise: false },
    } satisfies BatchSettings,
  });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="mnBatchSimulation"]').click();
  const dialog = page.getByRole("dialog", { name: "Batch Simulation" });
  await expect(dialog.getByRole("tabpanel", { name: "Transient" })).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await page.keyboard.press("Control+Alt+b");
  await dialog.getByLabel("Add Transient to batch").check();
  await dialog.getByLabel("Maximum time step [s]").fill("5p");
  if (missingProbe)
  {
    await dialog.getByLabel("Use switch model").check();
  }
  await dialog.getByRole("tab", { name: "AC Transfer", exact: true }).click();
  await dialog.getByLabel("Start frequency [Hz]").fill("1k");
  if (missingProbe)
  {
    await dialog.getByLabel("Add AC Transfer to batch").check();
    await expect(dialog.getByLabel("Show Loop Gain output only")).toHaveCount(0);
  }
  await dialog.getByRole("tab", { name: "DC Transfer", exact: true }).click();
  await expect(dialog.getByLabel("Input")).toHaveValue("V1");
  await expect(dialog.getByText("V", { exact: true })).toHaveCount(2);
  await dialog.getByRole("tab", { name: "Nested sweep" }).click();
  await expect(dialog.getByLabel("Input")).toHaveValue("I1");
  await expect(dialog.getByText("A", { exact: true })).toHaveCount(2);
  await dialog.getByLabel("Input").selectOption("PARAM Gain");
  await expect(dialog.getByText("A", { exact: true })).toHaveCount(0);
  await dialog.getByLabel("Enable nested sweep").check();
  await dialog.getByRole("tab", { name: "Noise", exact: true }).click();
  await expect(dialog.getByLabel("S/N signal amplitude")).toHaveValue("1m");
  await dialog.getByLabel("Number of points").fill("bad");
  await dialog.getByRole("tab", { name: "Transient", exact: true }).click();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Noise");
  await expect(dialog.getByRole("tab", { name: "Noise", exact: true })).toHaveAttribute("aria-selected", "true");
  await dialog.getByLabel("Number of points").fill("80");
  await dialog.getByLabel("Add Noise to batch").check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  if (missingProbe) { await expect(page.getByText(/AC Transfer — .*loop-gain probe/)).toBeVisible(); }
  await page.getByRole("button", { name: "Open Analysis results", exact: true }).click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await expect(results.getByRole("tab", { name: "Transient Analysis", exact: true })).toBeVisible();
  await expect(results.getByRole("tab", { name: "Output Noise", exact: true })).toHaveAttribute("aria-selected", "true");
  await expect(results.getByRole("img", { name: "Output Noise interactive plot" })).toBeVisible();

  const allCalls = await page.evaluate(() => (window as unknown as { calls: { command: string; args: unknown }[] }).calls);
  if (format === "tsc")
  {
    const commands = allCalls.map(({ command }) => command);
    for (const [index, command] of commands.entries())
    {
      if (command === "accept_batch_simulation") { expect(commands[index + 1]).toBe("snapshot"); }
    }
  }
  const calls = allCalls.filter(({ command }) => command.includes("batch_simulation"));
  expect(calls.map(({ command }) => command)).toEqual([
    "open_batch_simulation", "cancel_batch_simulation", "open_batch_simulation", "accept_batch_simulation", "accept_batch_simulation", "run_batch_simulation",
  ]);
  expect(calls[4].args).toMatchObject({ session: "batch-2", settings: {
    transient: { maxStep: "5p", useSwitchModel: missingProbe }, acTransfer: { startFrequency: "1k", loopGainOnly: missingProbe }, nestedEnabled: true,
    included: { transient: true, acTransfer: missingProbe, dcTransfer: false, noise: true },
    noise: { points: "80" },
  } });
}
