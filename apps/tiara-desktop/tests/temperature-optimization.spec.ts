import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";

test("temperature optimization owns its job and leaves the previous report on failure or cancel", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const state = { ...empty, documentId: "test", parts: [{ id: 1, kind: "R", label: "R1", value: "1k", at: { x: 12, y: 12 },
      rotation: "None", mirrored: false, hidden: false, locked: false,
      pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] }] };
    let count = 0;
    let stop: (() => void) | null = null;
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: { session: string; draft: Record<string, string> }) =>
    {
      switch (command)
      {
        case "snapshot": return state;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "open_temperature_optimization":
          return { session: String(++count), documentId: "test", node: "2", control: "R1", target: "R2",
            draft: { celsius: "", ppm: "", volts: "", from: "1000", to: "4000" } };
        case "temperature_optimization":
          if (args.session !== String(count)) { throw new Error("stale session"); }
          if (args.draft.celsius !== "127" || args.draft.ppm !== "1000" || args.draft.volts !== "2.5") { throw new Error("wrong goal"); }
          if (args.draft.to === "1100") { throw new Error("Voltage outside bounds"); }
          if (count === 2) { await new Promise<void>((resolve) => { stop = resolve; }); }
          return { text: count === 1 ? "Suggested R1 at 27 °C = 2727.27 Ω" : "cancelled output" };
        case "cancel_temperature_optimization":
          if (args.session !== "2") { throw new Error("wrong cancellation"); }
          stop?.(); return;
        default: return null;
      }
    } } });
  }, emptySnapshot);
  await page.goto("/");
  const dialog = page.getByRole("dialog", { name: "Temperature Optimization" });
  async function prepare()
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="Optimization"]').hover();
    await page.locator('[data-command-id="TemperatureOptimization"]').click();
    await dialog.getByLabel("Resistor temperature").fill("127");
    await dialog.getByLabel("Temperature coefficient").fill("1000");
    await dialog.getByLabel("Voltage goal").fill("2.5");
  }
  await prepare();
  const result = page.getByText("Suggested R1 at 27 °C = 2727.27 Ω", { exact: false });
  await dialog.getByRole("button", { name: "Calculate" }).click();
  await expect(result).toBeVisible();
  await prepare();
  await dialog.getByLabel("Upper resistance").fill("1100");
  await dialog.getByRole("button", { name: "Calculate" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Voltage outside bounds");
  await dialog.getByLabel("Upper resistance").fill("4000");
  await dialog.getByRole("button", { name: "Calculate" }).click();
  await dialog.getByRole("button", { name: "Stop search" }).click();
  await expect(dialog).toBeHidden();
  await expect(result).toBeVisible();
});
