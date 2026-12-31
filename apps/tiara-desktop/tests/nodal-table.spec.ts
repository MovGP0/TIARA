import { test, expect, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun, NodalRow } from "../src/analysis";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, ac: boolean)
{
  await mockTauri(page, ({ empty, ac }) =>
  {
    const parts = [
      { kind: "V", label: "V1", value: ac ? "AC 10" : "10", x: 12, y: 20 },
      { kind: "R", label: "R1", value: "1k", x: 27, y: 10 },
      { kind: ac ? "C" : "R", label: ac ? "C1" : "R2", value: ac ? "100n" : "1k", x: 42, y: 20 },
      { kind: "GND", label: "GND", value: "", x: 12, y: 30 },
    ].map(({ kind, label, value, x, y }, i) => ({
      id: i + 1, kind, value, label, at: { x, y }, rotation: i === 2 ? "Quarter" : "None",
      mirrored: false, hidden: false, locked: false,
      pins: (kind === "GND" ? [0] : [-3, 3]).map((d, j) => ({
        name: kind === "V" ? ["+", "-"][j] : kind === "GND" ? "0" : String(j + 1),
        offset: kind === "R" || kind === "C" ? { x: d, y: 0 } : { x: 0, y: d },
      })),
    }));
    const wires = [[12, 17, 12, 10], [12, 10, 24, 10], [30, 10, 42, 10], [42, 10, 42, 17],
      [42, 23, 42, 30], [12, 23, 12, 30], [12, 30, 42, 30], [42, 10, 56, 10], [42, 30, 56, 30]]
      .map(([x, y, x2, y2], i) => ({ id: i + 5, from: { x, y }, to: { x: x2, y: y2 }, kind: "Wire" }));
    const sheet = { ...empty, name: ac ? "RC low-pass" : "Voltage divider", documentId: "sheet", canUndo: true,
      parts, wires, notes: [{ id: 14, kind: "Output", at: { x: 56, y: 10 }, text: "Vout", marker: { reference: { x: 56, y: 30 }, subtype: 0 } }] };
    let result: AnalysisRun | null = null;
    let frequency = "50";
    let pageId = 0;
    const calls: unknown[] = [];
    Object.assign(window, { isTauri: true, tableCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: ["V1"], canRepeat: !!result, result, helpAvailable: false, acNodalFrequency: frequency }; }
        if (command === "analysis_run")
        {
          const request = args.request as { type: string; frequency?: string };
          calls.push(request);
          if (request.type !== "repeat" && request.type !== (ac ? "acTable" : "dcTable")) { throw Error("Unexpected analysis"); }
          if (request.type === "acTable")
          {
            if (!Number(request.frequency)) { throw Error("Frequency must be positive"); }
            frequency = request.frequency!;
          }
          const ratio = 2 * Math.PI * Number(frequency) * 1000 * 100e-9;
          const out = ac ? 10 / Math.hypot(1, ratio) : 5;
          const phase = ac ? -Math.atan(ratio) * 180 / Math.PI : 0;
          const drop = ac ? ratio * out : 5;
          const angle = ac ? phase + 90 : 0;
          const rows: NodalRow[] = [
            { category: "node", name: "0", positive: "0", negative: "0", unit: "V", value: 0,
              wires: [9, 10, 11, 13], pins: [{ x: 12, y: 23 }, { x: 42, y: 23 }] },
            { category: "node", name: "1", positive: "1", negative: "0", unit: "V", value: 10, phase: 0,
              wires: [5, 6], pins: [{ x: 12, y: 17 }, { x: 24, y: 10 }] },
            { category: "node", name: "2", positive: "2", negative: "0", unit: "V", value: out, phase,
              wires: [7, 8, 12], pins: [{ x: 30, y: 10 }, { x: 42, y: 17 }] },
            { category: "voltage", name: "V1", positive: "1", negative: "0", unit: "V", value: 10, phase: 0, part: 1, wires: [], pins: [] },
            { category: "voltage", name: "R1", positive: "1", negative: "2", unit: "V", value: drop, phase: angle, part: 2, wires: [], pins: [] },
            { category: "voltage", name: parts[2].label, positive: "2", negative: "0", unit: "V", value: out, phase, part: 3, wires: [], pins: [] },
            { category: "current", name: "V1", positive: "1", negative: "0", unit: "A", value: (ac ? drop : -drop) / 1000, phase: angle - 180, part: 1, wires: [], pins: [] },
            { category: "current", name: "R1", positive: "1", negative: "2", unit: "A", value: drop / 1000, phase: angle, part: 2, wires: [], pins: [] },
            { category: "current", name: parts[2].label, positive: "2", negative: "0", unit: "A", value: drop / 1000, phase: angle, part: 3, wires: [], pins: [] },
            { category: "output", name: "Vout", positive: "2", negative: "0", unit: "V", value: out, phase, part: 14, wires: [], pins: [] },
          ];
          sheet.nodalProbePage = String(++pageId);
          result = { id: sheet.nodalProbePage, title: ac ? "Table of AC results" : "Table of DC results", summary: "One point",
            engine: "Built-in solver", domain: ac ? "frequency" : "point", plots: [], table: { columns: ["V(2)"], rows: [[out]] },
            nodalTable: ac ? { rows, basis: "cosine", frequency: Number(frequency) } : { rows } };
          return result;
        }
        if (command === "save_nodal_table")
        {
          calls.push(args);
          if (args.resultId !== result?.id) { throw Error("Stale result page"); }
          return "table.txt";
        }
        if (command === "edit")
        {
          const edit = args.edit as { type: string; id: number };
          if (edit.type === "select") { sheet.selected = edit.id == null ? [] : [edit.id]; }
          else { sheet.nodalProbePage = undefined; }
        }
        return structuredClone(sheet);
      },
    } });
  }, { empty: emptySnapshot, ac });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  const mode = ac ? "AC" : "DC";
  await page.locator('[data-command-id="' + mode + 'Analysis"]').hover();
  await page.locator('[data-command-id="mnTableof' + mode + 'results"]').click();
  return page.getByRole("table", { name: "Table of " + mode + " results" });
}

