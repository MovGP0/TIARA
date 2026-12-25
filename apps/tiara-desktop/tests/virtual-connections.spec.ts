import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Snapshot, Edit } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function clickWire(page: Page, id: number)
{
  // Horizontal and vertical SVG lines have a zero-height or zero-width box.
  const { x, y } = await page.locator('[data-wire-id="' + id + '"]').evaluate(wire =>
  {
    const box = wire.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
  });
  await page.mouse.click(x, y);
}

test.beforeEach(async ({ page }) =>
{
  const sheet: Snapshot = {
    ...emptySnapshot, documentId: "draft", interactiveOwner: "draft:[]",
    parts: [
      { id: 1, kind: "Ammeter", label: "A1", value: "", mirrored: true, rotation: "Quarter", at: { x: 20, y: 20 },
        hidden: false, locked: false, pins: [{ name: "+", offset: { x: -3, y: 0 } }, { name: "-", offset: { x: 3, y: 0 } }] },
      { id: 2, kind: "R", label: "R1", value: "1k", mirrored: false, rotation: "None", at: { x: 35, y: 20 },
        hidden: false, locked: false, pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
    ],
    wires: [
      { id: 10, kind: "Wire", from: { x: 3, y: 25 }, to: { x: 19, y: 25 } },
      { id: 11, kind: "Wire", from: { x: 23, y: 12 }, to: { x: 34, y: 12 } },
      { id: 12, kind: "Wire", from: { x: 45, y: 20 }, to: { x: 45, y: 11 } },
    ],
    virtualLabels: [
      { end: { id: 1, pin: 1 }, label: "W10" }, { end: { id: 11 }, label: "A1:-" },
      { end: { id: 12 }, label: "W11" },
    ],
    virtualLinks: [
      { from: { id: 1, pin: 1 }, to: { id: 10 } }, { from: { id: 11 }, to: { id: 1, pin: 2 } },
      { from: { id: 12 }, to: { id: 11 } },
    ],
  };
  await mockTauri(page, ({ sheet, analysis }) =>
  {
    const edits: Edit[] = [];
    Object.assign(window, { edits, isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "ac", running: false, busy: false, analysis };
        case "edit":
        {
          const edit = args.edit as Edit;
          if (edit.type === "select") { sheet.selected = edit.id == null ? [] : [edit.id]; }
          if (edit.type === "virtualLabel")
          {
            edits.push(edit);
            const { end, label } = edit;
            sheet.virtualLabels = sheet.virtualLabels?.filter(item => item.end.id !== end.id || item.end.pin !== end.pin);
            sheet.virtualLinks = sheet.virtualLinks?.filter(link => link.from.id !== end.id || link.from.pin !== end.pin);
            if (label === "R1:2") { sheet.virtualLinks?.push({ from: end, to: { id: 2, pin: 2 } }); }
            if (label)
            {
              sheet.virtualLabels?.push({ end, label, error: label === "W99" ? "Wire W99 is missing" : undefined });
            }
          }
        }
      }
      return structuredClone(sheet);
    } } });
  }, { sheet, analysis: emptyAnalysis });
  await page.goto("/");
  await expect(page.locator(".virtual-label")).toHaveCount(3);
});

test("dashed links follow the selected component or wire and its nearest endpoints", async ({ page }, info) =>
{
  const guides = page.locator(".virtual-guide");
  await expect(guides).toHaveCount(0);
  await page.locator('[data-part-id="1"] .part-hit').click();
  await expect(guides).toHaveCount(2);
  await expect(guides.first()).toHaveCSS("stroke-dasharray", "6px, 5px");
  await expect(guides.first()).toHaveCSS("pointer-events", "none");
  const coordinates = () => guides.evaluateAll(lines => lines.map(line =>
    ["x1", "y1", "x2", "y2"].map(key => Number(line.getAttribute(key)) / 12)));
  expect(await coordinates()).toEqual([[20, 23, 19, 25], [23, 12, 20, 17]]);
  await page.getByLabel("Component group").selectOption({ label: "Instruments" });
  await page.screenshot({ path: info.outputPath("virtual-ammeter.png") });
  await clickWire(page, 10);
  await expect(guides).toHaveCount(1);
  expect(await coordinates()).toEqual([[20, 23, 19, 25]]);
  await clickWire(page, 12);
  await expect.poll(coordinates).toEqual([[45, 11, 34, 12]]);
  await page.getByRole("application", { name: "Schematic sheet" }).click({ position: { x: 40, y: 40 } });
  await expect(guides).toHaveCount(0);
  await expect(page.locator(".virtual-label")).toHaveCount(3);
});

test("select a pin, distinguish name and number, apply a wire label and clear errors", async ({ page }) =>
{
  await page.locator('[data-part-id="1"] .pin').nth(1).click();
  const panel = page.getByRole("region", { name: "Virtual connections" });
  const picker = panel.getByLabel("Connection pin");
  await expect(picker).toHaveValue("2");
  await expect(panel).toContainText("Connected to W11");
  const input = panel.getByLabel("Connection label", { exact: true });
  await input.focus();
  await expect(panel.locator('option[value="R1.2"]')).toHaveCount(1);
  await expect(panel.locator('option[value="R1:2"]')).toHaveCount(1);
  await input.fill(" R1:2 ");
  await input.press("Enter");
  await expect(page.locator('[data-virtual-label-for="1"]').last()).toHaveText("R1:2");
  await expect(page.locator(".virtual-guide")).toHaveCount(3);
  await expect(panel).toContainText("R1.2");
  await picker.selectOption("1");
  await expect(input).toHaveValue("W10");
  await clickWire(page, 12);
  await expect(input).toHaveValue("W11");
  await input.fill("W99");
  await panel.getByRole("button", { name: "Apply connection label" }).click();
  await expect(panel.getByRole("alert")).toHaveText("Wire W99 is missing");
  await expect(page.locator(".virtual-guide")).toHaveCount(0);
  await expect(page.locator('[data-virtual-label-for="12"]')).toHaveAttribute("data-unresolved", "true");
  await panel.getByRole("button", { name: "Remove label" }).click();
  await expect(page.locator('[data-virtual-label-for="12"]')).toHaveCount(0);
  await input.fill("OUT");
  await input.press("Enter");
  await expect(page.locator('[data-virtual-label-for="12"]')).toHaveText("OUT");
  expect(await page.evaluate(() => (window as unknown as { edits: Edit[] }).edits)).toEqual([
    { type: "virtualLabel", owner: "draft:[]", end: { id: 1, pin: 2 }, label: "R1:2" },
    ...["W99", "", "OUT"].map(label => ({ type: "virtualLabel", owner: "draft:[]", end: { id: 12 }, label })),
  ]);
});
