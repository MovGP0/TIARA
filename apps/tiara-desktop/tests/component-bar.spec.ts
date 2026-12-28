import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Action, Component, Row, View } from "../src/component-bar/types";

async function open(page: Page, empty = false)
{
  await mockTauri(page, ({ document, analysis, empty }) =>
  {
    const resistor: Component = { kind: "component", name: "id_component_resistor", handler: "TResistor",
      code: 9, source: "AnaComps.dll", icon: 2, path: "basic/resistor" };
    const original: Row[] = [
      { id: 1, kind: "include", name: "Sources.tcr" },
      { id: 2, kind: "group", name: "Workshop", visible: true, icon: "" },
      { id: 3, ...resistor },
    ];
    const view: View = {
      session: "bar-fixture", revision: 3, active: empty ? null : 8, dirty: false,
      files: empty ? [] : [
        { id: 4, name: "COMPREGY.TCR", installed: true, dirty: false, issue: null, canDelete: false },
        { id: 8, name: "Lab.tcr", installed: false, dirty: false, issue: null, canDelete: true },
      ],
      rows: empty ? [] : structuredClone(original), templates: [{ label: "Resistor · 9 · AnaComps.dll", item: resistor }], categories: ["Amplifiers"],
    };
    const calls: Action[] = [];
    let saveCount = 0;
    let next = 11;
    const library = { installed: false, revision: "start", totalModels: 0, categories: [], groups: [] };
    const files = new Map<number, Row[]>([[4, original.slice(1)], [8, view.rows]]);
    Object.assign(window, { isTauri: true, barCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action?: Action } = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "symbol_libraries") { return []; }
        if (command === "library_snapshot") { return library; }
        if (command !== "component_bar" || !args.action) { return document; }
        const action = args.action;
        calls.push(action);
        const dialog = () => ({ type: "dialog", view: structuredClone(view) });
        if (action.kind === "open") { return dialog(); }
        if (view.session !== action.session || view.revision !== action.revision) { throw new Error("Stale bar editor session"); }
        if (action.kind === "close") { return { type: "closed" }; }
        if (action.kind === "save")
        {
          if (++saveCount === 1) { throw new Error("Lab.tcr was changed by another editor."); }
          const groups = [{ id: "tcr:custom", name: "Workshop", imported: true, registration: "Workshop.tcr",
            entries: [{ id: "tcr:custom:1", semanticId: resistor.name, kind: "R", name: "Resistor", category: null }] }];
          return { type: "saved", reload: { library: { ...library, installed: true, revision: "end", groups }, document, message: "Component bar saved." } };
        }
        view.macro = null;
        if (action.kind === "select") { view.active = action.id; }
        else if (action.kind === "create")
        {
          if (action.name === "Taken") { throw new Error("Taken.tcr already exists."); }
          view.active = ++next;
          view.files.push({ id: next, name: action.name + ".tcr", installed: false, dirty: true, canDelete: !!view.files.length, issue: null });
          files.set(next, []);
        }
        else if (action.kind === "browse")
        {
          view.macro = { kind: "component", name: "Gain stage", code: 57, handler: "TMacroHandler",
            source: "$TINA\\MACROLIB\\Gain.tsm", icon: 0, path: "" };
        }
        else
        {
          const tab = view.files.find(file => file.id === view.active);
          if (!tab || tab.installed) { throw new Error("Read-only registry"); }
          if (action.kind === "deleteFile")
          {
            view.files = view.files.filter(file => file.id !== tab.id);
            view.active = 4;
          }
          if (action.kind === "reset" || action.kind === "defaults")
          {
            files.set(tab.id, structuredClone(action.kind === "reset" ? original : original.slice(1)));
          }
          if (action.kind === "edit")
          {
            const change = action.change;
            const rows = view.rows;
            if ("item" in change && "id" in change.item) { throw new Error("Unexpected item ID"); }
            if (change.op === "add" || change.op === "addGroup") { rows.push({ id: ++next, ...change.item }); }
            else
            {
              const index = rows.findIndex(row => row.id === change.id);
              if (index < 0) { throw new Error("Invalid selection"); }
              if (change.op === "replace") { rows[index] = { id: change.id, ...change.item }; }
              if (change.op === "duplicate") { rows.splice(index + 1, 0, { ...rows[index], name: change.name, id: ++next }); }
              if (change.op === "move") { rows.splice(index + (change.up ? -1 : 1), 0, ...rows.splice(index, 1)); }
              if (change.op === "remove") { rows.splice(index, rows[index].kind === "group" ? rows.length : 1); }
            }
          }
          tab.dirty = action.kind !== "reset";
        }
        view.rows = files.get(view.active ?? -1) ?? [];
        view.dirty = view.files.some(file => file.dirty) || action.kind === "deleteFile";
        view.revision++;
        return dialog();
      },
    } });
  }, { document: emptySnapshot, analysis: emptyAnalysis, empty });
  await page.goto("/");
  if (empty) { await page.getByLabel("Component group").selectOption("instruments"); }
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnComponentRackEditor"]').click();
  return page.getByRole("dialog", { name: "Component Bar Editor", exact: true });
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { barCalls: Action[] }).barCalls);
}

