import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot, type Edit } from "../src/types";
import type { CircuitTemplate, TemplateAction } from "../src/bridge";

async function setup(page: Page, snippets = false) {
  await mockTauri(page, ({ empty, snippets }) => {
    const parts = [1, 2].map(id => ({
      id, kind: "R", at: { x: id === 1 ? 5 : 17, y: 4 }, rotation: "None", mirrored: false, label: "R" + id,
      value: "1k", hidden: false, locked: false, pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }],
    }));
    const wires = [{ id: 3, kind: "Wire", from: { x: 8, y: 4 }, to: { x: 14, y: 4 } }];
    let selected: number[] = [];
    const original = { parts, wires, virtualLabels: snippets ? [{ end: { id: 3 }, label: "MID" }] : [] };
    let saved = structuredClone(original);
    let working = structuredClone(saved);
    const documents = [{ id: "sheet", name: "Original", modified: false }];
    let active = "sheet";
    const snapshot = () => structuredClone({ ...empty, ...documents.find(d => d.id === active),
      documentId: active, interactiveOwner: active + ":[]", documents, selected,
      ...(active === "sheet" ? original : working) });
    let items: CircuitTemplate[] = [{ id: "native", name: "Latch", format: "tsc", parts: 3, wires: 2 }];
    if (snippets) {
      items = [{ id: "pair", name: "Divider", format: "tsm", parts: 2, wires: 1 },
        { id: "broken", name: "Damaged", format: "tsm", parts: 2, wires: 1 }];
    }
    const calls: unknown[] = [];
    let revision = 0;
    Object.assign(window, { isTauri: true, templateCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action: TemplateAction; edit: Edit; id: string }) => {
        switch (command) {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "activate_document": active = args.id; selected = []; return snapshot();
          case "edit": {
            const edit = args.edit;
            if (edit.type === "selectAll") { selected = [1, 2, 3]; }
            if (edit.type === "select") { selected = edit.id == null ? [] : [edit.id]; }
            if (edit.type === "value") {
              if (active !== "scratch") { throw new Error("Cannot change the original"); }
              working.parts.find(p => p.id === edit.id)!.value = edit.value;
              documents[1].modified = true;
            }
            return snapshot();
          }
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
              if (a.type === "preview") {
                if (a.id === "broken") { throw new Error("Unreadable template"); }
                return { document: structuredClone({ ...empty, ...saved, name: item.name, format: item.format }), templates: [] };
              }
              if (a.type === "edit") {
                if (a.owner !== "sheet:[]") { throw new Error("Wrong sheet"); }
                working = structuredClone(saved);
                active = "scratch"; selected = [];
                documents.push({ id: active, name: "Snippet - " + item.name, modified: true });
                return { document: snapshot(), templates: structuredClone(items) };
              }
              if (a.type === "saveChanges") {
                if (a.owner !== "scratch:[]" || active !== "scratch") { throw new Error("Wrong editor"); }
                if (Reflect.get(window, "stale")) { throw new Error("This template changed or was deleted."); }
                saved = structuredClone(working);
                item.id = String(++revision);
                return structuredClone({ updated: item, templates: items });
              }
              if (a.type === "remove") { items = items.filter(i => i !== item); }
              if (a.type === "rename") { item.id = String(++revision); item.name = a.name; }
              if (a.type === "replace") { item.id = String(++revision); }
              if (a.type === "stage") {
                return { templates: items, document: { ...snapshot(), pendingSelection: {
                  id: ++revision, ...saved, anchor: { x: 5, y: 4 }, symbols: [], shapes: [], notes: [], pictures: [],
                } } };
              }
            }
            return { templates: structuredClone(items) };
          }
          default: return snapshot();
        }
      },
    } });
  }, { empty: emptySnapshot, snippets });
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

