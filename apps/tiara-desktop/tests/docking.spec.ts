import { editorWindows, moveSelectedTab } from "./fixtures/editorWindows";
import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { geometry, groups, move, reconcile, resize, type Layout } from "../src/docking/layout";

test("nested docking preserves each document exactly once and prunes empty groups", () => {
  const tabs = ["a", "b", "c"];
  let layout: Layout = { id: "g", tabs, selected: "a" };
  layout = move(layout, "c", { group: "g", zone: "left" }, "left");
  layout = move(layout, "b", { group: "left", zone: "bottom" }, "bottom");
  expect(groups(layout).map(g => g.tabs)).toEqual([["c"], ["b"], ["a"]]);
  layout = resize(layout, "split-left", 0.6);
  const { panes, bars } = geometry(layout, 1006, 606);
  expect(panes[1].rect).toEqual({ left: 0, top: 306, width: 600, height: 300 });
  expect(bars).toHaveLength(2);
  layout = move(layout, "c", { group: "g", zone: "center", before: "a" }, "other");
  layout = reconcile(layout, ["a", "c", "z"], "c");
  expect(layout).toEqual({ id: "g", tabs: ["c", "a", "z"], selected: "c" });
  expect(move(layout, "missing", { group: "g", zone: "right" }, "new")).toBe(layout);
});

async function setup(page: Page, count = 3) {
  await mockTauri(page, ({ empty, count }) => {
    const docs = ["Divider", "Oscillator", "Power"].slice(0, count)
      .map((name, i) => ({ id: "document-" + (i + 1), name, modified: false }));
    let active = docs[0].id;
    const calls: unknown[] = [];
    function snapshot(id: string) {
      const current = docs.find(d => d.id === id)!;
      return structuredClone({ ...empty, ...current, documentId: id, interactiveOwner: id + ":[]", documents: docs,
        canUndo: true, format: "tsm", access: "edit", wires: [{ id: 1, kind: "Wire", from: { x: 1, y: 1 }, to: { x: 5, y: 1 } }] });
    }
    const api = { invoke: async (name: string, args: { id: string }) => {
      if (name.startsWith("dock_") || name === "activate_document") { calls.push({ name, args }); }
      switch (name) {
        case "analysis_status": return { sources: [], result: null, canRepeat: false };
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "new_document": active = "document-4"; docs.push({ id: active, name: "Noname", modified: false }); break;
        case "activate_document": active = args.id; break;
        case "dock_snapshot": return snapshot(args.id);
        case "dock_edit":
        case "dock_save":
          docs.find(d => d.id === args.id)!.modified = name === "dock_edit";
          return snapshot(args.id);
        case "dock_open":
          if (Reflect.get(window, "rejectWindow")) { throw new Error("Cannot create child view."); }
          return;
        case "dock_done": return;
      }
      return snapshot(active);
    } };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: api, dockCalls: calls });
  }, { empty: emptySnapshot, count });
}

const tab = (page: Page, name: string) => page.getByRole("tab", { name: new RegExp(name) });
const item = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
async function returned(page: Page, id: string) {
  await page.evaluate(id => Reflect.get(window, "__TAURI_INTERNALS__").invoke("plugin:event|emit",
    { event: "tiara:dock-return", payload: id }), id);
}

