import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

for (const network of [true, false])
{
  const title = network ? "Network Analysis" : "AC Multisine Analysis";
  test(`${title} validates setup, publishes results and retains accepted edits`, async ({ page }, info) =>
  {
    await mockTauri(page, empty =>
    {
      const snapshot = { ...empty, documentId: "ac", interactiveOwner: "ac:1", format: "tsm", access: "edit",
        parts: ["V", "NetworkAnalyzer"].map((kind, i) => ({ id: i + 1, kind, label: i ? "VNA1" : "V1", value: "",
          at: { x: 15 + i * 18, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] })) };
      Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
        invoke: async (command: string, args: { request?: { type: string; settings: Record<string, unknown> } }) =>
        {
          if (command === "analysis_status") { return { sources: ["V1", "I1"], canRepeat: false, helpAvailable: false }; }
          if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
          if (command !== "analysis_run") { return structuredClone(snapshot); }
          if (args.request?.type !== "frequency") { throw new Error("Wrong analysis"); }
          const config = args.request.settings;
          if (config.kind === "network")
          {
            if (config.analyzer !== "VNA1" || config.mode !== "reflection" || config.entry !== 0) { throw new Error("Wrong port"); }
            if (config.reference !== "75") { throw new Error("Invalid reference"); }
          }
          else
          {
            if (config.source !== "V1" || config.impulseWidth !== null) { throw new Error("Wrong signal"); }
            if (config.cycles !== 4) { throw new Error("Adjust cycles"); }
          }
          return { id: "ac-1", title: "Response", summary: "Voltage gain", engine: "Built-in solver", domain: "frequency",
            table: { columns: ["frequency", "H(load)", "P(load)"], rows: [[1000, 0.5, 0], [2000, 0.5, 0]] }, plots: [] };
        },
      } });
    }, emptySnapshot);
    await page.goto("/");
    const open = async () =>
    {
      await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
      await page.locator('[data-command-id="ACAnalysis"]').hover();
      await page.locator(`[data-command-id="${network ? "NetworkAnalysisMnu" : "ACMultiSine"}"]`).click();
    };
    await open();
    const dialog = page.getByRole("dialog", { name: title });
    const field = dialog.getByLabel(network ? "Reference (Ω)" : "Cycles", { exact: true });
    await expect(field).toBeVisible();
    await dialog.screenshot({ path: info.outputPath(network ? "network.png" : "multisine.png") });
    if (network)
    {
      await dialog.getByLabel("Mode").selectOption("reflection");
      await expect(dialog.getByLabel("Port pair")).toHaveValue("0");
    }
    else
    {
      await expect(dialog.getByLabel("Impulse width")).toBeDisabled();
      await dialog.getByLabel("Input signal").selectOption("impulse");
      await expect(dialog.getByLabel("Impulse width")).toBeEnabled();
      await dialog.getByLabel("Input signal").selectOption("multisine");
    }
    await field.press("Enter");
    await expect(dialog.getByRole("alert")).toContainText(network ? "Invalid reference" : "Adjust cycles");
    await field.fill(network ? "75" : "4");
    await field.press("Enter");
    await expect(dialog).toHaveCount(0);
    await open();
    await expect(field).toHaveValue(network ? "75" : "4");
    await dialog.getByRole("button", { name: "Cancel" }).click();
  });
}