async function editDivider(page: Page) {
  await setup(page, true);
  const calls = () => page.evaluate(() => Reflect.get(window, "templateCalls"));
  expect(await calls()).not.toContainEqual({ type: "preview", id: "pair" });
  await page.getByRole("button", { name: "Templates", exact: true }).click();
  const search = page.getByRole("searchbox", { name: "Find templates" });
  await search.fill("DIV");
  const row = page.getByRole("listitem", { name: "Divider" });
  const preview = row.getByRole("img", { name: "Preview of Divider" });
  const value = '[data-part-id="1"] .part-value';
  const net = '[data-virtual-label-for="3"]';
  await expect(preview.locator("[data-part-id]")).toHaveCount(2);
  await expect(preview.locator(".pin")).toHaveCount(4);
  await expect(preview.locator("[data-template-wire]")).toHaveCount(1);
  await expect(preview.locator(net)).toHaveText("MID");
  await expect(preview.locator(value)).toHaveText(/^1\s*k/);
  await row.getByRole("button", { name: "Enlarge preview of Divider" }).click();
  const enlarged = page.getByRole("dialog", { name: "Divider" });
  await expect(enlarged.locator("[data-template-wire]")).toHaveCount(1);
  await expect(enlarged.locator(".unknown-symbol")).toHaveCount(0);
  await enlarged.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("tab", { name: /Snippet - Divider/ })).toHaveAttribute("aria-selected", "true");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.locator('[data-part-id="1"]').click();
  const input = page.getByLabel("Component value", { exact: true });
  await input.fill("22k");
  await input.press("Enter");
  await expect(sheet.locator(value)).toHaveText(/^22\s*k/);
  await expect(preview.locator(value)).toHaveText(/^1\s*k/);
  await page.getByRole("button", { name: "Save edits", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Save template edits" });
  await expect(dialog).toBeVisible();
  expect(await calls()).not.toContainEqual(expect.objectContaining({ type: "saveChanges" }));
  return { calls, row, preview, sheet, value, net, search, dialog };
}

test("edit a named circuit in a separate tab and place the saved revision without changing previous copies", async ({ page }) => {
  const { calls, row, preview, sheet, value, net, dialog } = await editDivider(page);
  await dialog.getByRole("button", { name: "Save edits" }).click();
  await expect(dialog).toBeHidden();
  await expect(preview.locator(value)).toHaveText(/^22\s*k/);
  await expect(preview.locator(net)).toHaveText("MID");
  await page.getByRole("tab", { name: /Original/ }).click();
  await expect(sheet.locator(value)).toHaveText(/^1\s*k/);
  await expect(sheet.locator(net)).toHaveText("MID");
  await row.getByRole("button", { name: "Place", exact: true }).click();
  const ghost = sheet.locator("[data-schematic-placement]");
  await expect(ghost.locator(value)).toHaveText(/^22\s*k/);
  await expect(ghost.locator(".wire")).toHaveCount(1);
  await expect(ghost.locator(net)).toHaveText("MID");
  await sheet.click({ position: { x: 360, y: 240 } });
  await expect(ghost).toHaveCount(0);
  expect(await calls()).toEqual(expect.arrayContaining([
    { type: "preview", id: "pair" },
    { type: "edit", owner: "sheet:[]", id: "pair" },
    { type: "saveChanges", owner: "scratch:[]", id: "pair" },
    { type: "preview", id: "1" },
    { type: "stage", owner: "sheet:[]", id: "1" },
    { command: "place_schematic_selection", args: expect.objectContaining({ id: 2, owner: "sheet:[]" }) },
  ]));
});

test("reject stale saves, keep unsaved work and isolate damaged previews", async ({ page }) => {
  const { dialog, sheet, preview, value, search } = await editDivider(page);
  await page.evaluate(() => Reflect.set(window, "stale", true));
  await dialog.getByRole("button", { name: "Save edits" }).click();
  await expect(dialog.getByRole("alert")).toContainText("This template changed or was deleted.");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(sheet.locator(value)).toHaveText(/^22\s*k/);
  await expect(preview.locator(value)).toHaveText(/^1\s*k/);
  await search.fill("damaged");
  await expect(preview).toHaveCount(0);
  const damaged = page.getByRole("listitem", { name: "Damaged" });
  await expect(damaged).toContainText("Preview unavailable");
  await expect(damaged.getByRole("button", { name: "Retry preview" })).toBeVisible();
  await search.fill("divider");
  await expect(preview.locator(value)).toHaveText(/^1\s*k/);
});
