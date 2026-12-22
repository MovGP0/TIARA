import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { rectangleSelection } from "../src/rectangleSelection";
import type { Snapshot } from "../src/types";

test("rectangle geometry includes full transformed bodies and measured text but excludes crossing wires", () =>
{
  const document: Snapshot = { ...structuredClone(emptySnapshot), parts: [{ id: 1, kind: "V", label: "V1", value: "5", at: { x: 12, y: 10 },
    rotation: "Quarter", mirrored: true, hidden: false, locked: true, pins: [{ name: "+", offset: { x: 0, y: -3 } }, { name: "-", offset: { x: 0, y: 3 } }] }],
  wires: [{ id: 2, kind: "Wire", from: { x: 9, y: 10 }, to: { x: 15, y: 10 } }, { id: 3, kind: "Wire", from: { x: 10, y: 10 }, to: { x: 20, y: 10 } }],
  notes: [{ id: 4, kind: "Text", text: "wide label", at: { x: 10, y: 9 } },
    { id: 5, kind: "Input", text: "", at: { x: 11, y: 11 }, marker: { reference: { x: 18, y: 11 }, subtype: -1 } }] };
  const annotations = new Map([[4, { source: document.notes[0], bounds: { left: 10, right: 18, top: 9, bottom: 10 } }]]);
  expect(rectangleSelection(document, { x: 8, y: 8 }, { x: 16, y: 12 }, new Map(), annotations)).toEqual([1, 2]);
  expect(rectangleSelection(document, { x: 16, y: 12 }, { x: 8, y: 8 }, new Map(), annotations)).toEqual([1, 2]);
  expect(rectangleSelection(document, { x: 8, y: 8 }, { x: 19, y: 12 }, new Map(), annotations)).toEqual([1, 2, 4, 5]);
  const measured = new Map([[1, { part: document.parts[0], bounds: { left: 8, right: 17, top: 8, bottom: 12 } }]]);
  expect(rectangleSelection(document, { x: 8, y: 8 }, { x: 16, y: 12 }, measured, annotations)).toEqual([2]);
});

async function start(page: Page, inspect = false, marker = false)
{
  await mockTauri(page, ({ empty, inspect, marker }) =>
  {
    const state = { ...empty, access: inspect ? "inspect" : "edit", format: inspect ? "tsc" : "tsm", parts: [
      { id: 1, kind: "R", label: "R1", value: "1k", at: { x: 14, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false,
        pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
      { id: 2, kind: "C", label: "C1", value: "1n", at: { x: 20, y: 16 }, rotation: "None", mirrored: false, hidden: false, locked: true,
        pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
      { id: 6, kind: "R", label: "R2", value: "1k", at: { x: 40, y: 30 }, rotation: "None", mirrored: false, hidden: false, locked: false,
        pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
    ], wires: [{ id: 3, kind: "Wire", from: { x: 17, y: 12 }, to: { x: 22, y: 12 } },
      { id: 7, kind: "Wire", from: { x: 22, y: 12 }, to: { x: 32, y: 12 } }],
    shapes: [{ id: 4, kind: "Rectangle", from: { x: 8, y: 15 }, to: { x: 10, y: 17 } }],
    notes: [marker
      ? { id: 5, kind: "Input", at: { x: 8, y: 8 }, text: "", marker: { reference: { x: 14, y: 10 }, subtype: -1 } }
      : { id: 5, kind: "Text", at: { x: 8, y: 8 }, text: "TEST" }], selected: [6] };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, { isTauri: true, __calls: calls,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        calls.push({ command, args });
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "edit")
        {
          const edit = args.edit as { type: string; ids: number[]; add: boolean; id: number | null };
          if (edit.type === "select") { state.selected = edit.id === null ? [] : [edit.id]; }
          if (edit.type === "selectNet") { state.selected = [3, 7]; }
          if (edit.type === "selectMany") { state.selected = [...new Set([...(edit.add ? state.selected : []), ...edit.ids])].sort((a, b) => a - b); }
        }
        return structuredClone(state);
      } } });
  }, { empty: emptySnapshot, inspect, marker });
  await page.goto("/");
  await expect(page.locator("[data-part-id]")).toHaveCount(3);
}

async function at(page: Page, x: number, y: number)
{
  return page.locator(".schematic").evaluate((element, point) =>
  {
    const box = element.getBoundingClientRect();
    const camera = (element as SVGSVGElement).dataset;
    return { x: box.left + Number(camera.cameraX) + point.x * 12 * Number(camera.zoom),
      y: box.top + Number(camera.cameraY) + point.y * 12 * Number(camera.zoom) };
  }, { x, y });
}

async function edits(page: Page)
{
  return page.evaluate(() => (window as unknown as { __calls: { command: string; args: { edit: unknown } }[] }).__calls
    .filter((call) => call.command === "edit").map((call) => call.args.edit));
}

