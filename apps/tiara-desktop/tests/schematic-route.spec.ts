import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type Edit } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function openSheet(page: Page, docked = false)
{
  await mockTauri(page, ({ empty, docked }) =>
  {
    const id = docked ? "document-2" : "main";
    const parts = [{ x: 10, y: 10 }, { x: 15, y: 4 }].map((at, i) => ({
      id: i + 1, at, kind: "R", label: "R" + (i + 1), value: "1k", rotation: "None", mirrored: false, hidden: false, locked: false,
      pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }],
    }));
    const original = { ...empty, name: "Routing fixture", documentId: id, interactiveOwner: id + ":[]", parts, selected: [1],
      wires: [{ id: 3, kind: "Wire", from: { x: 13, y: 10 }, to: { x: 21, y: 10 } }],
      netNames: [{ wire: 3, name: "OUT", visible: true, at: { x: 17, y: 10 } }],
      virtualLabels: [{ id: 5, end: { id: 3 }, at: { x: 14, y: 9 }, offset: { x: 1, y: -1 }, label: "SENSE" }] };
    let state = structuredClone(original);
    const previews: unknown[] = [];
    const commits: unknown[] = [];
    const drag = { moved: [{ id: 1, at: { x: 12, y: 13 } }], wires: [
      { id: 3, kind: "Wire", from: { x: 15, y: 13 }, to: { x: 21, y: 13 } },
      { id: 4, kind: "Wire", from: { x: 21, y: 13 }, to: { x: 21, y: 10 } },
    ] };
    Object.assign(window, { isTauri: true, previews, commits, autoWire: !docked, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { edit: Edit }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "auto_wire") { return Reflect.get(window, "autoWire"); }
        if (command === "preview_schematic_route")
        {
          previews.push(args);
          const edit = args.edit;
          if (edit.type === "wire" && edit.to.x === 19)
          {
            throw "Auto Wire would change electrical connections. Choose another position.";
          }
          if (edit.type === "drag" && edit.to.x === 15) { throw "The moved component would overlap another component."; }
          if (edit.type === "drag") { return drag; }
          if (edit.type !== "wire" && edit.type !== "bus") { throw new Error("Unexpected preview"); }
          if (edit.to.x === 18) { await new Promise<void>(resolve => Reflect.set(window, "resumeRoute", resolve)); }
          const kind = edit.type === "bus" ? "Bus" : "Wire";
          const corner = { x: edit.from.x, y: edit.to.y };
          return { moved: edit.type === "wire" ? [{ id: 2, at: { x: 15, y: 2 } }] : [],
            wires: [{ id: 6, kind, from: edit.from, to: corner }, { id: 7, kind, from: corner, to: edit.to }] };
        }
        if (command === "edit" || command === "dock_edit")
        {
          commits.push(args.edit);
          if (args.edit.type === "place") { throw "This placement would overlap another component or group. Choose a clear position."; }
          if (args.edit.type === "drag" && args.edit.to.x === 15) { throw "The moved component would overlap another component."; }
          if (args.edit.type === "drag")
          {
            state.parts[0].at = drag.moved[0].at;
            state.wires = drag.wires;
            state.canUndo = true;
          }
          if (args.edit.type === "undo") { state = structuredClone(original); }
        }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, docked });
  await page.goto(docked ? "/?detached=document-2" : "/");
  if (docked) { await expect(page.locator('[data-circuit-pane="document-2"]')).toBeVisible(); }
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(sheet.locator("[data-part-id]")).toHaveCount(2);
  const origin = await sheet.getByTestId("world").evaluate(node =>
  {
    const { e, f, a } = (node as SVGGraphicsElement).getScreenCTM()!;
    return { x: e, y: f, step: 12 * a };
  });
  const move = (x: number, y: number) => page.mouse.move(origin.x + x * origin.step, origin.y + y * origin.step);
  const click = async (x: number, y: number) => { await move(x, y); await page.mouse.down(); await page.mouse.up(); };
  const previews = () => page.evaluate(() => Reflect.get(window, "previews"));
  const commits = () => page.evaluate(() => Reflect.get(window, "commits"));
  return { sheet, move, click, previews, commits };
}

test("a drag previews the whole routed layer and attached labels, then commits once and undoes", async ({ page }) =>
{
  const { sheet, move, previews, commits } = await openSheet(page);
  const wire = sheet.locator('[data-wire-id="3"] line:last-child');
  const added = sheet.locator('[data-wire-id="4"] line:last-child');
  const edit = { type: "drag", id: 1, from: { x: 10, y: 10 }, to: { x: 12, y: 13 }, selected: [1] };
  for (const cancel of [true, false])
  {
    await move(10, 10); await page.mouse.down(); await move(12, 13);
    await expect(wire).toHaveAttribute("x1", "180");
    await expect(wire).toHaveAttribute("y1", "156");
    await expect(added).toHaveAttribute("y2", "120");
    await expect(sheet.locator("[data-wire-label-for]")).toHaveAttribute("x", "216");
    await expect(sheet.locator("[data-virtual-label-for]")).toHaveAttribute("x", "192");
    expect(await previews()).toContainEqual({ id: "main", owner: "main:[]", edit });
    expect(await commits()).toEqual([]);
    if (cancel) { await page.keyboard.press("Escape"); }
    await page.mouse.up();
    if (cancel) { await expect(added).toHaveCount(0); }
  }
  await expect.poll(commits).toEqual([edit]);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(added).toHaveCount(0);
  await expect(wire).toHaveAttribute("x1", "156");
});