test("drag reorder, split by edge, edit an inactive document, resize, move and rejoin", async ({ page }) => {
  await setup(page);
  await page.goto("/");
  const divider = tab(page, "Divider");
  const power = tab(page, "Power");
  const strip = page.getByRole("tablist", { name: "Open circuits" });
  await expect(divider).toBeVisible();
  await power.dragTo(divider, { targetPosition: { x: 3, y: 15 } });
  await expect(strip.getByRole("tab").first()).toHaveText("Power");
  await expect(power).toHaveAttribute("aria-selected", "true");
  const area = (await page.locator(".dock-space").boundingBox())!;
  await divider.dragTo(page.locator(".dock-space"), { targetPosition: { x: area.width - 22, y: area.height / 2 } });
  const split = page.getByRole("separator", { name: "Resize editor groups" });
  await expect(split).toHaveAttribute("aria-orientation", "vertical");
  const second = page.locator('[data-circuit-pane="document-3"]');
  await second.getByRole("button", { name: "Undo" }).click();
  await expect(power.getByLabel("Unsaved changes")).toBeVisible();
  await expect(divider).toHaveAttribute("aria-selected", "true");
  expect(await page.evaluate(() => Reflect.get(window, "dockCalls"))).toContainEqual({
    name: "dock_edit", args: { id: "document-3", owner: "document-3:[]", edit: { type: "undo" } },
  });
  await split.press("ArrowRight");
  await expect(split).toHaveAttribute("aria-valuenow", "55");
  if (process.env.TIARA_DOCK_SCREENSHOTS) { await page.screenshot({ path: process.env.TIARA_DOCK_SCREENSHOTS + "/dock.png" }); }
  await power.press("Shift+F10");
  await item(page, "Move to next group").click();
  await expect(strip.getByRole("tab")).toHaveCount(2);
  await tab(page, "Oscillator").click({ button: "right" });
  await item(page, "Unsplit all").click();
  await expect(split).toHaveCount(0);
  await expect(strip.getByRole("tab")).toHaveCount(3);
  await expect(power.getByLabel("Unsaved changes")).toBeVisible();
});

test("desktop window transfer, title bar return and rejected creation preserve the document", async ({ page }) => {
  await setup(page, 1);
  await page.goto("/");
  const divider = tab(page, "Divider");
  await divider.click({ button: "right" });
  await item(page, "Move to new window").click();
  await expect(divider).toHaveCount(0);
  await expect(tab(page, "Noname")).toBeVisible();
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "dockCalls"))).toContainEqual({
    name: "dock_open", args: { id: expect.stringMatching(/^editor-[a-f0-9]{32}$/), pythonDockId: undefined },
  });
  const group = await page.evaluate(() => Reflect.get(window, "dockCalls").find((c: { name: string }) => c.name === "dock_open").args.id);
  await returned(page, group);
  await expect(divider).toHaveAttribute("aria-selected", "true");
  await page.evaluate(() => Reflect.set(window, "rejectWindow", true));
  await divider.click({ button: "right" });
  await item(page, "Move to new window").click();
  await expect(page.getByText("Cannot create child view.", { exact: false }).first()).toBeVisible();
  await expect(divider).toBeVisible();
});

test("tool tabs group, float, swap sides, close and restore without losing a search", async ({ page }) => {
  await setup(page);
  await page.goto("/");
  const library = page.getByLabel("Component library panel");
  const properties = page.getByLabel("Properties panel", { exact: true });
  const search = library.getByLabel("Find components");
  const componentsTab = page.getByRole("tab", { name: "Components", exact: true });
  const propertiesTab = page.getByRole("tab", { name: "Properties", exact: true });
  await search.fill("capacitor");
  await componentsTab.dragTo(propertiesTab);
  await expect(library).toHaveAttribute("data-side", "right");
  await expect(properties).toBeHidden();
  await expect(search).toHaveValue("capacitor");
  await propertiesTab.click();
  await expect(properties).toBeVisible();
  await propertiesTab.press("Shift+F10");
  await item(page, "Dock left").click();
  await expect(properties).toHaveAttribute("data-side", "left");
  await expect(search).toHaveValue("capacitor");
  await library.getByRole("button", { name: "Move Components" }).click();
  await item(page, "Float in workbench").click();
  await expect(library).toHaveCSS("position", "fixed");
  await library.getByRole("button", { name: "Hide components" }).click();
  await expect(library).toBeHidden();
  await page.getByRole("button", { name: "Component library", exact: true }).click();
  await expect(search).toHaveValue("capacitor");
  await componentsTab.click({ button: "right" });
  await item(page, "Dock right").click();
  await page.reload();
  await expect(library).toHaveAttribute("data-side", "right");
  await expect(properties).toHaveAttribute("data-side", "left");
  expect((await library.boundingBox())!.x).toBeGreaterThan((await properties.boundingBox())!.x);
  await page.getByRole("button", { name: "Hide properties" }).click();
  await expect(properties).toBeHidden();
  await page.getByRole("button", { name: "Properties", exact: true }).click();
  await expect(properties).toBeVisible();
  await propertiesTab.click({ button: "right" });
  await item(page, "Reset tool layout").click();
  await expect(library).toHaveAttribute("data-side", "left");
  await expect(properties).toHaveAttribute("data-side", "right");
});

