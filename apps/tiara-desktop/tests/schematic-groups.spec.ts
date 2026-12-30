import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type Edit, type SchematicGroup } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function setup(page: Page, native = false)
{
  await mockTauri(page, ({ empty, native }) =>
  {
    const calls: Edit[] = [];
    const groups: SchematicGroup[] = [];
    const state = { ...empty, name: "Group fixture", documentId: "main", interactiveOwner: "main:[]",
      format: native ? "tsc" : "tsm", selected: [1, 2], groups,
      parts: [10, 22, 38].map((x, i) => ({ id: i + 1, at: { x, y: 12 }, kind: "R", label: "R" + (i + 1),
        value: "1k", rotation: "None", mirrored: false, hidden: false, locked: false,
        pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] })),
      wires: [{ id: 4, kind: "Wire", from: { x: 13, y: 12 }, to: { x: 19, y: 12 } },
        { id: 5, kind: "Wire", from: { x: 25, y: 12 }, to: { x: 35, y: 12 } }],
    };
    const pair = { id: 10, name: "Pair", members: [1, 2, 4], ports: [{ key: "P2.2", at: { x: 25, y: 12 }, bus: false }] };
    function move(dx: number)
    {
      pair.ports[0].at.x += dx;
      state.parts[0].at.x += dx; state.parts[1].at.x += dx;
      state.wires[0].from.x += dx; state.wires[0].to.x += dx; state.wires[1].from.x += dx;
    }
    Object.assign(window, { isTauri: true, calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { edit: Edit }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "auto_wire") { return false; }
        if (command === "preview_schematic_route")
        {
          const edit = args.edit;
          if (edit.type !== "drag") { throw new Error("Unexpected preview"); }
          const dx = edit.to.x - edit.from.x;
          move(dx);
          const result = structuredClone({ wires: state.wires, moved: state.parts.slice(0, 2) });
          move(-dx);
          return result;
        }
        if (command === "edit")
        {
          const edit = args.edit;
          calls.push(edit);
          switch (edit.type)
          {
            case "group": groups.push(pair); state.selected = [...pair.members]; break;
            case "ungroup": groups.splice(0); break;
            case "select": state.selected = edit.id == null ? [] : [edit.id]; break;
            case "selectMany": state.selected = edit.ids; break;
            case "drag": move(edit.to.x - edit.from.x); break;
            case "move": if (state.selected.includes(1)) { move(edit.dx); } break;
            case "focusGroup": state.activeGroup = edit.id; state.selected = []; break;
            case "createGroup":
              groups.push({ id: 10 + groups.length, name: edit.name, parent: edit.parent, members: [], ports: [] });
              break;
            case "renameGroup": groups.find(row => row.id === edit.id)!.name = edit.name; break;
            case "deleteGroup":
              groups.splice(groups.findIndex(row => row.id === edit.id), 1); state.activeGroup = null; break;
            case "reparentGroup": groups.find(row => row.id === edit.id)!.parent = edit.parent; break;
            case "assignGroup":
              for (const row of groups) { row.members = row.members.filter(id => !edit.ids.includes(id)); }
              groups.find(row => row.id === edit.target)?.members.push(...edit.ids);
              state.selected = [];
              break;
          }
        }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, native });
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(sheet.locator("[data-part-id]")).toHaveCount(3);
  const point = (x: number, y: number) => sheet.getByTestId("world").evaluate((node, at) =>
  {
    const p = new DOMPoint(at.x * 12, at.y * 12).matrixTransform((node as SVGGraphicsElement).getScreenCTM()!);
    return { x: p.x, y: p.y };
  }, { x, y });
  const calls = () => page.evaluate(() => Reflect.get(window, "calls"));
  const menu = page.getByRole("menuitem", { name: "Edit", exact: true });
  const item = (name: string) => page.getByRole("menuitem", { name, exact: true });
  return { sheet, point, calls, menu, item };
}

