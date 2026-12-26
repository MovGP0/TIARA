import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { ExplorerAction, ExplorerInfo } from "../src/component-explorer/types";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const tab = { id: "first", name: "Voltage divider", modified: false };
    const info: ExplorerInfo = {
      session: "one", rows: ["Voltage divider", "V1", "R1", "R2", "GND1"].map((label, index) => ({
        node: label, identity: label, label, parent: index ? tab.name : null, owner: tab.id,
        part: index || null, propertiesAvailable: index > 0,
      })),
      selected: tab.name, query: "", searchAvailable: true,
    };
    const parts = [
      { kind: "V", value: "10", x: 12, y: 23 }, { kind: "R", value: "1k", x: 28, y: 12 },
      { kind: "R", value: "1k", x: 44, y: 23 }, { kind: "GND", value: "", x: 44, y: 36 },
    ].map(({ kind, value, x, y }, index) => ({
      id: index + 1, kind, value, at: { x, y }, label: info.rows[index + 1].label,
      rotation: index === 2 ? "Quarter" : "None", mirrored: false, hidden: false, locked: false,
      pins: (kind === "GND" ? [0] : [-3, 3]).map((d, i) => ({
        name: kind === "V" ? ["+", "-"][i] : kind === "GND" ? "0" : String(i + 1), offset: kind === "R" ? { x: d, y: 0 } : { x: 0, y: d },
      })),
    }));
    const wires = [[12, 20, 12, 12], [12, 12, 25, 12], [31, 12, 44, 12], [44, 12, 44, 20],
      [44, 26, 44, 36], [12, 26, 12, 36], [12, 36, 44, 36]].map(([x, y, x2, y2], i) =>
      ({ id: i + 5, from: { x, y }, to: { x: x2, y: y2 }, kind: "Wire" }));
    const sheet = { ...empty, name: tab.name, documentId: tab.id, documents: [tab], parts, wires };
    const calls: string[] = [];
    Object.assign(window, { isTauri: true, explorerCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action?: ExplorerAction } = {}) =>
      {
        if (command === "component_explorer" && args.action)
        {
          const action = args.action;
          calls.push(action.type);
          if (action.type === "select") { info.selected = action.node; }
          if (action.type === "search") { info.query = action.query; info.selected = "R1"; }
          const selected = parts.find((part) => part.label === info.selected);
          const document = selected && action.type === "select" ? { ...sheet, selected: [selected.id] } : null;
          return { info: action.type === "close" ? null : { ...info }, document, reveal: null, properties: null };
        }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], canRepeat: false, result: null, helpAvailable: false }; }
        return sheet;
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
});

async function openExplorer(page: Page)
{
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnComponentExplorer"]').click();
  const panel = page.getByRole("dialog", { name: "Component Explorer" });
  await expect(panel).toBeVisible();
  return panel;
}

test("docking, resizing and floating keep the current Explorer session and schematic visible", async ({ page }) =>
{
  const panel = await openExplorer(page);
  const search = panel.getByRole("textbox");
  await search.fill("R");
  await panel.getByRole("treeitem", { name: "R2" }).click();
  const selected = panel.getByRole("treeitem", { name: "R2", selected: true });
  await expect(selected).toBeVisible();
  const grip = panel.getByRole("separator");
  const grid = page.locator(".panel-grid");
  const initial = await panel.boundingBox();
  await panel.getByLabel("Dock Component Explorer left").click();
  await expect(panel).toHaveAttribute("data-dock", "left");
  await grip.press("ArrowRight");
  await expect(grip).toHaveAttribute("aria-valuenow", "310");
  const left = (await panel.boundingBox())!;
  expect(left.x + left.width).toBeLessThanOrEqual((await grid.boundingBox())!.x);
  await panel.getByLabel("Dock Component Explorer right").click();
  await grip.press("Shift+ArrowLeft");
  await expect(grip).toHaveAttribute("aria-valuenow", "350");
  const center = (await grid.boundingBox())!;
  expect(center.x + center.width).toBeLessThanOrEqual((await panel.boundingBox())!.x);
  await expect(selected).toBeVisible();
  await expect(search).toHaveValue("R");
  await page.getByTitle("Fit circuit (Home)").click();
  await search.focus();
  await expect(page.locator(".unknown-symbol")).toHaveCount(0);
  await panel.getByLabel("Float Component Explorer").click();
  await expect(panel).toHaveAttribute("data-dock", "floating");
  expect(await panel.boundingBox()).toEqual(initial);
  await grip.press("ArrowDown");
  await grip.press("ArrowRight");
  await panel.getByRole("heading").dblclick();
  await expect(panel).toHaveAttribute("data-dock", "left");
  await panel.getByRole("heading").dblclick();
  await expect(panel).toHaveAttribute("data-dock", "floating");
  expect(await panel.boundingBox()).toEqual({ ...initial, width: initial!.width + 10, height: initial!.height + 10 });
  await expect(selected).toBeVisible();
  await expect(search).toHaveValue("R");
  expect(await page.evaluate(() => Reflect.get(window, "explorerCalls").filter((call: string) => call === "open" || call === "close"))).toEqual(["open"]);
});

test("dragging docks at an edge, restores the chosen width and floats temporarily on small screens", async ({ page }) =>
{
  await page.evaluate(() => localStorage.setItem("tiara.component-explorer-layout.v1", "{bad"));
  const panel = await openExplorer(page);
  await panel.getByRole("heading").hover();
  await page.mouse.down();
  await page.mouse.move(1435, 120, { steps: 4 });
  await expect(panel).toHaveAttribute("data-drop", "right");
  await page.mouse.up();
  await expect(panel).toHaveAttribute("data-dock", "right");
  const grip = panel.getByRole("separator");
  await grip.hover();
  await page.mouse.down();
  const bounds = (await grip.boundingBox())!;
  await page.mouse.move(bounds.x + bounds.width / 2 - 50, 220);
  await page.mouse.up();
  await expect(grip).toHaveAttribute("aria-valuenow", "350");
  await page.setViewportSize({ width: 650, height: 500 });
  await expect(panel).toHaveAttribute("data-dock", "floating");
  await expect(panel.getByLabel("Dock Component Explorer left")).toBeDisabled();
  await page.setViewportSize({ width: 1440, height: 960 });
  await expect(panel).toHaveAttribute("data-dock", "right");
  await panel.getByLabel("Close Component Explorer").click();
  await expect(panel).toHaveCount(0);
  await openExplorer(page);
  await expect(grip).toHaveAttribute("aria-valuenow", "350");
  await page.reload();
  await openExplorer(page);
  await expect(panel).toHaveAttribute("data-dock", "right");
  await expect(grip).toHaveAttribute("aria-valuenow", "350");
});