for (const inspect of [false, true])
{
  test(`Shift-click selects a wire net in ${inspect ? "inspect" : "edit"} mode and plain click selects one segment`, async ({ page }) =>
  {
    await start(page, inspect);
    const point = await at(page, 20, 12);
    await page.keyboard.down("Shift");
    await page.mouse.click(point.x, point.y);
    await page.keyboard.up("Shift");
    await expect.poll(() => edits(page)).toEqual([{ type: "selectNet", id: 3 }]);
    await expect(page.locator("[data-wire-id].selected")).toHaveCount(2);
    await expect(page.locator("[data-part-id].selected")).toHaveCount(0);
    await page.mouse.click(point.x, point.y);
    await expect(page.locator("[data-wire-id].selected")).toHaveCount(1);
    await expect(page.locator('[data-wire-id="3"]')).toHaveClass(/selected/);
  });
}

test("an input marker draws both terminals and can be selected along its span", async ({ page }) =>
{
  await start(page, false, true);
  const marker = page.locator('[data-note-id="5"]');
  const span = marker.locator("[data-marker-span]");
  await expect(marker).toHaveText("IN");
  await expect(span).toHaveAttribute("x1", "96");
  await expect(span).toHaveAttribute("y1", "96");
  await expect(span).toHaveAttribute("x2", "168");
  await expect(span).toHaveAttribute("y2", "120");
  const middle = await at(page, 11, 9);
  await page.mouse.click(middle.x, middle.y);
  await expect(marker).toHaveClass(/selected/);
});

test("dragging a blank area shows a rectangle and selects enclosed mixed objects only on release", async ({ page }) =>
{
  await start(page);
  const from = await at(page, 6, 5), to = await at(page, 24, 20);
  await page.mouse.move(from.x, from.y); await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 8 });
  await expect(page.locator("[data-selection-rectangle]")).toBeVisible();
  expect(await edits(page)).toEqual([]);
  await expect(page.locator('[data-part-id="6"]')).toHaveClass(/selected/);
  await page.mouse.up();
  await expect(page.locator("[data-selection-rectangle]")).toHaveCount(0);
  await expect.poll(() => edits(page)).toEqual([{ type: "selectMany", ids: [1, 2, 3, 4, 5], add: false }]);
  for (const [attribute, id] of [["part", 1], ["part", 2], ["wire", 3], ["shape", 4], ["note", 5]] as const)
  {
    await expect(page.locator(`[data-${attribute}-id="${id}"]`)).toHaveClass(/selected/);
  }
  await expect(page.locator('[data-part-id="6"]')).not.toHaveClass(/selected/);
  await expect(page.locator('[data-wire-id="7"]')).not.toHaveClass(/selected/);
});

test("reverse rectangle selection uses the zoomed and panned camera and Shift adds to the group", async ({ page }) =>
{
  await start(page);
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  const pan = await at(page, 5, 4);
  await page.mouse.move(pan.x, pan.y); await page.mouse.down({ button: "middle" });
  await page.mouse.move(pan.x + 75, pan.y + 40); await page.mouse.up({ button: "middle" });
  const from = await at(page, 24, 20), to = await at(page, 6, 5);
  await page.keyboard.down("Shift");
  await page.mouse.move(from.x, from.y); await page.mouse.down(); await page.mouse.move(to.x, to.y, { steps: 6 }); await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect.poll(() => edits(page)).toEqual([{ type: "selectMany", ids: [1, 2, 3, 4, 5], add: true }]);
  await expect(page.locator('[data-part-id="6"]')).toHaveClass(/selected/);
});

test("selection cancellation preserves the previous group and creates no edit", async ({ page }) =>
{
  await start(page);
  for (const cancel of ["Escape", "pointercancel", "lostpointercapture", "blur", "contextmenu"])
  {
    const from = await at(page, 6, 5), to = await at(page, 24, 20);
    await page.mouse.move(from.x, from.y); await page.mouse.down(); await page.mouse.move(to.x, to.y, { steps: 3 });
    await expect(page.locator("[data-selection-rectangle]")).toBeVisible();
    if (cancel === "Escape") { await page.keyboard.press("Escape"); }
    else if (cancel === "blur") { await page.evaluate(() => window.dispatchEvent(new Event("blur"))); }
    else { await page.locator(".schematic").dispatchEvent(cancel, { pointerId: 1 }); }
    await page.mouse.up();
    await expect(page.locator("[data-selection-rectangle]")).toHaveCount(0);
    await expect(page.locator('[data-part-id="6"]')).toHaveClass(/selected/);
  }
  expect(await edits(page)).toEqual([]);
});

test("blank clicks clear selection and read-only circuits still allow rectangle selection", async ({ page }) =>
{
  await start(page, true);
  const from = await at(page, 6, 5), to = await at(page, 24, 20);
  await page.mouse.move(from.x, from.y); await page.mouse.down(); await page.mouse.move(to.x, to.y, { steps: 4 }); await page.mouse.up();
  await expect.poll(() => edits(page)).toEqual([{ type: "selectMany", ids: [1, 2, 3, 4, 5], add: false }]);
  await page.mouse.click(from.x, from.y);
  await expect.poll(() => edits(page)).toEqual([{ type: "selectMany", ids: [1, 2, 3, 4, 5], add: false }, { type: "select", id: null }]);
});