test("the outline selects the entire group and ports follow a drag with Auto Wire off", async ({ page }) =>
{
  const { sheet, point, calls, menu, item } = await setup(page);
  await menu.click(); await item("Group selection").click();
  const outline = sheet.getByRole("button", { name: "Select group Pair" });
  const port = sheet.locator('[data-group-port="P2.2"]');
  await expect(port).toHaveAttribute("transform", "translate(300 144)");
  await sheet.click({ position: { x: 20, y: 45 } });
  await expect(outline).toHaveAttribute("aria-pressed", "false");
  await outline.press("Enter");
  await expect(outline).toHaveAttribute("aria-pressed", "true");
  expect(await calls()).toContainEqual({ type: "selectMany", ids: [1,2,4], add: false });
  const from = await point(10,12), to = await point(12,12);
  await page.mouse.move(from.x, from.y); await page.mouse.down(); await page.mouse.move(to.x, to.y);
  await expect(port).toHaveAttribute("transform", "translate(324 144)");
  await expect(sheet.locator('[data-part-id="2"]')).toHaveAttribute("transform", "translate(288 144)");
  await expect(sheet.locator('[data-wire-id="5"] line:last-child')).toHaveAttribute("x1", "324");
  await page.mouse.up();
  await expect.poll(calls).toContainEqual({ type: "drag", id: 1, from: { x: 10, y: 12 }, to: { x: 12, y: 12 }, selected: [1,2,4] });
  await sheet.press("ArrowRight");
  await expect(port).toHaveAttribute("transform", "translate(336 144)");
  const exterior = await point(32,12);
  await page.mouse.click(exterior.x, exterior.y);
  await expect(sheet.locator('[data-wire-id="5"]')).toHaveClass(/selected/);
  await sheet.press("ArrowDown");
  await expect.poll(calls).toContainEqual({ type: "move", dx: 0, dy: 1 });
  await expect(port).toHaveAttribute("transform", "translate(336 144)");
  const border = (await outline.locator(".group-frame").boundingBox())!;
  await page.mouse.click(border.x + border.width / 2, border.y);
  await expect(outline).toHaveAttribute("aria-pressed", "true");
  await menu.click(); await item("Ungroup").click();
  await expect(outline).toHaveCount(0);
  await expect(sheet.locator("[data-wire-id]")).toHaveCount(2);
});

test("the Groups tree supports focus, component assignment, nesting, rename and non-destructive delete", async ({ page }) =>
{
  const { sheet, calls, point } = await setup(page);
  await page.getByRole("button", { name: "Groups", exact: true }).click();
  const panel = page.getByLabel("Groups panel");
  const row = (name: string) => panel.getByRole("treeitem", { name, exact: true });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const confirm = (name: string) => page.getByRole("dialog").getByRole("button", { name, exact: true }).click();
  for (const name of ["Drive", "Sense"])
  {
    await button("New group…").click();
    await page.getByLabel("Group name").fill(name); await confirm("Create");
    await expect(row(name)).toBeVisible();
  }
  await panel.locator('[data-group-part="3"]').dragTo(row("Drive"));
  await expect.poll(calls).toContainEqual({ type: "assignGroup", ids: [3], target: 10 });
  await row("Sense").dragTo(row("Drive"));
  await expect(row("Sense")).toHaveAttribute("aria-level", "3");
  await row("Drive").click();
  await expect(sheet.locator('[data-part-id="1"]')).toHaveAttribute("data-outside-group", "true");
  const outside = await point(10, 12);
  const previous = await calls();
  await page.mouse.click(outside.x, outside.y);
  expect(await calls()).toEqual(previous);
  await button("Rename…").click();
  await page.getByLabel("Group name").fill("Output"); await confirm("Rename");
  await expect(row("Output")).toBeVisible();
  await row("All").click();
  await expect(sheet.locator('[data-part-id="1"]')).not.toHaveAttribute("data-outside-group", "true");
  const start = await point(10, 12), drop = (await row("Sense").boundingBox())!;
  await page.mouse.move(start.x, start.y); await page.mouse.down();
  await page.mouse.move(drop.x + 5, drop.y + 5); await page.mouse.up();
  await expect.poll(calls).toContainEqual({ type: "assignGroup", ids: [1], target: 11 });
  await row("Sense").click(); await button("Delete group…").click(); await confirm("Delete group");
  await expect(row("Sense")).toHaveCount(0);
  await expect(sheet.locator("[data-part-id]")).toHaveCount(3);
});

test("native sheets keep their existing selection commands and disable grouping", async ({ page }) =>
{
  const { menu, item } = await setup(page, true);
  await menu.click();
  await expect(item("Group selection")).toBeDisabled();
  await expect(item("Ungroup")).toBeDisabled();
});
