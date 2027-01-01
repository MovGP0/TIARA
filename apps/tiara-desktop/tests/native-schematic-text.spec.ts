import { expect, test } from "@playwright/test";
import { emptySnapshot, type SheetNote } from "../src/types";
import { mockTauri } from "./fixtures/tauri";
import type { EquationText } from "../src/formatted-text/types";

test("native schematic text retains the sub-grid position and font in the editor and Paste preview", async ({ page }) =>
{
  const nativeTitle: SheetNote = {
    id: 1, kind: "Text", at: { x: 23, y: 3 }, text: "Voltage Division",
    nativeText: {
      subGrid: [3, 0], fontFamily: "Arial", fontColor: 0x00800080, fontSize: 14, fontStyle: 1,
      symbolFont: "Symbol", mode: 0, background: 0x00ffffff, border: true, lineAttributes: [0],
    },
  };
  await mockTauri(page, ({ empty, nativeTitle }) =>
  {
    const state = { ...empty, format: "tsc", access: "edit", interactiveOwner: "document-1:[]",
      notes: [nativeTitle], canPaste: true };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { edit?: { type: string } } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "edit" && args.edit?.type === "paste")
        {
          return { ...state, pendingSelection: {
            id: 1, anchor: nativeTitle.at, notes: [nativeTitle], parts: [], wires: [], shapes: [], symbols: [], formattedNotes: [],
          } };
        }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, nativeTitle });
  await page.goto("/");
  const title = page.locator('[data-note-id="1"]').first();
  await expect(title.getByText("Voltage Division", { exact: true })).toBeVisible();
  const text = title.locator("text");
  await expect(text).toHaveAttribute("x", "280.5");
  await expect(text).toHaveAttribute("y", "36");
  await expect(text).toHaveCSS("fill", "rgb(128, 0, 128)");
  await expect(text).toHaveCSS("font-weight", "700");
  await expect(title.locator("[data-native-text-frame]")).toHaveCount(1);

  await page.locator(".schematic").press("Control+v");
  await expect(page.getByText("Voltage Division", { exact: true })).toHaveCount(2);
  const preview = page.locator('[data-note-id="1"]').last().locator("text");
  await expect(preview).toHaveCSS("fill", "rgb(128, 0, 128)");
  expect(Number(await preview.getAttribute("x")) % 12).toBe(4.5);
});

test("native Insert Text and note double-click use the same memo", async ({ page }) =>
{
  await mockTauri(page, ({ empty }) =>
  {
    const owner = "document-1:[]";
    const state = { ...empty, format: "tsc", access: "edit", interactiveOwner: owner };
    let at = { x: 0, y: 0 };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner?: string; at?: typeof at; id?: number;
        session?: string; action?: { type: string; body: string }; edit?: { type: string; id: number } } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "open_insert_text" && args.owner === owner && args.at)
        {
          at = args.at;
          return { session: "insert", at };
        }
        if (command === "open_edit_text" && args.owner === owner && args.id === 1)
        {
          return { session: "edit", at, existing: { body: state.notes[0].text, textFormat: "Plain" } };
        }
        if (command === "change_insert_text" && args.action?.type === "accept" && ["insert", "edit"].includes(args.session ?? ""))
        {
          state.notes = [{ id: 1, kind: "Text", at, text: args.action.body, nativeText: {
            subGrid: [0, 0], fontFamily: "Arial", fontColor: 0x00ff0000, fontSize: 8, fontStyle: 0,
            symbolFont: "Symbol", mode: 0, background: 0x00ffffff, border: true, lineAttributes: [0],
          } }];
          state.selected = [1];
        }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot });
  await page.goto("/");
  const tool = page.getByRole("button", { name: "Insert Text", exact: true });
  await tool.click();
  const dialog = page.getByRole("dialog", { name: "Text", exact: true });
  const memo = dialog.getByRole("textbox", { name: "Text body" });
  await memo.fill("Ω threshold");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(tool).toHaveAttribute("aria-pressed", "true");
  await page.locator(".schematic").press("Escape");
  const note = page.locator('[data-note-id="1"]');
  await note.getByText("Ω threshold").dblclick();
  await expect(memo).toHaveValue("Ω threshold");
  await memo.fill("Ω limit");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(note.getByText("Ω limit")).toBeVisible();
  await expect(note).toHaveCount(1);
  await expect(tool).toHaveAttribute("aria-pressed", "false");
});

test("native hyperlink activation and text editing use separate schematic routes", async ({ page }) =>
{
  const destination = String.raw`http:\\example.com`;
  const body = `See \\a(Example,${destination}) here`;
  const content: EquationText = { lines: [[{ type: "text", value: "See " },
    { type: "anchor", caption: [{ type: "text", value: "Example" }], destination }, { type: "text", value: " here" }]],
    fractionDistance: 0.5, lineHeight: 1, exponentSize: 0.75, exponentOverlap: 0.5, indexSize: 0.75, indexOverlap: 0.5, specialOverlap: 0.3 };
  const note: SheetNote = { id: 1, kind: "Text", at: { x: 0, y: 0 }, text: body, textFormat: "Tina",
    nativeText: { subGrid: [0, 0], fontFamily: "Arial", fontColor: 0, fontSize: 10, fontStyle: 0, symbolFont: "Symbol", mode: 0,
      background: null, border: false, lineAttributes: [0] } };
  await mockTauri(page, ({ empty, note, content }) =>
  {
    const owner = "document-1:[]";
    const state = { ...empty, format: "tsc", access: "edit", interactiveOwner: owner, notes: [note], formattedNotes: [{ id: note.id, content }] };
    const calls: unknown[] = [];
    Object.assign(window, { schematicLinkCalls: calls, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner?: string; id?: number; destination?: string; edit?: { type: string; id: number | null } } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "open_schematic_link") { calls.push(args); return; }
        if (command === "open_edit_text" && args.owner === owner && args.id === note.id)
        {
          return { session: "edit", at: note.at, existing: { body: note.text, textFormat: "Tina" } };
        }
        if (command === "change_insert_text") { return null; }
        if (command === "edit" && args.edit?.type === "select") { state.selected = args.edit.id == null ? [] : [args.edit.id]; }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, note, content });
  await page.goto("/");
  const linkedText = page.locator('[data-note-id="1"]');
  const link = linkedText.getByRole("link", { name: "Example", exact: true });
  const calls = () => page.evaluate(() => (window as unknown as { schematicLinkCalls: unknown[] }).schematicLinkCalls);
  await expect(linkedText.getByText("Example", { exact: true })).toHaveCSS("text-decoration-line", "underline");
  await expect.poll(calls).toEqual([]);
  await link.click();
  const request = { owner: "document-1:[]", id: 1, destination };
  await expect.poll(calls).toEqual([request]);
  await link.press("Enter");
  await expect.poll(calls).toEqual([request, request]);

  const dialog = page.getByRole("dialog", { name: "Text", exact: true });
  const memo = dialog.getByRole("textbox", { name: "Text body" });
  const prefix = linkedText.getByText("See", { exact: true });
  await prefix.dblclick();
  await expect(memo).toHaveValue(body);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await prefix.click();
  await expect(linkedText).toHaveClass(/selected/);
  await prefix.dblclick();
  await expect(memo).toHaveValue(body);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await link.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Properties…" }).click();
  await expect(memo).toHaveValue(body);
  await memo.press("End");
  await dialog.getByRole("button", { name: "Anchor", exact: true }).click();
  await expect(memo).toHaveValue(`${body}\\a(Link,http://www.)`);
  await expect.poll(calls).toEqual([request, request]);
});
