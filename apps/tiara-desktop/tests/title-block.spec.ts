import { expect, test, type Page } from "@playwright/test";
import mainUi from "../src/reference/main-ui.json" with { type: "json" };
import { emptySnapshot } from "../src/types";
import type { Block, Layout } from "../src/title-block/TitleBlock";
import { mockTauri } from "./fixtures/tauri";

interface ReferenceItem { id?: string; label?: string; shortcut?: string | null }
interface Call { command: string; args: Record<string, unknown> }
/** `block`: the native picker yields a template; `cancel`: the picker is dismissed; `stale`: the next commit is refused. */
type Mode = "block" | "cancel" | "stale";

/** Find a recovered menu entry by its original command ID. */
function searchJson(value: unknown, id: string): ReferenceItem | undefined
{
  if (Array.isArray(value)) { return value.map((item) => searchJson(item, id)).find(Boolean); }
  if (value && typeof value === "object")
  {
    const item = value as ReferenceItem & Record<string, unknown>;
    if (item.id === id && typeof item.label === "string") { return item; }
    return Object.values(item).map((child) => searchJson(child, id)).find(Boolean);
  }
  return undefined;
}

const reference = searchJson(mainUi, "mnTitleBlock");
const OWNER = "title-sheet:[]";
const STALE = "StaleTitleBlock: The title block session is no longer current.";

/** A small original template: one frame, two captions, three fields (60 x 18 mm). */
const layout: Layout = {
  fonts: [
    { family: "sans-serif", points: 8, color: "#000000", bold: false, italic: false, underline: false },
    { family: "sans-serif", points: 12, color: "#000000", bold: true, italic: false, underline: false },
  ],
  frames: [{ weight: 2, left: 0, top: 0, right: 60, bottom: 18 }],
  labels: [{ font: 0, x: 2, y: 1, text: "Project" }, { font: 0, x: 40, y: 10, text: "Rev" }],
  fields: [
    { font: 1, x: 2, y: 5, limit: 16, kind: "text" },
    { font: 0, x: 48, y: 10, limit: 3, kind: "revision" },
    { font: 0, x: 2, y: 13, limit: 10, kind: "date" },
  ],
  width: 60,
  height: 18,
};
/** Staged for insertion: placement in grid squares, values empty. */
const staged: Block = { id: 0, x: 30, y: 20, width: 20, height: 6, layout, values: ["", "", ""], alignment: 0 };
const BLOCK_ID = 40;

/** One editable sheet holding a resistor; title block sessions and print preview are mocked. */
async function openWorkbench(page: Page)
{
  await mockTauri(page, ({ empty, owner, staged, blockId, stale }) =>
  {
    type Shape = typeof staged;
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const tabs = [{ id: "title-sheet", name: "Title sheet", modified: false }];
    const parts = [{ id: 1, kind: "R", value: "1k", label: "R1", at: { x: 4, y: 12 }, rotation: "None",
      mirrored: false, hidden: false, locked: false, pins: [] }];
    let blocks: Shape[] = [];
    let selected: number[] = [];
    let mode = "block";
    let nextToken = 0;
    const live = new Set<string>();
    const sessions = new Map<string, Shape>();
    const snapshot = () => ({ ...empty, format: "tsc", access: "edit", name: tabs[0].name, documentId: tabs[0].id,
      interactiveOwner: owner, documents: tabs, parts, titleBlocks: structuredClone(blocks), selected,
      pictureSource: "a123456789012345", canUndo: blocks.length > 0 });
    Object.assign(window, { isTauri: true, __calls: calls,
      __setTitleMode: (next: string) => { mode = next; },
      print: () => { calls.push({ command: "window.print", args: {} }); setTimeout(() => window.dispatchEvent(new Event("afterprint")), 0); },
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "begin_title_block":
          {
            calls.push({ command, args });
            if (args.owner !== owner) { throw new Error("StaleSchematic: The schematic changed before the title block was opened."); }
            if (args.id == null && mode === "cancel") { return null; }
            const source = args.id == null ? staged : blocks.find((block) => block.id === args.id);
            if (!source) { throw new Error(`UnknownTitleBlock: Title block ${String(args.id)} does not exist.`); }
            const token = `tb-${++nextToken}`;
            live.add(token);
            sessions.set(token, structuredClone(source));
            return { token, block: structuredClone(source) };
          }
          case "commit_title_block":
          {
            calls.push({ command, args });
            const token = args.token as string;
            if (mode === "stale" || args.owner !== owner || !live.has(token))
            {
              mode = "block";
              live.delete(token);
              throw new Error(stale);
            }
            live.delete(token);
            const base = sessions.get(token)!;
            const values = args.values as string[];
            const alignment = args.alignment as number;
            if (base.id === 0)
            {
              blocks = [...blocks, { ...base, id: blockId, values, alignment }];
            }
            else
            {
              blocks = blocks.map((block) => block.id === base.id ? { ...block, values, alignment } : block);
            }
            selected = [base.id === 0 ? blockId : base.id];
            return snapshot();
          }
          case "discard_title_block":
            calls.push({ command, args });
            live.delete(args.token as string);
            return;
          case "edit":
          {
            calls.push({ command, args });
            const action = args.edit as { type: string; id?: number | null };
            if (action.type === "select") { selected = action.id == null ? [] : [action.id]; }
            return snapshot();
          }
          case "export_schematic_picture":
          {
            const frame = args as unknown as Uint8Array;
            const view = new DataView(frame.buffer, frame.byteOffset, frame.byteLength);
            const offset = 24 + 4 * view.getUint32(16, true) * view.getUint32(20, true);
            calls.push({ command, args: { svg: new TextDecoder().decode(frame.subarray(offset)) } });
            return null;
          }
          case "open_print_preview":
            calls.push({ command, args });
            return { session: "title-print", document: snapshot(),
              page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } } };
          case "layout_print_preview":
            calls.push({ command, args });
            return { revision: `layout-${calls.length}`, left: 10, top: 10, scale: 0.6 };
          case "validate_print_preview":
          case "close_print_preview":
            calls.push({ command, args });
            return;
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          default: return snapshot();
        }
      } } });
  }, { empty: emptySnapshot, owner: OWNER, staged, blockId: BLOCK_ID, stale: STALE });
  await page.goto("/");
  await expect(page.getByRole("application", { name: "Schematic sheet" })).toBeVisible();
}