test("a late route cannot replace the latest wire preview or keep a displaced part after Escape", async ({ page }) =>
{
  const { sheet, move, click, previews, commits } = await openSheet(page);
  const configure = page.getByRole("button", { name: "Wire", exact: true });
  await configure.click();
  await click(4, 4); await move(18, 7);
  await expect.poll(() => page.evaluate(() => typeof Reflect.get(window, "resumeRoute"))).toBe("function");
  await move(19, 7);
  const warning = page.getByRole("alert").filter({ hasText: "Auto Wire would change electrical connections." });
  await expect(warning).toBeVisible();
  expect(await commits()).toEqual([]);
  await move(20, 7);
  const path = sheet.locator(".wire-preview");
  await expect(path).toHaveAttribute("d", "M48 48 L48 84 M48 84 L240 84");
  await expect(warning).toHaveCount(0);
  const notice = page.getByRole("status").filter({ hasText: "Auto Wire will move R2" });
  await expect(notice).toBeVisible();
  await expect(sheet.locator('[data-part-id="2"]')).toHaveAttribute("transform", "translate(180 24)");
  await page.evaluate(() => Reflect.get(window, "resumeRoute")());
  await expect(path).toHaveAttribute("d", "M48 48 L48 84 M48 84 L240 84");
  await sheet.press("Escape");
  await expect(notice).toHaveCount(0);
  await expect(path).toHaveCount(0);
  await expect(sheet.locator('[data-part-id="2"]')).toHaveAttribute("transform", "translate(180 48)");
  expect(await commits()).toEqual([]);
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnBus"]').click();
  await click(4, 4); await move(20, 7);
  await expect(path).toHaveAttribute("d", "M48 48 L48 84 M48 84 L240 84");
  const edit = { type: "bus", from: { x: 4, y: 4 }, to: { x: 20, y: 7 } };
  expect(await previews()).toContainEqual({ id: "main", owner: "main:[]", edit });
  await click(20, 7);
  await expect.poll(commits).toEqual([edit]);
});

test("the main pane rolls back a blocked drag and shows a dismissible collision toast", async ({ page }) =>
{
  const { sheet, move } = await openSheet(page);
  await move(10, 10); await page.mouse.down(); await move(15, 4); await page.mouse.up();
  const toast = page.locator(".placement-toast");
  await expect(toast).toContainText("overlap another component");
  await expect(sheet.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(120 120)");
  await toast.getByRole("button", { name: "Dismiss collision warning" }).click();
  await expect(toast).toHaveCount(0);
});

test("a detached insert collision shows a temporary toast and keeps the placement tool", async ({ page }) =>
{
  const { sheet, click } = await openSheet(page, true);
  await sheet.press("r");
  await click(10, 10);
  const toast = page.locator(".placement-toast");
  await expect(toast).toContainText("placement would overlap");
  await expect(sheet.locator("[data-part-id]")).toHaveCount(2);
  await expect(page.getByLabel("Place component")).toHaveValue("R");
  await expect(toast).toHaveCount(0, { timeout: 8000 });
});

test("manual movement still previews a collision without changing the wires", async ({ page }) =>
{
  const { sheet, move, commits } = await openSheet(page, true);
  await move(10, 10); await page.mouse.down(); await move(15, 4);
  const warning = page.getByRole("alert").filter({ hasText: "overlap another component" });
  await expect(warning).toBeVisible();
  await expect(sheet.locator('[data-wire-id="3"] line:last-child')).toHaveAttribute("x1", "156");
  await page.keyboard.press("Escape"); await page.mouse.up();
  await expect(warning).toHaveCount(0);
  await expect(sheet.locator('[data-part-id="1"]')).toHaveAttribute("transform", "translate(120 120)");
  expect(await commits()).toEqual([]);
});

test("a detached pane honors manual mode and previews against its own document when Auto Wire resumes", async ({ page }) =>
{
  const { sheet, move, click, previews, commits } = await openSheet(page, true);
  const path = sheet.locator(".wire-preview");
  await sheet.press("w");
  await click(4, 4); await move(20, 7);
  await expect(path).toHaveAttribute("d", "M48 48 L240 84");
  expect(await previews()).toEqual([]);
  await sheet.press("Escape");
  await page.evaluate(() => Reflect.set(window, "autoWire", true));
  await sheet.press("w");
  await click(4, 4); await move(20, 7);
  await expect(path).toHaveAttribute("d", "M48 48 L48 84 M48 84 L240 84");
  const edit = { type: "wire", from: { x: 4, y: 4 }, to: { x: 20, y: 7 } };
  expect(await previews()).toEqual([{ id: "document-2", owner: "document-2:[]", edit }]);
  await click(20, 7);
  await expect.poll(commits).toEqual([edit]);
});
