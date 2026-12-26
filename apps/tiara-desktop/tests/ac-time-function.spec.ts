import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("AC Time Function validates cycles, keeps failures in the dialog and publishes the trace", async ({ page }) =>
{
  await mockTauri(page, empty =>
  {
    const snapshot = { ...empty, documentId: "steady", interactiveOwner: "steady:1", format: "tsc", access: "edit",
      parts: [{ id: 1, kind: "VG", label: "VG1", value: "", at: { x: 12, y: 12 },
        rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { request?: { type: string; cycles: number } }) =>
      {
        if (command === "analysis_status") { return { sources: [], canRepeat: false, helpAvailable: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command !== "analysis_run") { return structuredClone(snapshot); }
        if (args.request?.type !== "acTimeFunction") { throw new Error("Wrong analysis"); }
        if (args.request.cycles !== 2) { throw new Error("VG1 needs a sine wave."); }
        return { id: "steady-1", title: "AC Time Function", summary: "50 Hz · 2 cycles · Steady state",
          engine: "Built-in solver", domain: "time",
          table: { columns: ["Time (s)", "Output (V)"], rows: Array.from({ length: 257 }, (_, i) =>
            [i / 6400, Math.cos(2 * Math.PI * i / 128)]) } };
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="ACAnalysis"]').hover();
  await page.locator('[data-command-id="ACTimeFunctionMnu"]').click();
  const dialog = page.getByRole("dialog", { name: "AC Time Function" });
  const cycles = dialog.getByLabel("Cycles");
  await expect(cycles).toHaveValue("2");
  await cycles.fill("0");
  await cycles.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("1 to 100");
  await cycles.fill("1");
  await cycles.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("VG1");
  await cycles.fill("2");
  await cycles.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("checkbox", { name: "Output (V)" })).toBeChecked();
});