async function calls(page: Page, command?: string)
{
  const all = await page.evaluate(() => (window as unknown as { __calls: Call[] }).__calls);
  return command ? all.filter((call) => call.command === command) : all;
}

async function setMode(page: Page, mode: Mode)
{
  await page.evaluate((next) => (window as unknown as { __setTitleMode: (mode: string) => void }).__setTitleMode(next), mode);
}

async function openTitleBlockItem(page: Page)
{
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  const item = page.getByRole("menu", { name: "Insert", exact: true }).locator('[data-command-id="mnTitleBlock"]');
  await expect(item).toBeVisible();
  return item;
}

async function insertFromMenu(page: Page)
{
  const before = (await calls(page, "begin_title_block")).length;
  const item = await openTitleBlockItem(page);
  await expect(item).toBeEnabled();
  await item.click();
  await expect.poll(async () => (await calls(page, "begin_title_block")).length).toBe(before + 1);
  await expect(page.getByRole("menu")).toHaveCount(0);
}

function dialogParts(page: Page)
{
  const dialog = page.getByRole("dialog", { name: "Title Block" });
  return {
    dialog,
    title: dialog.getByRole("textbox", { name: /^Title/ }),
    revision: dialog.getByRole("textbox", { name: /^Revision/ }),
    date: dialog.getByRole("textbox", { name: /^Date/ }),
    preview: dialog.getByRole("img", { name: "Title block preview" }),
    ok: dialog.getByRole("button", { name: "OK", exact: true }),
    cancel: dialog.getByRole("button", { name: "Cancel", exact: true }),
  };
}

function placed(page: Page, id = BLOCK_ID)
{
  return page.getByRole("application", { name: "Schematic sheet" }).locator(`[data-title-block-id='${id}']`);
}

async function editPlaced(page: Page)
{
  const before = (await calls(page, "begin_title_block")).length;
  await placed(page).locator("rect[pointer-events='all']").dblclick();
  await expect.poll(async () => (await calls(page, "begin_title_block")).length).toBe(before + 1);
  expect((await calls(page, "begin_title_block")).at(-1)?.args).toEqual({ owner: OWNER, id: BLOCK_ID });
}

async function insertBlock(page: Page, values: [string, string, string])
{
  await insertFromMenu(page);
  const { dialog, title, revision, date, ok } = dialogParts(page);
  await expect(dialog).toBeVisible();
  await title.fill(values[0]);
  await revision.fill(values[1]);
  await date.fill(values[2]);
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(placed(page)).toBeVisible();
}

test("Insert Title Block is the recovered menu entry without a shortcut", async ({ page }) =>
{
  expect(reference?.label).toBe("Title Block...");
  expect(reference?.shortcut ?? null).toBeNull();
  await openWorkbench(page);
  const item = await openTitleBlockItem(page);
  await expect(item.locator(".menu-caption")).toHaveText("Title Block...");
  await expect(item.locator("kbd")).toHaveText("");
  await expect(item).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  expect(await calls(page, "begin_title_block")).toEqual([]);
});

