import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type Edit, type FootprintRow, type Part, type PartSymbol, type Snapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, lock: "none" | "root" | "child" = "none")
{
  await mockTauri(page, ({ empty, analysis, lock }) =>
  {
    let scope = 0;
    let selected = 1;
    let changed = false;
    const edits: Edit[] = [];
    // Two instances of the same sheet share local IDs. The two buffer
    // units on the parent are one physical package, with one designator.
    const part = (id: number, kind: string, value: string, label: string, x: number, y: number): Part => ({
      id, kind, value, label, at: { x, y }, hidden: false, locked: lock === "root" && !scope && id === 3
        || lock === "child" && scope === 2 && id === 1,
      rotation: "None", mirrored: false, pins: [{ name: "IN", offset: { x: -4, y: 0 } }, { name: "OUT", offset: { x: 4, y: 0 } }],
    });
    function symbol(item: Part): PartSymbol
    {
      const buffer = item.kind === "Buffer";
      const height = item.kind === "R" ? 0.6 : 2;
      return { id: item.id, name: item.kind, class: null, available: true, notices: [],
        bounds: { left: -4, top: -height, right: 4, bottom: height },
        primitives: [
          { type: "line", from: { x: -4, y: 0 }, to: { x: -2, y: 0 } },
          { type: "line", from: { x: 2, y: 0 }, to: { x: 4, y: 0 } },
          buffer ? { type: "polyline", points: [{ x: -2, y: -2 }, { x: 2, y: 0 }, { x: -2, y: 2 }, { x: -2, y: -2 }] }
            : { type: "shape", mode: "rectangle", from: { x: -2, y: -height }, to: { x: 2, y: height }, stroke: [0, 0, 0], fill: null, width: 0 },
        ] };
    }
    function row({ id, label, kind }: Part): FootprintRow
    {
      const resistor = kind === "R";
      return { id, label, component: resistor ? "R" : "Buffer", class: resistor ? 522 : 725, unit: id === 4 ? 2 : 1,
        footprint: resistor ? "R_0805" : "SOIC-8", restriction: null };
    }
    function snapshot(): Snapshot
    {
      const parts = scope ? [
        part(1, "R", "1k", changed ? "R" + scope : "R7", 9, 10),
        part(2, "Buffer", "Buffer", changed ? "U" + 2 * scope : "U9", 23, 10),
      ] : [
        part(1, "Macro", "Channel", changed ? "U1" : "U8", 9, 10),
        part(2, "Macro", "Channel", changed ? "U3" : "U15", 9, 21),
        part(3, "Buffer", "Buffer A", changed ? "U5" : "U18", 23, 10),
        part(4, "Buffer", "Buffer B", changed ? "U5" : "U18", 23, 21),
      ];
      return { ...empty, name: "Dual channel.tsm", documentId: "dual", macroDepth: scope ? 1 : 0,
        interactiveOwner: scope ? "dual:[" + scope + "]" : "dual:[]", selected: scope ? [] : [selected],
        canUndo: changed && !scope, modified: changed, parts, symbols: parts.map(symbol),
        footprints: parts.filter(item => item.kind !== "Macro").map(row),
        wires: (scope ? [10] : [10, 21]).map((y, i) => ({ id: 8 + i, from: { x: 13, y }, to: { x: 19, y }, kind: "Wire" })) };
    }
    Object.assign(window, { isTauri: true, edits, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { edit: Edit }) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status")
        {
          return { owner: snapshot().interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "enter_macro_scope") { scope = selected; return snapshot(); }
        if (command === "leave_macro_scope") { scope = 0; return snapshot(); }
        if (command === "snapshot") { return snapshot(); }
        if (command !== "edit") { return null; }
        const { edit } = args;
        if (edit.type === "select" && edit.id) { selected = edit.id; }
        if (edit.type === "renumber" || edit.type === "undo")
        {
          edits.push(edit);
          if (scope) { throw new Error("Return to the main sheet."); }
          if (lock !== "none") { throw new Error("Unlock the component R7 inside U15 before renumbering."); }
          changed = edit.type === "renumber";
        }
        return snapshot();
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, lock });
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const labels = sheet.locator(".part-label");
  await expect(labels).toHaveText(["U8", "U15", "U18", "U18"]);
  async function tools()
  {
    await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
    await page.locator('[data-command-id="mnPCBTools"]').hover();
    return page.locator('[data-command-id="mnRenumberComps"]');
  }
  async function report()
  {
    await tools();
    await page.locator('[data-command-id="mnCompReport"]').click();
    return page.getByRole("dialog", { name: "Footprint Name Editor" });
  }
  async function enter(id: number)
  {
    const macro = sheet.locator('[data-part-id="' + id + '"]');
    if (!await macro.evaluate(element => element.classList.contains("selected")))
    {
      await page.getByTitle("Fit circuit (Home)").click();
      await macro.click();
    }
    await expect(macro).toHaveClass(/selected/);
    await page.getByRole("menuitem", { name: "File", exact: true }).click();
    await page.locator('[data-command-id="mnOpenMacro"]').click();
    await expect(page.getByRole("button", { name: "Back to parent sheet" })).toBeVisible();
  }
  async function leave()
  {
    await page.getByRole("button", { name: "Back to parent sheet" }).click();
    await expect(labels).toHaveCount(4);
  }
  async function wires()
  {
    return sheet.locator("[data-wire-id] .wire-hit").evaluateAll(items => items.map(item =>
      ["x1", "y1", "x2", "y2"].map(key => item.getAttribute(key))));
  }
  const commands = () => page.evaluate(() => Reflect.get(window, "edits"));
  return { labels, tools, report, enter, leave, wires, commands };
}

test("Renumber Components sends one global edit for both repeated instances and Undo restores all references", async ({ page }) =>
{
  const { labels, tools, enter, leave, report, wires, commands } = await open(page);
  const mainWires = await wires();
  await enter(1);
  const childWires = await wires();
  await expect(labels).toHaveText(["R7", "U9"]);
  const blocked = await tools();
  await expect(blocked).toBeDisabled();
  await expect(blocked).toHaveAccessibleDescription(/Return to the main sheet/);
  await page.keyboard.press("Escape"); await page.keyboard.press("Escape");
  const child = await report();
  await expect(child.getByRole("button", { name: "Renumber" })).toBeDisabled();
  await expect(child).toContainText("Return to the main sheet");
  await child.getByRole("button", { name: "Cancel" }).click();
  await leave();
  const menu = await tools();
  await expect(menu).toHaveAccessibleDescription(/every macro instance.*Undo/);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await menu.hover();
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/renumber-menu.png" });
  }
  await menu.click();
  await expect(labels).toHaveText(["U1", "U3", "U5", "U5"]);
  expect(await wires()).toEqual(mainWires);
  for (const id of [1, 2])
  {
    await enter(id);
    await expect(labels).toHaveText(["R" + id, "U" + 2 * id]);
    expect(await wires()).toEqual(childWires);
    await leave();
  }
  await page.keyboard.press("Control+z");
  await expect(labels).toHaveText(["U8", "U15", "U18", "U18"]);
  for (const id of [1, 2])
  {
    await enter(id);
    await expect(labels).toHaveText(["R7", "U9"]);
    await leave();
  }
  expect(await commands()).toEqual([{ type: "renumber" }, { type: "undo" }]);
});

test("Footprint Name Editor accepts shared units and makes the full renumbering scope visible", async ({ page }) =>
{
  const { report, commands, labels } = await open(page);
  const editor = await report();
  const renumber = editor.getByRole("button", { name: "Renumber" });
  await expect(renumber).toBeEnabled();
  await expect(renumber).toHaveAccessibleDescription(/every macro instance.*Undo/);
  await renumber.click();
  await expect(editor.getByLabel("Footprint for U5", { exact: true })).toHaveValue("SOIC-8");
  await expect(editor.getByLabel("Footprint for U5 unit 2")).toHaveValue("SOIC-8");
  await expect(page.locator(".notice[role=alert]")).toHaveCount(0);
  await expect(labels).toHaveText(["U1", "U3", "U5", "U5"]);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/renumber-macros.png" });
  }
  await editor.getByRole("button", { name: "Cancel" }).click();
  expect(await commands()).toEqual([{ type: "renumber" }]);
});

