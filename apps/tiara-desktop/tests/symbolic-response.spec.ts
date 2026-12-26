import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";

test("driven symbolic commands append to the Equation Editor and repeat only successful calculations", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const state = { ...empty, parts: [{ id: 1, kind: "V", label: "V1", value: "10", at: { x: 12, y: 12 },
      rotation: "None", mirrored: false, hidden: false, locked: false,
      pins: [{ name: "1", offset: { x: 0, y: -3 } }, { name: "2", offset: { x: 0, y: 3 } }] }] };
    let transientCount = 0;
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string) =>
    {
      switch (command)
      {
        case "snapshot": return state;
        case "analysis_status": return { sources: ["V1"], canRepeat: false, result: null, helpAvailable: false };
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "symbolic_dc": return { text: "DC Result", expression: "V(2) = (R2·V1) / (R1 + R2)" };
        case "semi_symbolic_dc": return { text: "Semi-symbolic DC Result", expression: "V(2) = 0.5·V1" };
        case "algebraic_transfer": throw new Error("Unsupported symbolic transfer");
        case "symbolic_transfer": return { text: "AC transfer completed" };
        case "symbolic_transient":
          if (++transientCount === 2) { throw new Error("D1 is beyond the built-in solver"); }
          return { text: "TR Result", expression: "V(2, t) = 10 - 10 * exp(-1000 * t)" };
        default: return null;
      }
    } } });
  }, emptySnapshot);
  await page.goto("/");
  async function run(id: string)
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    if (id !== "RunLastSimulation") { await page.locator('[data-command-id="Symbolic1"]').hover(); }
    await page.locator(`[data-command-id="${id}"]`).click();
  }
  const source = page.getByRole("dialog", { name: "Equation Editor" }).getByRole("textbox", { name: "Equation source" });
  await run("SymbolicDCResult1");
  await expect(source).toHaveValue("V(2) = (R2·V1) / (R1 + R2)");
  await source.fill("Keep my work");
  await run("SemisymbolicDCResult1");
  await expect(source).toHaveValue("Keep my work\nV(2) = 0.5·V1");
  await run("SymbolicTransient1");
  const text = "Keep my work\nV(2) = 0.5·V1\nV(2, t) = 10 - 10 * exp(-1000 * t)";
  await expect(source).toHaveValue(text);
  await run("RunLastSimulation");
  await expect(page.getByText("D1 is beyond the built-in solver", { exact: false }).first()).toBeVisible();
  await expect(source).toHaveValue(text);
  await run("RunLastSimulation");
  await expect(source).toHaveValue(text + "\nV(2, t) = 10 - 10 * exp(-1000 * t)");
  await run("SymbolicACtrf1");
  await expect(page.getByText("Unsupported symbolic transfer", { exact: false }).first()).toBeVisible();
  await run("RunLastSimulation");
  await expect(source).toHaveValue(text + "\nV(2, t) = 10 - 10 * exp(-1000 * t)".repeat(2));
  await run("SemisymbolicACtrf1");
  await expect(page.getByText("AC transfer completed", { exact: false }).first()).toBeVisible();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await expect(page.locator('[data-command-id="RunLastSimulation"]')).toBeDisabled();
});
