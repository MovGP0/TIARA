import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";

async function start(page: Page, options = { group: false, locked: false, refuse: false }, delayed = false)
{
  await mockTauri(page, ({ empty, options, delayed }) =>
  {
    const state = { ...empty, name: "Drag fixture", parts: [
      { id: 1, kind: "R", label: "R1", value: "1k", at: { x: 14, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: options.locked,
        pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
      { id: 2, kind: "C", label: "C1", value: "100n", at: { x: 30, y: 24 }, rotation: "Quarter", mirrored: false, hidden: false, locked: true,
        pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] },
    ], wires: [{ id: 3, kind: "Wire", from: { x: 17, y: 12 }, to: { x: 25, y: 12 } }], selected: options.group ? [1, 2, 3] : [] };
    let before = structuredClone(state);
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, { isTauri: true, __calls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
      if (command === "edit")
      {
        const edit = args.edit as { type: string; id: number; to: { x: number; y: number } };
        if (edit.type === "select") { state.selected = edit.id === null ? [] : [edit.id]; }
        if (edit.type === "drag")
        {
          if (delayed) { await new Promise<void>((resolve) => Object.assign(window, { __finishDrag: resolve })); }
          if (options.refuse) { throw new Error("The component changed during the drag"); }
          before = structuredClone(state);
          state.parts[0].at = edit.to; state.selected = options.group ? [1, 2, 3] : [edit.id]; state.modified = true; state.canUndo = true;
          if (options.group) { state.wires[0] = { ...state.wires[0], from: { x: 20, y: 14 }, to: { x: 28, y: 14 } }; }
        }
        if (edit.type === "undo") { Object.assign(state, before, { canRedo: true }); }
      }
      return structuredClone(state);
    } } });
  }, { empty: emptySnapshot, options, delayed });
  await page.goto("/");
  await expect(page.locator("[data-part-id]")).toHaveCount(2);
}

async function origin(page: Page, id = 1)
{
  return page.locator(`[data-part-id="${id}"]`).evaluate((element) =>
  {
    const point = new DOMPoint(0, 0).matrixTransform((element as SVGGraphicsElement).getScreenCTM()!);
    return { x: point.x, y: point.y };
  });
}
async function edits(page: Page, type: string)
{
  return page.evaluate((type) => (window as unknown as { __calls: { command: string; args: { edit: { type: string } } }[] }).__calls
    .filter((call) => call.command === "edit" && call.args.edit.type === type).map((call) => call.args.edit), type);
}

test("component drag previews snapped world movement and commits one native edit after release", async ({ page }) =>
{
  await start(page);
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  const at = await origin(page);
  await page.mouse.move(at.x + 4, at.y + 2); await page.mouse.down();
  await page.mouse.move(at.x + 49, at.y + 35, { steps: 8 });
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(204 168)");
  await expect(page.locator('[data-wire-id="3"] line:last-child')).toHaveAttribute("x1", "204");
  expect(await edits(page, "drag")).toEqual([]);
  await page.mouse.up();
  await expect.poll(() => edits(page, "drag")).toEqual([{ type: "drag", id: 1, from: { x: 14, y: 12 }, to: { x: 17, y: 14 }, selected: [] }]);
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(204 168)");
  await page.keyboard.press("Control+z");
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(168 144)");
});

test("drag keeps a selected group while locked parts and unselected wires stay fixed", async ({ page }) =>
{
  await start(page, { group: true, locked: false, refuse: false });
  const at = await origin(page);
  await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 36, at.y + 24, { steps: 5 });
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(204 168)");
  await expect(page.locator('[data-part-id="2"]')).toHaveAttribute("transform", "translate(360 288)");
  await expect(page.locator('[data-wire-id="3"] line:last-child')).toHaveAttribute("x1", "240");
  await page.mouse.up();
  await expect.poll(() => edits(page, "drag")).toEqual([{ type: "drag", id: 1, from: { x: 14, y: 12 }, to: { x: 17, y: 14 }, selected: [1, 2, 3] }]);
});

