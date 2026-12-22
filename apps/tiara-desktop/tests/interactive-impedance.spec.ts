import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";

async function open(page: Page, recognized = true)
{
  await mockTauri(page, ({ empty, analysis, recognized }) =>
  {
    const parts = [50, 120].map((frequency, index) => ({
      id: index + 1, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "ImpedanceMeter",
      label: index === 0 ? "ZL" : "ZC", value: String(frequency), at: { x: 8 + index * 24, y: 12 }, pins: [],
    }));
    const symbols = parts.map(({ id }) => ({ id, name: "Impedance meter",
      class: recognized ? (id === 1 ? 0x209 : 0x263) : 0x204,
      available: false, notices: [], primitives: [], bounds: { left: -1, right: 1, top: -1, bottom: 1 } }));
    const snapshot = { ...empty, documentId: "lc", interactiveOwner: "lc:[]", format: "tsc", parts, symbols, selected: [1] };
    let running = false;
    const status = () => ({
      owner: snapshot.interactiveOwner, epoch: "1", mode: "ac", running, busy: false, session: running ? "live" : null,
      page: null, notice: null, analysis, impedances: running ? parts.map((part) =>
      {
        const frequency = Number(part.value);
        const omega = 2 * Math.PI * frequency;
        const x = part.id === 1 ? omega * 0.003 : -1 / (omega * 1e-8);
        const imaginary = (v: number) => ({ real: 0, imaginary: v, magnitude: Math.abs(v), phase: Math.sign(v) * 90 });
        return { id: part.id, meter: part.label, frequency, impedance: imaginary(x), admittance: imaginary(-1 / x) };
      }) : undefined,
    });
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": case "interactive_tick": return status();
        case "interactive_start": running = true; return status();
        case "interactive_stop": running = false; return status();
        case "component_properties": return { part: structuredClone(parts[0]), session: "meter", impedance_frequency_editable: true };
        case "apply_component_properties": parts[0].value = String(args.value); break;
      }
      return structuredClone(snapshot);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, recognized });
  await page.goto("/");
}

test("Interactive AC displays both meter frequencies and refreshes the edited inductor", async ({ page }) =>
{
  await open(page);
  const button = page.getByRole("button", { name: "Interactive mode On/Off" });
  await button.click();
  const panel = page.getByRole("region", { name: "Live AC impedance readings" });
  const coil = panel.locator('[data-meter-id="1"]');
  const capacitor = panel.locator('[data-meter-id="2"]');
  await expect(coil).toContainText("50 Hz");
  await expect(coil).toContainText("j0.942478 Ω");
  await expect(capacitor).toContainText("120 Hz");
  await expect(capacitor).toContainText("− j132629 Ω");
  const label = page.locator('[data-part-id="1"] .part-value');
  await expect(label).toHaveText("0.942478 Ω ∠ 90°");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const field = page.getByLabel("Test frequency (Hz)");
  await field.fill("200000");
  await field.press("Enter");
  await expect(coil).toContainText("200000 Hz");
  await expect(label).toHaveText("3769.91 Ω ∠ 90°");
  await expect(capacitor).toContainText("120 Hz");
  await button.click();
  await expect(panel).not.toBeVisible();
  await expect(label).toHaveText("200000");
});

test("a component caption cannot unlock native Interactive AC", async ({ page }) =>
{
  await open(page, false);
  const button = page.getByRole("button", { name: "Interactive mode On/Off" });
  await expect(button).toContainText("Interactive AC");
  await expect(button).toBeDisabled();
});