test("the menu opens the dialog, previews typed values and commits a selected block", async ({ page }) =>
{
  await openWorkbench(page);
  await insertFromMenu(page);
  expect(await calls(page, "begin_title_block")).toEqual([{ command: "begin_title_block", args: { owner: OWNER, id: null } }]);
  const { dialog, title, revision, date, preview, ok } = dialogParts(page);
  await expect(dialog).toBeVisible();
  await expect(title).toHaveValue("");
  await expect(dialog.getByText("0/16")).toBeVisible();
  await expect(preview).toContainText("Project");
  await expect(preview).toContainText("Rev");
  await expect(dialog.getByRole("radio", { name: "Free" })).toBeChecked();

  await title.fill("Amplifier");
  await revision.fill("B");
  await date.fill("2026-12-23");
  await expect(dialog.getByText("9/16")).toBeVisible();
  await expect(preview).toContainText("Amplifier");
  await expect(preview).toContainText("B");
  await expect(preview).toContainText("2026-12-23");
  await expect(placed(page)).toHaveCount(0);

  await dialog.getByRole("radio", { name: "Bottom right" }).check();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page, "commit_title_block")).toEqual([{ command: "commit_title_block",
    args: { owner: OWNER, token: "tb-1", values: ["Amplifier", "B", "2026-12-23"], alignment: 4 } }]);
  expect(await calls(page, "discard_title_block")).toEqual([]);

  const block = placed(page);
  await expect(block).toHaveAttribute("transform", "translate(360 240)");
  await expect(block).toHaveAttribute("data-title-block-selected", "true");
  await expect(block).toContainText("Amplifier");
  await expect(block).toContainText("2026-12-23");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("an over-long field is flagged and blocks the commit until corrected", async ({ page }) =>
{
  await openWorkbench(page);
  await insertFromMenu(page);
  const { dialog, title, revision, ok } = dialogParts(page);
  await title.fill("A".repeat(17));
  await expect(title).toHaveAttribute("aria-invalid", "true");
  await expect(dialog.getByText("17/16")).toBeVisible();
  await revision.fill("ABCD");
  await expect(revision).toHaveAttribute("aria-invalid", "true");

  await ok.click();
  await expect(dialog.getByRole("alert")).toHaveText("Title allows at most 16 characters.");
  await expect(dialog).toBeVisible();
  expect(await calls(page, "commit_title_block")).toEqual([]);

  // Typing clears the message; the next invalid field is reported in turn.
  await title.fill("A".repeat(16));
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(title).not.toHaveAttribute("aria-invalid", "true");
  await ok.click();
  await expect(dialog.getByRole("alert")).toHaveText("Revision allows at most 3 characters.");
  expect(await calls(page, "commit_title_block")).toEqual([]);

  await revision.fill("ABC");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page, "commit_title_block")).map(({ args }) => args.values)).toEqual([["A".repeat(16), "ABC", ""]]);
  await expect(placed(page)).toBeVisible();
});