test("Escape and pointer cancellation discard a drag without changing document or history", async ({ page }) =>
{
  await start(page);
  for (const cancel of ["escape", "pointercancel", "lostpointercapture", "blur", "contextmenu"])
  {
    const at = await origin(page);
    await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 36, at.y + 24);
    if (cancel === "escape") { await page.keyboard.press("Escape"); }
    else if (cancel === "blur") { await page.evaluate(() => window.dispatchEvent(new Event("blur"))); }
    else { await page.locator(".schematic").dispatchEvent(cancel, { pointerId: 1 }); }
    await page.mouse.up();
    await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(168 144)");
    expect(await edits(page, "drag")).toEqual([]);
    expect(await edits(page, "select")).toEqual([]);
  }
});

test("a locked component remains selectable but cannot be dragged", async ({ page }) =>
{
  await start(page, { group: false, locked: true, refuse: false });
  const at = await origin(page);
  await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 36, at.y + 24); await page.mouse.up();
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(168 144)");
  expect(await edits(page, "drag")).toEqual([]);
  await expect.poll(() => edits(page, "select")).toEqual([{ type: "select", id: 1 }]);
});

test("a refused drag restores the real snapshot and exposes the native error", async ({ page }) =>
{
  await start(page, { group: false, locked: false, refuse: true });
  const at = await origin(page);
  await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 36, at.y + 24); await page.mouse.up();
  await expect(page.getByRole("alert")).toContainText("The component changed during the drag");
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(168 144)");
  expect(await edits(page, "drag")).toHaveLength(1);
});

test("a pending native move keeps the preview until the committed snapshot arrives", async ({ page }) =>
{
  await start(page, { group: false, locked: false, refuse: false }, true);
  const at = await origin(page);
  await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 36, at.y + 24); await page.mouse.up();
  await expect.poll(() => edits(page, "drag")).toHaveLength(1);
  await expect(page.locator(".status-bar")).toContainText("Working…");
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(204 168)");
  await page.evaluate(() => (window as unknown as { __finishDrag: () => void }).__finishDrag());
  await expect(page.locator(".status-bar")).toContainText("Ready");
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(204 168)");
});

test("drag uses the panned camera, captures release outside the sheet and blocks competing view input", async ({ page }) =>
{
  await start(page);
  const sheet = page.locator(".schematic");
  const box = (await sheet.boundingBox())!;
  await page.mouse.move(box.x + 30, box.y + 30); await page.mouse.down({ button: "middle" });
  await page.mouse.move(box.x + 61, box.y + 47); await page.mouse.up({ button: "middle" });
  const at = await origin(page);
  await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 36, at.y + 24);
  await page.keyboard.press("Control+a"); expect(await edits(page, "selectAll")).toEqual([]);
  await page.mouse.wheel(0, -200); await expect(sheet).toHaveAttribute("data-zoom", "1");
  const end = { x: box.x + box.width + 12, y: box.y + 24 };
  await page.mouse.move(end.x, end.y); await page.mouse.up();
  const expected = { x: 14 + Math.round((end.x - at.x) / 12), y: 12 + Math.round((end.y - at.y) / 12) };
  await expect.poll(() => edits(page, "drag")).toEqual([{ type: "drag", id: 1, from: { x: 14, y: 12 }, to: expected, selected: [] }]);
});

test("a click with sub-grid motion remains selection and creates no drag edit", async ({ page }) =>
{
  await start(page);
  const at = await origin(page);
  await page.mouse.move(at.x, at.y); await page.mouse.down(); await page.mouse.move(at.x + 2, at.y + 1); await page.mouse.up();
  await expect.poll(() => edits(page, "select")).toEqual([{ type: "select", id: 1 }]);
  expect(await edits(page, "drag")).toEqual([]);
  await expect(page.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(168 144)");
});