test("visible locks disable both renumber actions", async ({ page }) =>
{
  const { tools, report, commands } = await open(page, "root");
  const menu = await tools();
  await expect(menu).toBeDisabled();
  await expect(menu).toHaveAccessibleDescription(/Unlock all components/);
  await page.keyboard.press("Escape"); await page.keyboard.press("Escape");
  const editor = await report();
  await expect(editor.getByRole("button", { name: "Renumber" })).toBeDisabled();
  await expect(editor).toContainText("Unlock all components");
  expect(await commands()).toEqual([]);
});

test("a nested lock reports a native refusal with the original references and no undo entry", async ({ page }) =>
{
  const { tools, report, labels, commands } = await open(page, "child");
  const editor = await report();
  await editor.getByRole("button", { name: "Renumber" }).click();
  await expect(editor.getByRole("alert")).toContainText("Unlock the component R7 inside U15");
  await expect(editor.getByLabel("Footprint for U18 unit 2")).toHaveValue("SOIC-8");
  await editor.getByRole("button", { name: "Cancel" }).click();
  await (await tools()).click();
  await expect(page.getByRole("alert")).toContainText("Unlock the component R7 inside U15");
  await expect(labels).toHaveText(["U8", "U15", "U18", "U18"]);
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await expect(page.locator('[data-command-id="mnUndo"]')).toBeDisabled();
  expect(await commands()).toEqual([{ type: "renumber" }, { type: "renumber" }]);
});
