import { expect, test } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Edit, Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const sheet: Snapshot = { ...empty, interactiveOwner: "Draft:[]", documentId: "Draft", quickMeters: [], impedanceMeters: [] };
    const edits: Edit[] = [];
    Object.assign(window, { edits, isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "ac", running: false, busy: false, analysis };
        case "instrument_preferences":
          return { version: 1, revision: 0, slot: 1, profile: { device: "impedance", settings: { mode: "impedance", frequencyHz: 1000 } } };
        case "edit":
        {
          const edit = args.edit as Edit;
          edits.push(edit);
          if (edit.type === "select") { sheet.selected = edit.id == null ? [] : [edit.id]; }
          if (edit.type === "value") { sheet.parts[edit.id - 1].value = edit.value; }
          if (edit.type !== "place") { break; }
          const id = sheet.parts.length + 1;
          const { kind, at } = edit;
          sheet.parts.push({ id, at, kind, label: kind + id, value: "", mirrored: false, locked: false, hidden: false, rotation: "None",
            pins: kind === "Ammeter" ? [{ name: "+", offset: { x: -3, y: 0 } }, { name: "-", offset: { x: 3, y: 0 } }]
              : [{ name: "+", offset: { x: -3, y: -1 } }, { name: "-", offset: { x: -3, y: 1 } }] });
          sheet.selected = [id];
          if (kind === "Voltmeter" || kind === "Ammeter")
          {
            sheet.quickMeters?.push({ id, device: kind === "Voltmeter" ? "voltmeter" : "ammeter", positive: null,
              reference: null, branch: null, error: "Open leads" });
          }
          if (kind === "Ohmmeter" || kind === "ImpedanceMeter")
          {
            sheet.impedanceMeters?.push({ id, supportsDc: kind === "Ohmmeter", connected: false,
              settings: kind === "Ohmmeter" ? { mode: "resistance" } : { mode: "impedance", frequencyHz: 1000 } });
          }
          break;
        }
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
});

for (const kind of ["Voltmeter", "Ammeter", "Ohmmeter", "ImpedanceMeter"])
{
  test(kind + " opens from the draft palette and keyboard even with Properties hidden", async ({ page }) =>
  {
    const sheet = page.getByRole("application", { name: "Schematic sheet" });
    const hide = page.getByRole("button", { name: "Hide properties", exact: true });
    await hide.click();
    await page.getByLabel("Component group").selectOption({ label: "Instruments" });
    const choice = page.locator('[data-component-id="basic-' + kind + '"]');
    await expect(choice.locator("svg circle")).toHaveCount(1);
    await choice.click();
    await sheet.click({ position: { x: 200, y: 180 } });
    const title = kind === "Voltmeter" || kind === "Ammeter" ? kind : "Impedance meter";
    const panel = page.getByRole("region", { name: title + " " + kind + "1" });
    await expect(panel).toBeFocused();
    await expect(panel).toContainText("disconnected");
    await expect(sheet.locator(".pin")).toHaveCount(2);
    await expect(sheet.locator("[data-symbol-body] circle")).toHaveCount(1);
    await page.keyboard.press("Escape");
    await expect(panel).toBeFocused();
    await expect(hide).toHaveCount(0);
    await expect(page.getByRole("tab", { name: new RegExp(title) })).toHaveAttribute("aria-selected", "true");
    await sheet.focus();
    await page.keyboard.press("Tab");
    const symbol = page.getByRole("button", { name: "Open meter " + kind + "1" });
    await expect(symbol).toBeFocused();
    await page.keyboard.press("Space");
    await expect(panel).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(panel).toHaveCount(0);
    await expect(sheet).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(panel).toBeFocused();
    await expect.poll(() => page.evaluate(() => (window as unknown as { edits: Edit[] }).edits.map(edit => edit.type)))
      .toEqual(["place", "select", "select"]);
  });
}

test("view switching, reselecting and dismissing a meter keep the sheet editor usable", async ({ page }) =>
{
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await page.getByLabel("Component group").selectOption({ label: "Instruments" });
  await page.getByLabel("Find components").fill("LCR");
  await page.getByRole("button", { name: /Impedance meter/ }).click();
  await sheet.click({ position: { x: 240, y: 200 } });
  await sheet.press("Escape");
  const compact = page.getByRole("region", { name: "Impedance meter ImpedanceMeter1" });
  const lcr = page.getByRole("region", { name: "LCR meter ImpedanceMeter1" });
  const symbol = sheet.locator(".part-hit");
  await page.getByRole("button", { name: "Open LCR meter" }).click();
  await expect(lcr).toBeFocused();
  await symbol.click();
  await expect(lcr).toBeFocused();
  await page.getByRole("button", { name: "Show impedance meter" }).click();
  await expect(compact).toBeFocused();
  await symbol.click();
  await expect(compact).toBeFocused();
  await expect(page.locator(".vi-panel")).toHaveCount(2);
  await compact.getByRole("button", { name: "Close meter ImpedanceMeter1" }).click();
  await lcr.getByRole("button", { name: "Close LCR meter ImpedanceMeter1" }).click();
  const value = page.getByLabel("Component value");
  await value.fill("2k");
  await value.press("Enter");
  await expect(value).toHaveValue("2k");
  await expect(page.locator(".vi-panel")).toHaveCount(0);
  await symbol.click();
  await expect(compact).toBeFocused();
  await expect(page.getByRole("button", { name: "Edit component properties" })).toBeEnabled();
});