test("double-clicking a placed block edits it repeatedly with fresh sessions", async ({ page }) =>
{
  await openWorkbench(page);
  await insertBlock(page, ["Amplifier", "A", "2026-12-01"]);
  const { dialog, title, revision, preview, ok, cancel } = dialogParts(page);

  await editPlaced(page);
  await expect(dialog).toBeVisible();
  await expect(title).toHaveValue("Amplifier");
  await expect(revision).toHaveValue("A");
  await expect(preview).toContainText("Amplifier");
  await revision.fill("B");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(placed(page)).toHaveAttribute("data-title-block-selected", "true");

  await editPlaced(page);
  await expect(revision).toHaveValue("B");
  await title.fill("Power amplifier");
  await dialog.getByRole("radio", { name: "Top left" }).check();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(placed(page)).toContainText("Power amplifier");

  // A third edit is cancelled: its session is discarded and nothing changes.
  await editPlaced(page);
  await expect(title).toHaveValue("Power amplifier");
  await expect(dialog.getByRole("radio", { name: "Top left" })).toBeChecked();
  await title.fill("Discarded");
  await cancel.click();
  await expect(dialog).toHaveCount(0);
  await expect(placed(page)).toContainText("Power amplifier");
  await expect(placed(page)).not.toContainText("Discarded");

  const commits = (await calls(page, "commit_title_block")).map(({ args }) => args);
  expect(commits).toEqual([
    { owner: OWNER, token: "tb-1", values: ["Amplifier", "A", "2026-12-01"], alignment: 0 },
    { owner: OWNER, token: "tb-2", values: ["Amplifier", "B", "2026-12-01"], alignment: 0 },
    { owner: OWNER, token: "tb-3", values: ["Power amplifier", "B", "2026-12-01"], alignment: 1 },
  ]);
  expect((await calls(page, "discard_title_block")).map(({ args }) => args)).toEqual([{ token: "tb-4" }]);
  expect((await calls(page, "begin_title_block")).map(({ args }) => args)).toEqual([
    { owner: OWNER, id: null }, { owner: OWNER, id: BLOCK_ID }, { owner: OWNER, id: BLOCK_ID }, { owner: OWNER, id: BLOCK_ID },
  ]);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a stale commit is reported in the dialog, cancelling discards it and a retry succeeds", async ({ page }) =>
{
  await openWorkbench(page);
  await insertFromMenu(page);
  const { dialog, title, ok, cancel } = dialogParts(page);
  await title.fill("Stale");
  await setMode(page, "stale");
  await ok.click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("alert")).toContainText("StaleTitleBlock");
  await expect(dialog.getByRole("alert")).toContainText("no longer current");
  await expect(placed(page)).toHaveCount(0);
  expect(await calls(page, "commit_title_block")).toHaveLength(1);

  await cancel.click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(async () => (await calls(page, "discard_title_block")).map(({ args }) => args)).toEqual([{ token: "tb-1" }]);
  await expect(placed(page)).toHaveCount(0);

  await insertFromMenu(page);
  await expect(title).toHaveValue("");
  await title.fill("Fresh");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(placed(page)).toContainText("Fresh");
  expect((await calls(page, "commit_title_block")).at(-1)?.args)
    .toEqual({ owner: OWNER, token: "tb-2", values: ["Fresh", "", ""], alignment: 0 });
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("cancelling the native template picker is silent and the command can be retried", async ({ page }) =>
{
  await openWorkbench(page);
  const { dialog, ok } = dialogParts(page);
  await setMode(page, "cancel");
  await insertFromMenu(page);
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await calls(page, "discard_title_block")).toEqual([]);
  expect(await calls(page, "commit_title_block")).toEqual([]);

  await setMode(page, "block");
  await insertFromMenu(page);
  await expect(dialog).toBeVisible();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(placed(page)).toBeVisible();
  expect((await calls(page, "begin_title_block")).map(({ args }) => args)).toEqual(Array(2).fill({ owner: OWNER, id: null }));
  expect((await calls(page, "commit_title_block")).map(({ args }) => args.token)).toEqual(["tb-1"]);
});

test("Print Preview draws the title block as a measured print item beside the component", async ({ page }) =>
{
  await openWorkbench(page);
  await insertBlock(page, ["Amplifier", "C", "2026-12-23"]);

  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnPrintPreview"]').click();
  const dialog = page.getByRole("dialog", { name: "Print Preview" });
  const sheet = dialog.locator("[data-print-sheet]");
  const item = sheet.locator(`[data-print-item='${BLOCK_ID}']`);
  await expect(item).toBeVisible();
  await expect(item).toContainText("Amplifier");
  await expect(item).toContainText("2026-12-23");
  // Printing draws no interactive hit area or selection.
  await expect(sheet.locator("[data-title-block-id]")).toHaveCount(0);
  await expect(sheet.locator(".selection-rectangle")).toHaveCount(0);
  const ids = await sheet.locator("[data-print-item]").evaluateAll((items) => items.map((node) => node.getAttribute("data-print-item")));
  expect(ids).toContain(String(BLOCK_ID));
  expect(ids).toContain("1");

  await expect(dialog.getByRole("button", { name: "Print...", exact: true })).toBeEnabled();
  const measured = (await calls(page, "layout_print_preview")).at(-1)?.args.measured as
    { id: number; bounds: { left: number; top: number; right: number; bottom: number } }[];
  expect(measured.map(({ id }) => id).sort((a, b) => a - b)).toEqual([1, BLOCK_ID]);
  const bounds = measured.find(({ id }) => id === BLOCK_ID)?.bounds;
  // The block spans its placement in grid squares at 12 units each.
  expect(bounds?.left).toBeCloseTo(staged.x * 12, 1);
  expect(bounds?.top).toBeCloseTo(staged.y * 12, 1);
  expect(bounds?.right).toBeCloseTo((staged.x + staged.width) * 12, 1);
  expect(bounds?.bottom).toBeCloseTo((staged.y + staged.height) * 12, 1);

  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});

test("Picture export includes the title fields without a selection outline", async ({ page }) =>
{
  await openWorkbench(page);
  await insertBlock(page, ["Title export", "B", "2026-12-23"]);
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Export"]').click();
  await page.locator('[data-command-id="ExportWMF"]').click();
  await expect.poll(async () => (await calls(page, "export_schematic_picture")).length).toBe(1);
  const svg = (await calls(page, "export_schematic_picture"))[0].args.svg as string;
  expect(svg).toContain("Title export");
  expect(svg).toContain("2026-12-23");
  expect(svg).not.toContain("selection-rectangle");
});