async function confirm(page: Page, title: string, yes: boolean)
{
  const prompt = page.getByRole("dialog", { name: title, exact: true });
  await prompt.getByRole("button", { name: yes ? "Yes" : "No", exact: true }).click();
  await expect(prompt).toHaveCount(0);
}

test("a first private file stages validated edits and only a successful OK reloads the bar", async ({ page }) =>
{
  const dialog = await open(page, true);
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  await button("New file").click();
  await dialog.getByLabel("File name").fill("Taken");
  await button("Close panel").click();
  await button("New file").click();
  await expect(dialog.getByLabel("File name")).toHaveValue("Taken");
  await button("Create file").click();
  await expect(dialog.getByRole("alert")).toContainText("already exists");
  await dialog.getByLabel("File name").fill("Workshop");
  await button("Create file").click();
  await expect(button("Delete file")).toBeDisabled();
  await button("Add group").click();
  await button("Apply").click();
  await expect(dialog.getByRole("alert")).toContainText("Enter a name");
  await dialog.getByLabel("Group name").fill("Workshop");
  await expect(button("OK")).toBeDisabled();
  await button("Apply").click();
  await button("Add component").click();
  await expect(dialog.getByLabel("Component ID")).toHaveValue("id_component_resistor");
  await button("Apply").click();
  await expect(dialog.getByRole("treeitem", { name: "Resistor" })).toHaveAttribute("aria-selected", "true");
  await button("OK").click();
  await expect(dialog.getByRole("alert")).toContainText("changed by another editor");
  await expect(page.getByLabel("Component group").locator("option[value='tcr:custom']")).toHaveCount(0);
  await button("OK").click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByLabel("Component group")).toHaveValue("instruments");
  await page.getByLabel("Component group").selectOption("tcr:custom");
  await expect(page.locator('.palette [data-component-id="tcr:custom:1"]')).toBeVisible();
  expect(await calls(page)).toContainEqual(expect.objectContaining({ kind: "edit", change: { op: "add", parent: 13, item: expect.objectContaining({ name: "id_component_resistor" }) } }));
});

test("protected includes, installed tabs and staged file deletion respect ownership", async ({ page }) =>
{
  const dialog = await open(page);
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  await expect(button("Delete")).toBeDisabled();
  await expect(button("Duplicate")).toBeDisabled();
  await dialog.getByRole("tab", { name: "COMPREGY.TCR" }).click();
  await expect(button("Add group")).toBeDisabled();
  await expect(button("Delete file")).toBeDisabled();
  await expect(dialog.getByLabel("Group name")).toBeDisabled();
  await dialog.getByRole("tab", { name: "Lab.tcr" }).click();
  await button("Delete file").click();
  await confirm(page, "Delete file?", false);
  await expect(dialog.getByRole("tab", { name: "Lab.tcr" })).toBeVisible();
  await button("Delete file").click();
  await confirm(page, "Delete file?", true);
  await expect(dialog.getByRole("tab", { name: "Lab.tcr" })).toHaveCount(0);
  await page.evaluate(() => (window as unknown as { __TAURI_INTERNALS__: { invoke: (name: string, args: object) => Promise<void> } })
    .__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "tiara:component-bar-close-before-exit" }));
  await confirm(page, "Discard changes?", false);
  await page.keyboard.press("Escape");
  await confirm(page, "Discard changes?", true);
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "select", "select", "deleteFile", "close"]);
});

