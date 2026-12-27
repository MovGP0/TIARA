import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { GRID, snap, worldPoint } from "../src/geometry";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const state = { ...empty, shapes: [{ id: 1, kind: "Rectangle", from: { x: 70, y: 50 }, to: { x: 82, y: 58 } },
      { id: 4, kind: "Arc", from: { x: 78, y: 64 }, to: { x: 82, y: 70 } }],
      notes: [{ id: 2, kind: "Text", at: { x: 95, y: 45 }, text: "A stored note with a long label" }] };
    const calls: unknown[] = [];
    Object.assign(window, { isTauri: true, __calls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "edit")
      {
        const edit = args.edit as { type: string; id: number; kind: string; from: { x: number; y: number }; to: { x: number; y: number }; dx: number; dy: number };
        if (edit.type === "select") { state.selected = edit.id ? [edit.id] : []; }
        if (edit.type === "shape") { state.shapes.push({ id: 3, kind: edit.kind, from: edit.from, to: edit.to }); }
        if (edit.type === "move")
        {
          for (const shape of state.shapes.filter((item) => state.selected.includes(item.id)))
          {
            shape.from.x += edit.dx; shape.from.y += edit.dy; shape.to.x += edit.dx; shape.to.y += edit.dy;
          }
        }
      }
      return structuredClone(state);
    } } });
  }, emptySnapshot);
  await page.goto("/");
});

test("stored annotations are visible, selectable, movable and fully included by Fit", async ({ page }) =>
{
  await expect(page.locator(".sheet-shape")).toHaveCount(2);
  const arc = page.locator('[data-shape-id="4"]');
  await expect(arc.locator("path[data-shape-body]")).toHaveAttribute("d", /A/);
  await expect(arc.locator("[data-annotation-hit]")).toHaveAttribute("d", (await arc.locator("[data-shape-body]").getAttribute("d"))!);
  await expect(arc.locator("text")).toHaveCount(0);
  await expect(page.locator(".sheet-note")).toHaveText("A stored note with a long label");
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  const sheet = (await page.locator(".schematic").boundingBox())!;
  for (const item of await page.locator(".sheet-annotation").all())
  {
    const box = (await item.boundingBox())!;
    expect(box.x).toBeGreaterThan(sheet.x); expect(box.y).toBeGreaterThan(sheet.y);
    expect(box.x + box.width).toBeLessThan(sheet.x + sheet.width);
    expect(box.y + box.height).toBeLessThan(sheet.y + sheet.height);
  }
  await page.locator('[data-shape-id="1"] [data-annotation-hit]').click({ position: { x: 2, y: 2 } });
  await expect(page.locator('[data-shape-id="1"]')).toHaveClass(/selected/);
  await page.locator(".schematic").press("ArrowRight");
  await expect(page.locator('[data-shape-id="1"] [data-shape-body]')).toHaveAttribute("x", String(71 * GRID));
});

test("reference drawing commands use snapped world coordinates and cancel unfinished gestures", async ({ page }) =>
{
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnShape"]').hover();
  await page.locator('[data-command-id="mnRectangle"]').click();
  const sheet = page.locator(".schematic");
  await sheet.click({ position: { x: 160, y: 140 } });
  await expect(page.locator(".wire-preview")).toHaveCount(1);
  await sheet.press("Escape"); await expect(page.locator(".wire-preview")).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnShape"]').hover();
  await page.locator('[data-command-id="mnRectangle"]').click();
  const camera = { x: Number(await sheet.getAttribute("data-camera-x")), y: Number(await sheet.getAttribute("data-camera-y")), scale: Number(await sheet.getAttribute("data-zoom")) };
  await sheet.click({ position: { x: 160, y: 140 } }); await sheet.click({ position: { x: 240, y: 220 } });
  await expect(page.locator(".sheet-shape")).toHaveCount(3);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { edit?: unknown } }[] }).__calls);
  expect(calls.filter((call) => call.command === "edit").map((call) => call.args.edit)).toEqual([
    { type: "shape", kind: "Rectangle", from: snap(worldPoint({ x: 160, y: 140 }, camera)), to: snap(worldPoint({ x: 240, y: 220 }, camera)) },
  ]);
});
