import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { NetlistEditorAction } from "../src/netlist-editor/types";
import { mockTauri } from "./fixtures/tauri";

const original = "Voltage divider\nV1 in 0 DC 10\nR1 in out 1k\nR2 out 0 1k\n.OP\n.END\n";
const draft = original.replace("out 0 1k", "out 0 2k");
const session = "netlist-1";
const owner = "sheet-1";
type DockRequest = { session: string | null; owner: string; docked: boolean };

async function start(page: Page, rejectFirst = false)
{
  await mockTauri(page, ({ empty, analysis, original, session, owner, rejectFirst }) =>
  {
    const snapshot = { ...empty, interactiveOwner: owner, documentId: "sheet", name: "Divider" };
    const info = {
      session, revision: 1, generation: 1, pendingAction: null, openReady: false, warningsVisible: true,
      fileName: "divider.cir", modified: false, readOnly: false, text: original, canUndo: false,
      selection: { start: 0, end: 0 }, selectionMode: "normal",
      search: { open: false, replaceOpen: false, options: { query: "", direction: "forward", caseSensitive: false, wholeWord: false },
        replaceOptions: { query: "", replacement: "", caseSensitive: false, wholeWord: false } },
    };
    const dock: DockRequest[] = [];
    const commands: string[] = [];
    Object.assign(window, { isTauri: true, dock, commands, __TAURI_INTERNALS__: {
      invoke: async (method: string, args: Record<string, unknown> = {}) =>
      {
        if (method === "analysis_status") { return analysis; }
        if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (method === "symbol_libraries") { return []; }
        if (method === "dock_netlist_editor")
        {
          dock.push(args as DockRequest);
          if (rejectFirst && dock.length === 1) { throw new Error("Cannot dock a netlist owned by another circuit."); }
          return args.docked;
        }
        if (method !== "netlist_editor_dialog") { return snapshot; }
        const action = args.action as NetlistEditorAction;
        if (action.type === "open") { commands.push(action.type); }
        if (action.type === "change")
        {
          if (action.session !== session || action.revision !== info.revision) { throw new Error("Wrong netlist session or revision"); }
          info.revision++;
          const command = action.command;
          commands.push(command.type);
          switch (command.type)
          {
            case "text": info.text = command.text; info.modified = true; info.canUndo = true; break;
            case "undo": info.text = original; info.modified = false; info.canUndo = false; break;
            case "openFind": info.search.open = true; break;
            case "closeFind": info.search.open = false; break;
            case "requestClose": return null;
            default: throw new Error("Unexpected editor command " + command.type);
          }
        }
        return structuredClone(info);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, original, session, owner, rejectFirst });
  await page.goto("/");
  return page.getByRole("dialog", { name: "Netlist Editor", exact: true });
}

async function tools(page: Page)
{
  await page.getByRole("menubar", { name: "Main menu" }).getByRole("menuitem", { name: "Tools", exact: true }).click();
  return page.locator('[data-command-id="mnDockNetlistEditor"]');
}

async function open(page: Page)
{
  await tools(page);
  await page.locator('[data-command-id="mnSPiceEditor"]').click();
  return page.getByLabel("Netlist source", { exact: true });
}

async function calls(page: Page)
{
  return page.evaluate(() =>
  {
    const { dock, commands } = window as unknown as { dock: DockRequest[]; commands: string[] };
    return { dock, commands };
  });
}

async function fillsEditor(page: Page)
{
  const area = page.locator("main.editor");
  const editor = page.locator(".netlist-editor-window");
  await expect(editor).toHaveAttribute("data-docked", "true");
  await expect.poll(async () => editor.boundingBox()).toEqual(await area.boundingBox());
  await expect(area).toHaveJSProperty("inert", true);
}

test("docked editor fills the central panel and retains dirty text, selection, find and undo", async ({ page }) =>
{
  const editor = await start(page);
  const source = await open(page);
  await fillsEditor(page);
  await source.fill(draft);
  await expect(editor.getByText("divider.cir *", { exact: true })).toBeVisible();
  const element = await source.elementHandle();
  await source.evaluate((field: HTMLTextAreaElement) => field.setSelectionRange(field.value.indexOf("R2"), field.value.indexOf("R2") + 2));
  await source.press("Control+f");
  const query = editor.getByLabel("Find what");
  await query.fill("R2");
  await editor.getByLabel("Match case").check();
  await editor.getByRole("button", { name: "Undock Netlist Editor" }).click();
  await expect(editor).toHaveCSS("position", "fixed");
  await expect(query).toHaveValue("R2");
  const toggle = await tools(page);
  await expect(toggle).toHaveAttribute("aria-checked", "false");
  await toggle.click();
  await fillsEditor(page);
  await expect(query).toHaveValue("R2");
  await expect(editor.getByLabel("Match case")).toBeChecked();
  await expect(source).toHaveValue(draft);
  expect(await source.evaluate((field, previous) => field === previous, element)).toBe(true);
  await editor.getByRole("button", { name: "Close Find" }).click();
  await expect(query).toHaveCount(0);
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("R2");
  await source.press("Control+z");
  await expect(source).toHaveValue(original);
  await expect(editor.getByText("divider.cir", { exact: true })).toBeVisible();
  expect(await calls(page)).toEqual({ dock: [{ session, owner, docked: false }, { session, owner, docked: true }],
    commands: ["open", "text", "openFind", "closeFind", "undo"] });
  await source.fill(draft);
  await page.setViewportSize({ width: 980, height: 720 });
  await fillsEditor(page);
  await page.getByRole("button", { name: "Hide properties" }).click();
  await fillsEditor(page);
  await page.setViewportSize({ width: 1440, height: 960 });
  await fillsEditor(page);
  await expect(source).toHaveValue(draft);
});

test("floating editor honors Tools before opening and restores its own position after redocking", async ({ page }) =>
{
  const editor = await start(page);
  const toggle = await tools(page);
  await expect(toggle).toHaveAttribute("aria-checked", "true");
  await toggle.click();
  await expect(editor).toHaveCount(0);
  expect(await calls(page)).toEqual({ dock: [{ session: null, owner, docked: false }], commands: [] });
  const source = await open(page);
  await expect(editor).toHaveCSS("position", "fixed");
  await expect(page.locator("main.editor")).toHaveJSProperty("inert", false);
  await source.fill(draft);
  const header = page.getByLabel("Move Netlist Editor");
  const startBox = await editor.boundingBox();
  await header.press("Shift+ArrowRight");
  await expect.poll(async () => (await editor.boundingBox())?.x).toEqual((startBox?.x ?? 0) + 32);
  // Drag the native resize handle; the resulting inline size is for floating mode only.
  const box = await editor.boundingBox();
  if (!box) { throw new Error("Missing floating editor"); }
  await page.mouse.move(box.x + box.width - 4, box.y + box.height - 4);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width + 62, box.y + box.height + 38, { steps: 4 });
  await page.mouse.up();
  const resized = await editor.boundingBox();
  expect(resized?.width).toBeGreaterThan(box.width);
  await editor.getByRole("button", { name: "Dock Netlist Editor", exact: true }).click();
  await fillsEditor(page);
  await expect(header).toHaveCount(0);
  await editor.getByRole("button", { name: "Undock Netlist Editor" }).click();
  await expect.poll(async () => editor.boundingBox()).toEqual(resized);
  await expect(source).toHaveValue(draft);
  expect((await calls(page)).commands).toEqual(["open", "text"]);
});

test("a rejected owner leaves the checked layout and unsaved session intact", async ({ page }) =>
{
  const editor = await start(page, true);
  const source = await open(page);
  await source.fill(draft);
  await editor.getByRole("button", { name: "Undock Netlist Editor" }).click();
  await expect(page.getByRole("alert")).toContainText("owned by another circuit");
  await fillsEditor(page);
  await expect(source).toHaveValue(draft);
  const toggle = await tools(page);
  await expect(toggle).toHaveAttribute("aria-checked", "true");
  await toggle.click();
  await expect(editor).toHaveCSS("position", "fixed");
  expect((await calls(page)).commands).toEqual(["open", "text"]);
});
