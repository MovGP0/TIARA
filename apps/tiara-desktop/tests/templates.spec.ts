import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import type { CircuitTemplate, TemplateAction } from "../src/bridge";

async function setup(page: Page) {
  await mockTauri(page, empty => {
    const parts = [1, 2].map(id => ({
      id, kind: "R", at: { x: 5 * id, y: 4 }, rotation: "None", mirrored: false, label: "R" + id,
      value: "1k", hidden: false, locked: false, pins: [{ name: "1", offset: { x: -2, y: 0 } }, { name: "2", offset: { x: 2, y: 0 } }],
    }));
    const wires = [{ id: 3, kind: "Wire", from: { x: 7, y: 4 }, to: { x: 8, y: 4 } }];
    let selected: number[] = [];
    const snapshot = () => ({ ...empty, documentId: "sheet", interactiveOwner: "sheet:[]", parts, wires, selected });
    let items: CircuitTemplate[] = [{ id: "native", name: "Latch", format: "tsc", parts: 3, wires: 2 }];
    const calls: unknown[] = [];
    let revision = 0;
    Object.assign(window, { isTauri: true, templateCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action: TemplateAction; edit: { type: string } }) => {
        switch (command) {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "edit":
            if (args.edit.type === "selectAll") { selected = [1, 2, 3]; }
            return snapshot();
          case "discard_schematic_selection": calls.push({ command, args }); return;
          case "place_schematic_selection": calls.push({ command, args }); return snapshot();
          case "schematic_templates": {
            const a = args.action;
            calls.push(a);
            if (a.type === "create") {
              if (items.some(i => i.name === a.name)) { throw new Error("Name already in use"); }
              items.push({ id: String(++revision), name: a.name, format: "tsm", parts: 2, wires: 1 });
            } else if (a.type !== "list") {
              const item = items.find(i => i.id === a.id);
              if (!item) { throw new Error("Stale template"); }
              if (a.type === "remove") { items = items.filter(i => i !== item); }
              if (a.type === "rename") { item.id = String(++revision); item.name = a.name; }
              if (a.type === "replace") { item.id = String(++revision); }
              if (a.type === "stage") {
                return { templates: items, document: { ...snapshot(), pendingSelection: {
                  id: ++revision, parts, wires, anchor: { x: 5, y: 4 }, symbols: [], shapes: [], notes: [], pictures: [], virtualLabels: [],
                } } };
              }
            }
            return { templates: structuredClone(items) };
          }
          default: return snapshot();
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
}

test("open Templates by keyboard, manage wired selections and preview before placing", async ({ page }) => {
  await setup(page);
  const view = page.getByRole("menuitem", { name: "View", exact: true });
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await view.press("ArrowDown");
  const tools = page.locator('[data-command-id="view-tools"]');
  await expect(tools).toBeFocused();
  await tools.press("ArrowRight");
  await expect(page.locator('[data-command-id="mnComponentBar"]')).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator('[data-command-id="view-templates"]')).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(button("Save selection…")).toBeDisabled();
  await expect(button("Place")).toBeDisabled();
  await expect(button("Place")).toHaveAttribute("title", /TSC/);
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.press("Control+a");
  await button("Save selection…").click();
  const name = page.getByLabel("Template name");
  await name.fill("Latch");
  await button("Save template").click();
  await expect(page.getByText(/Name already in use/)).toBeVisible();
  await name.fill("  Pair ");
  await button("Save template").click();
  const search = page.getByRole("searchbox", { name: "Find templates" });
  await search.fill("PAIR");
  await expect(page.getByText("Latch")).toBeHidden();
  await expect(page.getByText("TSM · 2 components · 1 wire")).toBeVisible();
  await page.getByRole("listitem", { name: "Pair" }).getByRole("button", { name: "Rename" }).click();
  await name.fill("Divider");
  const confirm = (label: string) => page.getByRole("dialog").getByRole("button", { name: label, exact: true });
  await confirm("Rename").click();
  const row = page.getByRole("listitem", { name: "Divider" });
  const action = (label: string) => row.getByRole("button", { name: label, exact: true });
  await action("Replace").click();
  await confirm("Replace").click();
  const ghost = sheet.locator("[data-schematic-placement]");
  await action("Place").click();
  await expect(ghost).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ghost).toHaveCount(0);
  await action("Place").click();
  await expect(ghost).toBeVisible();
  await sheet.click({ position: { x: 168, y: 108 } });
  await expect(ghost).toHaveCount(0);
  await action("Delete").click();
  await confirm("Cancel").click();
  await action("Delete").click();
  await confirm("Delete").click();
  await expect(row).toHaveCount(0);
  const calls = await page.evaluate(() => Reflect.get(window, "templateCalls"));
  expect(calls).toEqual(expect.arrayContaining([
    { type: "create", owner: "sheet:[]", name: "Pair" },
    { type: "rename", id: "1", name: "Divider" },
    { type: "replace", id: "2", owner: "sheet:[]" },
    { type: "stage", id: "3", owner: "sheet:[]" },
    { command: "discard_schematic_selection", args: { owner: "sheet:[]", id: 4 } },
    { command: "place_schematic_selection", args: { owner: "sheet:[]", id: 5, at: { x: 10, y: 5 } } },
    { type: "remove", id: "3" },
  ]));
  await page.getByRole("tab", { name: "Components", exact: true }).click();
  await view.click();
  await tools.hover();
  await expect(page.locator('[data-command-id="view-templates"]')).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(tools).toHaveCount(0);
});