test("component fields, macros, duplication and group removal remain local until OK", async ({ page }) =>
{
  const dialog = await open(page);
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const group = dialog.getByRole("treeitem", { name: "Workshop" });
  const resistor = dialog.getByRole("treeitem", { name: "Resistor", exact: true });
  await dialog.getByLabel("Show icons").uncheck();
  await expect(dialog.getByRole("tree").locator("img,svg.icon:not(.bar-disclosure *)")).toHaveCount(0);
  await dialog.getByLabel("Show icons").check();
  await group.press("ArrowRight");
  await expect(resistor).toBeFocused();
  await button("Add component").click({ modifiers: ["Shift"] });
  await dialog.getByLabel("New component ID").fill("spare");
  await button("Apply").click();
  await button("Move up").click();
  await expect(dialog.getByRole("treeitem").nth(2)).toContainText("spare");
  await button("Delete").click();
  await confirm(page, "Delete component?", false);
  await button("Delete").click();
  await confirm(page, "Delete component?", true);
  await button("Add component").click();
  await dialog.getByLabel("Template").selectOption({ label: "Amplifiers" });
  await expect(dialog.getByLabel("Source")).toHaveValue("[Amplifiers]");
  await expect(dialog.getByLabel("Code")).toHaveValue("-1100");
  await button("Apply").click();
  await button("Add component").click();
  await button("Browse macro…").click();
  await expect(dialog.getByLabel("Macro file")).toHaveValue("$TINA\\MACROLIB\\Gain.tsm");
  await button("Apply").click();
  await expect(dialog.getByRole("treeitem", { name: "Gain stage" })).toBeVisible();
  await group.click();
  await button("Delete").click();
  await confirm(page, "Delete group?", true);
  await expect(dialog.getByRole("treeitem")).toHaveCount(1);
  await button("Default").click();
  await confirm(page, "Restore defaults?", true);
  await expect(dialog.getByRole("treeitem")).toHaveCount(2);
  await button("Reset").click();
  await confirm(page, "Reset file?", true);
  await expect(dialog.getByRole("treeitem")).toHaveCount(3);
  await resistor.click();
  await dialog.getByLabel("Icon path").fill("basic/series_resistor");
  await button("Apply").click();
  await expect(dialog.getByRole("treeitem", { name: "Series Resistor" })).toBeVisible();
});

test("editing a private group prevents switching files until Apply or Revert", async ({ page }) =>
{
  const dialog = await open(page);
  const group = dialog.getByRole("treeitem", { name: "Workshop" });
  await group.click();
  await dialog.getByLabel("Visible on component bar").uncheck();
  await expect(dialog.getByRole("tab", { name: "COMPREGY.TCR" })).toBeDisabled();
  await dialog.getByRole("button", { name: "Revert" }).click();
  await expect(dialog.getByLabel("Visible on component bar")).toBeChecked();
  await dialog.getByLabel("Group name").fill("My sources");
  await dialog.getByLabel("Visible on component bar").uncheck();
  await dialog.getByRole("button", { name: "Apply" }).click();
  await expect(dialog.getByRole("treeitem", { name: /My sources/ })).toContainText("Hidden");
  await dialog.getByRole("button", { name: "Add component" }).click();
  await dialog.getByLabel("Code").fill("1.5");
  await dialog.getByRole("button", { name: "Apply" }).click();
  await expect(dialog.getByRole("alert")).toContainText("whole number");
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "edit"]);
  await dialog.getByLabel("Template").selectOption("macro");
  await dialog.getByRole("button", { name: "Browse macro…" }).click();
  await expect(dialog.getByLabel("Component ID")).toHaveValue("Gain stage");
});