async function pick(page: Page, x: number, y: number)
{
  const point = await page.getByTestId("world").evaluate((g, { x, y }) =>
  {
    const screen = new DOMPoint(12 * x, 12 * y).matrixTransform((g as unknown as SVGGElement).getScreenCTM()!);
    return { x: screen.x, y: screen.y };
  }, { x, y });
  await page.mouse.click(point.x, point.y);
}

test("DC table solves a fresh divider, locates wires, pins and parts and saves only visible categories", async ({ page }) =>
{
  const table = await open(page, false);
  await expect(table).toBeVisible();
  await expect(table.getByRole("row", { name: /V1 Current/ })).toContainText("-0.005 A");
  const hit = table.locator("tr[aria-current]");
  await table.getByRole("row", { name: /V1 Current/ }).getByRole("button").click();
  await expect(page.locator('[data-part-id="1"].selected')).toBeVisible();
  await table.getByRole("button", { name: "2", exact: true }).click();
  await expect(page.locator(".wire.selected")).toHaveCount(3);
  await expect(page.locator(".part.selected")).toHaveCount(0);
  await pick(page, 56, 20);
  await expect(hit).toContainText("Vout");
  await pick(page, 36, 10);
  await expect(hit).toHaveCount(1);
  await expect(hit).toContainText("5 V");
  await pick(page, 24, 10);
  await expect(hit).toHaveCount(1);
  await expect(hit).toContainText("10 V");
  await pick(page, 27, 10);
  await expect(hit).toHaveCount(2);
  await expect(hit.last()).toContainText("0.005 A");
  await page.getByLabel("Other voltages").uncheck();
  await page.getByLabel("Nodal voltages", { exact: true }).uncheck();
  await page.getByLabel("Outputs", { exact: true }).uncheck();
  await expect(hit).toHaveCount(1);
  await expect(table.locator("tbody tr")).toHaveCount(3);
  await page.getByRole("button", { name: "Save as text…" }).click();
  await expect(page.getByText("Saved table.txt")).toBeVisible();
  expect(await page.evaluate(() => Reflect.get(window, "tableCalls"))).toEqual([{ type: "dcTable" }, { resultId: "1", categories: ["current"] }]);
  await page.getByLabel("Currents", { exact: true }).uncheck();
  await expect(page.getByRole("button", { name: "Save as text…" })).toBeDisabled();
  await page.getByLabel("Currents", { exact: true }).check();
  await page.getByRole("button", { name: "Exit table locator" }).click();
  await pick(page, 42, 20);
  await expect(hit).toContainText("R2");
  await page.keyboard.press("Control+z");
  await expect(hit).toHaveCount(0);
  await expect(table.getByRole("button")).toHaveCount(0);
  await expect(table).toBeVisible();
});

test("AC table keeps a rejected input open, shows RMS and phase and repeats with a fresh page", async ({ page }) =>
{
  const table = await open(page, true);
  const dialog = page.getByRole("dialog", { name: "Table of AC results" });
  const input = dialog.getByLabel("Frequency [Hz]");
  await expect(input).toHaveValue("50");
  await input.fill("0");
  await input.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("Frequency must be positive");
  await input.fill("1000");
  await input.press("Enter");
  await expect(table).toBeVisible();
  await expect(table.getByRole("columnheader", { name: "RMS" })).toBeVisible();
  await expect(table.getByRole("columnheader", { name: "Phase (cosine)" })).toBeVisible();
  await expect(page.getByText("AC · 1000 Hz")).toBeVisible();
  await expect(table.getByRole("row", { name: /0 Node/ })).toContainText("—");
  await pick(page, 42, 20);
  const hit = table.locator("tr[aria-current]");
  await expect(hit).toHaveCount(2);
  await expect(hit.first()).toContainText("8.4673302 V");
  await expect(hit.first()).toContainText("-32.141908°");
  await page.getByLabel("Other voltages").uncheck();
  await page.getByLabel("Currents", { exact: true }).uncheck();
  await expect(page.getByText("Matching rows are hidden by filters.")).toBeVisible();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  await expect(hit).toHaveCount(0);
  await expect(table.locator("tbody tr")).toHaveCount(10);
  await page.getByRole("button", { name: "Save as text…" }).click();
  expect(await page.evaluate(() => Reflect.get(window, "tableCalls"))).toEqual([
    { type: "acTable", frequency: "0" }, { type: "acTable", frequency: "1000" }, { type: "repeat" },
    { resultId: "2", categories: ["node", "voltage", "current", "output"] },
  ]);
});
