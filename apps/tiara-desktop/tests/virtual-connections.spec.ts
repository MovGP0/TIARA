import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Snapshot, Edit } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function clickWire(page: Page, id: number, button: "left" | "right" = "left")
{
  // Horizontal and vertical SVG lines have a zero-height or zero-width box.
  const { x, y } = await page.locator('[data-wire-id="' + id + '"]').evaluate(wire =>
  {
    const box = wire.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
  });
  await page.mouse.click(x, y, { button });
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
      { id: 13, kind: "Bus", from: { x: 23, y: 27 }, to: { x: 34, y: 27 } },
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
    let nextId = 40;
    Object.assign(window, { edits, isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "analysis_status": return analysis;
        case "symbol_libraries": return [];
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "ac", running: false, busy: false, analysis };
        case "edit":
        {
          const edit = args.edit as Edit;
          if (edit.type === "select") { sheet.selected = edit.id == null ? [] : [edit.id]; }
          if (edit.type === "drag")
          {
            const label = sheet.virtualLabels?.find(item => item.id === edit.id);
            if (label?.offset)
            {
              label.at = edit.to;
              label.offset.x += edit.to.x - edit.from.x;
              label.offset.y += edit.to.y - edit.from.y;
              sheet.selected = [edit.id];
            }
          }
          if (edit.type === "netLabel")
          {
            edits.push(edit);
            if (edit.label === "REFUSE") { throw new Error("Cannot apply this label"); }
            const { end, label, offset } = edit;
            const id = edit.id ?? nextId++;
            const origin = sheet.wires.find(wire => wire.id === end.id)?.from ??
              (end.id === 1 ? { x: 20, y: end.pin === 1 ? 23 : 17 } : { x: end.pin === 1 ? 32 : 38, y: 20 });
            sheet.virtualLabels = sheet.virtualLabels?.filter(item => item.id !== id);
            if (label)
            {
              const at = { x: origin.x + offset.x, y: origin.y + offset.y };
              sheet.virtualLabels?.push({ id, end, label, offset, at });
              sheet.selected = [id];
            }
            else { sheet.selected = []; }
            sheet.virtualLinks = sheet.virtualLinks?.filter(link => !(link.from.id === 1 && link.from.pin === 2));
            for (const item of sheet.virtualLabels ?? [])
            {
              const to = item.label === "R1:2" ? { id: 2, pin: 2 } : item.label === "R1.1" ? { id: 2, pin: 1 } :
                item.label === "W12" ? { id: 12 } : undefined;
              if (to) { sheet.virtualLinks?.push({ from: item.end, to }); }
            }
          }
          if (edit.type === "delete")
          {
            sheet.virtualLabels = sheet.virtualLabels?.filter(item => item.id == null || !sheet.selected.includes(item.id));
            sheet.selected = [];
          }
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
  await page.locator('[data-part-id="1"] .pin').nth(1).click();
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
    { type: "netLabel", owner: "draft:[]", end: { id: 1, pin: 2 }, label: "R1:2", offset: { x: -1, y: -1 } },
    ...["W99", ""].map(label => ({ type: "virtualLabel", owner: "draft:[]", end: { id: 12 }, label })),
    { type: "netLabel", owner: "draft:[]", end: { id: 12 }, label: "OUT", offset: { x: 1, y: -4 } },
  ]);
});

test("add independent net labels to one mirrored pin, move and edit just one", async ({ page }) =>
{
  const tool = page.getByRole("button", { name: "Net label", exact: true });
  const dialog = page.getByRole("dialog", { name: "Add net label" });
  const pin = page.locator('[data-part-id="1"] .pin').nth(1);
  await tool.click();
  await pin.click();
  await expect(dialog).toContainText("Q1.4");
  await expect(dialog).toContainText("Q1:4");
  const text = dialog.getByLabel("Net name or path on A1.2");
  const add = dialog.getByRole("button", { name: "Add label" });
  await expect(add).toBeDisabled();
  await text.fill("REFUSE");
  await add.click();
  await expect(dialog.getByRole("alert")).toContainText("Cannot apply this label");
  await text.fill(" R1:2 ");
  await add.click();
  const first = page.locator('[data-net-label-id="40"] .virtual-label');
  await expect(first).toHaveText("R1:2");
  await expect(page.locator(".virtual-guide")).toHaveCount(3);
  await page.getByRole("button", { name: "Add label…" }).click();
  await text.fill("W12");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/net-label.png" });
  }
  await add.click();
  const second = page.locator('[data-net-label-id="41"] .virtual-label');
  await expect(second).toHaveText("W12");
  await expect(first).toHaveAttribute("y", "192");
  await expect(second).toHaveAttribute("y", "168");
  await first.click();
  await expect(page.getByRole("region", { name: "Net label properties" })).toContainText("R1:2");
  const bounds = await first.boundingBox();
  if (!bounds) { throw new Error("First label is missing"); }
  const x = bounds.x + bounds.width / 2, y = bounds.y + bounds.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 54, y, { steps: 6 });
  await page.mouse.up();
  await expect(first).not.toHaveAttribute("x", "228");
  await expect(second).toHaveAttribute("x", "228");
  await first.dblclick();
  const edit = page.getByRole("dialog", { name: "Edit net label" });
  await edit.getByLabel("Net name or path on A1.2").fill("R1.1");
  await edit.getByRole("button", { name: "Save label" }).click();
  await expect(first).toHaveText("R1.1");
  await expect(second).toHaveText("W12");
  await pin.click();
  await expect(page.getByLabel("Connection label", { exact: true })).toHaveCount(2);
  await expect(page.locator(".virtual-guide")).toHaveCount(4);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/net-labels.png" });
  }
  await second.click();
  await page.getByRole("button", { name: "Remove label" }).click();
  await expect(second).toHaveCount(0);
  await first.click();
  await page.keyboard.press("Delete");
  await expect(first).toHaveCount(0);
  await expect(page.locator(".virtual-label")).toHaveCount(3);
});

test("shortcut and context menu label wires and reject empty space and buses", async ({ page }) =>
{
  const tool = page.getByRole("button", { name: "Net label", exact: true });
  await page.keyboard.press("n");
  await expect(tool).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("application", { name: "Schematic sheet" }).click({ position: { x: 40, y: 40 } });
  await expect(page.getByRole("alert")).toContainText("Click an unlocked component pin");
  await clickWire(page, 13);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(tool).toHaveAttribute("aria-pressed", "false");
  await clickWire(page, 10, "right");
  await page.getByRole("menuitem", { name: "Add net label…" }).click();
  const dialog = page.getByRole("dialog", { name: "Add net label" });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "edits"))).toEqual([]);
  await page.keyboard.press("n");
  await clickWire(page, 10);
  await dialog.getByLabel("Net name or path on W10").fill("OUT");
  await dialog.getByRole("button", { name: "Add label" }).click();
  await expect(page.locator('[data-net-label-id="40"] .virtual-label')).toHaveText("OUT");
  expect(await page.evaluate(() => Reflect.get(window, "edits"))).toEqual([
    { type: "netLabel", owner: "draft:[]", end: { id: 10 }, label: "OUT", offset: { x: 8, y: -1 } },
  ]);
});