test("a detached circuit uses only its own editor, save and return commands", async ({ page }) => {
  await setup(page);
  await page.goto("/?detached=document-2");
  await expect(page.getByRole("tab", { name: "Oscillator" })).toBeVisible();
  await expect(page.getByRole("menubar")).toHaveCount(0);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await page.getByRole("button", { name: "Save circuit" }).click();
  await expect(page.getByLabel("Unsaved changes")).toHaveCount(0);
  await moveSelectedTab(page);
  const calls = await page.evaluate(() => Reflect.get(window, "dockCalls"));
  expect(calls.map((call: { name: string }) => call.name)).toEqual(["dock_snapshot", "dock_edit", "dock_save", "dock_done"]);
  expect(calls.every((call: { args: { id: string } }) => call.args.id === "document-2")).toBe(true);
});

test("tools share all four edges while document tabs stay in the center", async ({page}) => {
  await setup(page);
  await page.goto("/");
  const properties = page.getByLabel("Properties panel", { exact: true });
  for (const edge of ["top", "bottom", "left", "right"]) {
    await properties.getByRole("tab", { name: "Properties" }).press("Shift+F10");
    await item(page, "Dock " + edge).click();
    await expect(properties).toHaveAttribute("data-side", edge);
    await expect(properties).toBeVisible();
    await expect(page.getByRole("tab", { name: "Divider" })).toHaveAttribute("data-tab-kind", "document");
  }
});

test("editor windows move individual tabs, keep the selected circuit and return only their members", async ({page}) => {
  await setup(page);
  await page.goto("/");
  const { children, windows } = await editorWindows(page, setup);
  async function moveTab(name: string, where: string) {
    await tab(page, name).click();
    await expect(tab(page, name)).toHaveAttribute("aria-selected", "true");
    await moveSelectedTab(page, where);
  }
  await moveTab("Oscillator", "new window");
  await expect.poll(() => children.length).toBe(1);
  const first = children[0];
  await expect(tab(first, "Oscillator")).toBeVisible();
  await moveTab("Power", "Editor 1");
  await expect(tab(first, "Power")).toHaveAttribute("aria-selected", "true");
  await first.getByRole("button", { name: "Undo" }).click();
  await expect.poll(() => first.evaluate(() => Reflect.get(window, "dockCalls").at(-1).args.id)).toBe("document-3");
  await expect(first.getByRole("button", { name: "Dock back" })).toHaveCount(0);
  await moveSelectedTab(first, "new window");
  await expect.poll(() => children.length).toBe(2);
  const second = children[1];
  await expect(tab(second, "Power")).toBeVisible();
  await expect(tab(first, "Oscillator")).toHaveAttribute("aria-selected", "true");
  await expect(tab(first, "Power")).toHaveCount(0);
  await expect(second.getByRole("tab")).toHaveCount(1);
  await second.getByRole("button", { name: "Tab actions" }).click();
  await expect(item(second, "Move to Editor 2")).toHaveCount(0);
  await expect(item(second, "Move to main window")).toBeVisible();
  await item(second, "Move to Editor 1").click();
  await expect(tab(first, "Power")).toHaveAttribute("aria-selected", "true");
  await moveSelectedTab(first);
  await expect(tab(page, "Power")).toBeVisible();
  await expect(tab(first, "Oscillator")).toBeVisible();
  await returned(page, [...windows.keys()][0]);
  await expect(tab(page, "Oscillator")).toBeVisible();
});
