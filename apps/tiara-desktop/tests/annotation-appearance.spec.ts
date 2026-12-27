import { expect, test, type Locator, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot, type SheetNote, type Snapshot } from "../src/types";
import type { EquationText } from "../src/formatted-text/types";

const native: SheetNote = {
  id: 1, kind: "Text", at: { x: 0, y: 0 }, text: "Check polarity\r\nLonger explanation\r\nNever reverse the probe.\r\n",
  nativeText: {
    fontFamily: "Arial", fontColor: 0x00800080, fontSize: 13, fontStyle: 1, symbolFont: "Symbol", subGrid: [1, 0],
    background: null, border: false, mode: 3, lineAttributes: [0, 0, 0],
  },
};

async function open(page: Page, notes: SheetNote[], formattedNotes?: Snapshot["formattedNotes"])
{
  await mockTauri(page, ({ state }) =>
  {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { id?: number; edit?: { type: string } } = {}) =>
      {
        switch (command)
        {
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "analysis_status": return { sources: [], result: null, canRepeat: false, helpAvailable: false };
          case "open_edit_text": {
            const note = state.notes.find(item => item.id === args.id)!;
            return { session: "edit", at: note.at, existing: { body: note.text, textFormat: note.textFormat ?? "Plain" } };
          }
          case "change_insert_text": return null;
          case "open_print_preview": return { session: "notes", document: state,
            page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } } };
          case "layout_print_preview": return { revision: "layout", left: 30, top: 30, scale: 1 };
          case "close_print_preview": return;
          case "edit":
            if (args.edit?.type === "paste")
            {
              return { ...state, pendingSelection: {
                id: 1, anchor: state.notes[0].at, notes: state.notes, parts: [], wires: [], shapes: [], symbols: [], formattedNotes: state.formattedNotes,
              } };
            }
        }
        return structuredClone(state);
      },
    } });
  }, { state: { ...emptySnapshot, format: notes[0].nativeText ? "tsc" : "tsm", access: "edit",
    documentId: "text-test", interactiveOwner: "text-test:[]", notes, formattedNotes, canPaste: true,
    parts: [{ id: 8, label: "R1", value: "1k", kind: "R", at: { x: 14, y: 1 },
      pins: [], rotation: "None", mirrored: false, hidden: false, locked: false }] } });
  await page.goto("/");
  await expect(page.getByRole("application", { name: "Schematic sheet" })).toBeVisible();
}

test("native popup text shows its full source on hover, focus and edit without resizing the sheet", async ({ page }) =>
{
  await open(page, [native]);
  const note = page.locator('[data-note-id="1"]');
  const tooltip = page.getByRole("tooltip");
  await expect(note.locator("tspan")).toHaveText(["Check polarity", "..."]);
  const original = await note.boundingBox();
  await note.getByText("Check polarity", { exact: true }).hover();
  await expect(tooltip).toBeVisible();
  await expect(tooltip.locator("tspan")).toHaveText(["Check polarity", "Longer explanation", "Never reverse the probe."]);
  await expect(tooltip.locator("text")).toHaveCSS("fill", "rgb(128, 0, 128)");
  expect(await note.boundingBox()).toEqual(original);
  await page.mouse.move(1, 1);
  await expect(tooltip).toHaveCount(0);
  await note.focus();
  await expect(tooltip).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(tooltip).toHaveCount(0);
  await note.getByText("Check polarity", { exact: true }).dblclick();
  const dialog = page.getByRole("dialog", { name: "Text", exact: true });
  await expect(dialog.getByRole("textbox", { name: "Text body" })).toHaveValue(native.text.replaceAll("\r\n", "\n"));
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(note.locator("tspan")).toHaveText(["Check polarity", "..."]);
});

