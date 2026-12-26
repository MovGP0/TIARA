import { expect, test, type Page } from "@playwright/test";
import { defaultAc, defaultDc, defaultTemperature, defaultTransient, type DcTransferSettings } from "../src/analysis";
import type { BatchSettings } from "../src/batch-simulation/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function openSweep(page: Page, batch: boolean, sources: string[], main: string, nested: string)
{
  const dcTransfer = { ...defaultDc, main: { ...defaultDc.main, input: main }, nested: { ...defaultDc.nested, input: nested } };
  await mockTauri(page, ({ snapshot, settings, inputs }) =>
  {
    const status = { sources: inputs, settings, result: null, canRepeat: false, helpAvailable: false };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "analysis_status": return status;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "open_batch_simulation": return {
          session: "sweep", sources: inputs, helpAvailable: false,
          settings: { ...settings, nestedEnabled: true, included: { transient: false, acTransfer: false, dcTransfer: true, noise: false },
            noise: { startFrequency: "10", endFrequency: "1meg", points: "100", signalAmplitude: "1m", diagrams: ["output"] } },
        };
        case "accept_batch_simulation":
          Object.assign(window, { submitted: (args.settings as BatchSettings).dcTransfer });
          return [];
        case "run_batch_simulation": return { status, issues: [] };
        case "analysis_run":
          Object.assign(window, { submitted: (args.request as { settings: DcTransferSettings }).settings });
          return { title: "DC Transfer Characteristic", engine: "Built-in solver", summary: "2 points",
            table: { columns: ["POT RV1", "V(out)"], rows: [[20, 1], [80, 4]] } };
        default: return snapshot;
      }
    } } });
  }, {
    snapshot: { ...emptySnapshot, documentId: "dc-document", interactiveOwner: "dc-owner",
      parts: [{ id: 1, kind: "V", label: "V1", value: "5", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false,
        pins: [{ name: "1", offset: { x: 0, y: -3 } }, { name: "2", offset: { x: 0, y: 3 } }] }] },
    settings: { dcTransfer, acTransfer: defaultAc, transient: defaultTransient, temperature: defaultTemperature },
    inputs: sources,
  });
  await page.goto("/");
  const dialog = page.getByRole("dialog");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  if (batch)
  {
    await page.locator('[data-command-id="mnBatchSimulation"]').click();
    await dialog.getByRole("tab", { name: "DC Transfer", exact: true }).click();
  }
  else
  {
    await page.locator('[data-command-id="DCAnalysis"]').hover();
    await page.locator('[data-command-id="DCTransferCharacteristic"]').click();
  }
  return dialog;
}

for (const batch of [false, true])
{
  const title = batch ? "Batch Simulation" : "DC Transfer";
  test(`${title} restores only eligible DC inputs and sends the selected potentiometer and load`, async ({ page }) =>
  {
    const sources = ["V1", "I1", "Rload", "POT RV1", "PARAM POT_gain"];
    const dialog = await openSweep(page, batch, sources, "removed", "POT RV1");
    const input = dialog.getByLabel("Input", { exact: true });
    await expect(input).toHaveValue("V1");
    await expect(input.locator("option")).toHaveText(["Select an input", ...sources]);
    await expect(dialog.getByText("V", { exact: true })).toHaveCount(2);
    await input.selectOption("Rload");
    await expect(dialog.getByText("Ω", { exact: true })).toHaveCount(2);
    await input.selectOption("POT RV1");
    await expect(dialog.getByText("%", { exact: true })).toHaveCount(2);
    await dialog.getByLabel("Start value", { exact: true }).fill("20");
    await dialog.getByLabel("End value", { exact: true }).fill("80");
    await dialog.getByRole("tab", { name: "Nested sweep" }).click();
    await expect(input).toHaveValue("V1");
    await expect(input.locator("option")).toHaveText([
      batch ? "Select an input" : "(No nested sweep)", "V1", "I1", "Rload", "PARAM POT_gain",
    ]);
    await input.selectOption("I1");
    await expect(dialog.getByText("A", { exact: true })).toHaveCount(2);
    await input.selectOption("PARAM POT_gain");
    await expect(dialog.getByText("%", { exact: true })).toHaveCount(0);
    await expect(dialog.getByText("A", { exact: true })).toHaveCount(0);
    await input.selectOption("Rload");
    await expect(dialog.getByText("Ω", { exact: true })).toHaveCount(2);
    await dialog.getByLabel("Start value", { exact: true }).fill("1k");
    await dialog.getByLabel("End value", { exact: true }).fill("2k");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    expect(await page.evaluate(() => (window as unknown as { submitted: DcTransferSettings }).submitted)).toMatchObject({
      main: { input: "POT RV1", start: "20", end: "80" },
      nested: { input: "Rload", start: "1k", end: "2k" },
    });
  });

  test(`${title} keeps the nested input empty when only a potentiometer exists`, async ({ page }) =>
  {
    const dialog = await openSweep(page, batch, ["POT Trim"], "pot trim", "obsolete");
    const input = dialog.getByLabel("Input", { exact: true });
    await expect(input).toHaveValue("POT Trim");
    await dialog.getByRole("tab", { name: "Nested sweep" }).click();
    await expect(input).toHaveValue("");
    await expect(input.locator("option")).toHaveCount(1);
    await expect(dialog.getByText("%", { exact: true })).toHaveCount(0);
  });
}