test("transparent, borderless text and compact popup equations use the same style for sheet, print and paste", async ({ page }) =>
{
  const equation: EquationText = {
    lines: [[{ type: "exponent", base: [{ type: "text", value: "x" }], exponent: [{ type: "text", value: "2" }] }],
      [{ type: "fraction", numerator: [{ type: "text", value: "U" }], denominator: [{ type: "text", value: "R" }] }]],
    fractionDistance: 0.2, lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, specialOverlap: 0.1,
  };
  await open(page, [
    { id: 1, kind: "Text", at: { x: 2, y: 1 }, text: "No frame", appearance: { background: null, border: "none", popup: false } },
    { id: 2, kind: "Text", at: { x: 2, y: 7 }, textFormat: "Tina", text: "\\e(x,2)\n\\f(U,R)",
      appearance: { background: null, border: "none", popup: true, properties: {
        fontFamily: "Arial", fontColor: 0x00800080, fontSize: 12, fontStyle: 2, ratios: [50, 25, 70, 10, 20, 10],
      } } },
  ], [{ id: 2, content: equation }]);
  const sheet = page.locator(".schematic");
  const formula = sheet.locator('[data-note-id="2"]');
  await expect(sheet.locator("[data-native-text-frame]")).toHaveCount(0);
  await expect(formula.locator("text")).toHaveText(["x", "2", "..."]);
  await expect(formula.locator("text").nth(1)).toHaveCSS("font-size", "5.5px");
  await expect(formula.locator("text").first()).toHaveCSS("font-style", "italic");
  await formula.locator("text").first().hover();
  const tooltip = page.getByRole("tooltip");
  await expect(tooltip.locator("text")).toHaveText(["x", "2", "U", "R"]);
  // An SVG horizontal line has zero bounding-box height.
  const bar = tooltip.locator('line[stroke="currentColor"]');
  await expect(bar).toHaveCount(1);
  expect(Number(await bar.getAttribute("x2"))).toBeGreaterThan(Number(await bar.getAttribute("x1")));
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  const command = page.locator('[data-command-id="mnPrintPreview"]');
  await expect(command).toBeEnabled();
  await command.click();
  const preview = page.getByRole("dialog", { name: "Print Preview" });
  await expect(preview.getByRole("button", { name: "Print...", exact: true })).toBeEnabled();
  await expect(preview.locator("[data-native-text-frame]")).toHaveCount(0);
  await expect(preview.locator('[data-note-id="1"]')).toHaveText("No frame");
  const printed = preview.locator('[data-note-id="2"]');
  await expect(printed.locator("text")).toHaveText(["x", "2", "..."]);
  await expect(printed.locator("text").first()).toHaveCSS("fill", "rgb(128, 0, 128)");
  await expect(printed.locator("text").nth(1)).toHaveCSS("font-size", "5.5px");
  await printed.hover();
  await expect(tooltip).toHaveCount(0);
  await preview.getByRole("button", { name: "Close", exact: true }).click();
  await sheet.press("Control+v");
  const placed = sheet.locator("[data-schematic-placement]");
  await expect(placed.locator('[data-note-id="2"] text')).toHaveText(["x", "2", "..."]);
  await expect(placed.locator("[data-native-text-frame], [tabindex]")).toHaveCount(0);
});

for (const format of ["tsc", "tsm"])
{
  test(`${format} keeps border style independent of background paint on sheet, print and paste`, async ({ page }) =>
  {
    const notes = (["solid", "dotted", "none"] as const).map((border, index): SheetNote =>
    {
      const background = index === 1 ? null : 0xe7f4ff;
      const note: SheetNote = { id: index + 1, kind: "Text", at: { x: 2, y: index * 6 }, text: `Label ${index + 1}` };
      return format === "tsc"
        ? { ...note, nativeText: { ...native.nativeText!, mode: 0, border: border !== "none", borderStyle: border, background, lineAttributes: [0] } }
        : { ...note, appearance: { background, border, popup: false } };
    });
    await open(page, notes);
    async function checkFrames(surface: Locator)
    {
      const frame = (id: number) => surface.locator(`[data-note-id="${id}"] [data-native-text-frame]`);
      await expect(frame(1)).toHaveCSS("fill", "rgb(255, 244, 231)");
      await expect(frame(1)).not.toHaveCSS("stroke", "none");
      await expect(frame(1)).toHaveCSS("stroke-dasharray", "none");
      await expect(frame(2)).toHaveCSS("fill", "none");
      await expect(frame(2)).not.toHaveCSS("stroke", "none");
      await expect(frame(2)).toHaveAttribute("stroke-dasharray", "1 2");
      await expect(frame(3)).toHaveCSS("fill", "rgb(255, 244, 231)");
      await expect(frame(3)).toHaveCSS("stroke", "none");
      for (const id of [1, 2, 3])
      {
        expect(await frame(id).evaluate(node =>
        {
          const box = (node as SVGRectElement).getBBox();
          const glyphs = node.parentElement!.querySelector("text")!.getBBox();
          return box.width > glyphs.width && box.height > glyphs.height;
        })).toBe(true);
      }
    }
    const sheet = page.locator(".schematic");
    await checkFrames(sheet);
    await page.getByRole("menuitem", { name: "File", exact: true }).click();
    await page.locator('[data-command-id="mnPrintPreview"]').click();
    const preview = page.getByRole("dialog", { name: "Print Preview" });
    await expect(preview.getByRole("button", { name: "Print...", exact: true })).toBeEnabled();
    await checkFrames(preview);
    await preview.getByRole("button", { name: "Close", exact: true }).click();
    await sheet.press("Control+v");
    await checkFrames(sheet.locator("[data-schematic-placement]"));
  });
}
