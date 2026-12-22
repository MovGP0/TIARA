import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { GRID } from "../src/geometry";
import { emptySnapshot } from "../src/types";
import type { Edit, SheetNote, Snapshot } from "../src/types";

async function open(page: Page, format: Snapshot["format"], canInsertOutputMarker = true, note?: SheetNote)
{
  await mockTauri(page, ({ empty, format, canInsertOutputMarker, note }) =>
  {
    const state = { ...empty, format, canInsertOutputMarker, interactiveOwner: "current-sheet",
      notes: note ? [note] : [], selected: note ? [note.id] : [] };
    const edits: Edit[] = [];
    Object.assign(window, { isTauri: true, __edits: edits,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "edit")
        {
          const edit = args.edit as Edit;
          edits.push(edit);
          if (edit.type === "analysisMarker")
          {
            const id = state.notes.length + 1;
            const input = edit.kind === "Input";
            state.notes.push({ id, kind: edit.kind, at: edit.at, text: input ? "In1" : "Out1",
              marker: { reference: edit.reference, subtype: input ? -1 : 0 } });
            state.selected = [id];
          }
          if (edit.type === "markerLabel")
          {
            if (edit.label === "Ω" && format === "tsc") { throw new Error("Cannot encode this legacy caption"); }
            state.notes = state.notes.map(item => item.id === edit.previous.id ? { ...item, text: edit.label } : item);
          }
        }
        return structuredClone(state);
      } } });
  }, { empty: emptySnapshot, format, canInsertOutputMarker, note });
  await page.goto("/");
  await expect(page.getByRole("status")).toHaveText("Ready");
}

const output: SheetNote = { id: 8, kind: "Output", at: { x: 8, y: 8 }, text: "Out1",
  marker: { reference: { x: 8, y: 13 }, subtype: 0 } };

test("Set Label accepts an output group suffix and keeps a refused native draft open", async function setMarkerLabelFromProperties({ page })
{
  await open(page, "tsc", true, output);
  const panel = page.getByRole("complementary", { name: "Properties panel" });
  await panel.getByRole("button", { name: "Set Label" }).click();
  const dialog = page.getByRole("dialog", { name: "Set Label" });
  const label = dialog.getByRole("textbox", { name: "Label" });
  await expect(label).toBeFocused();
  await expect(label).toHaveValue("Out1");
  await label.fill("Ω");
  await label.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("legacy caption");
  await expect(label).toHaveValue("Ω");
  await expect(panel).toContainText("Out1");
  await label.fill("Gain:2");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(panel).toContainText("Gain:2");
  await expect(page.locator('[data-note-id="8"]')).toContainText("Gain:2");
  expect((await edits(page)).at(-1)).toEqual({ type: "markerLabel", previous: output, label: "Gain:2", owner: "current-sheet" });
});

test("input label opens from the marker and Edit menu with cancellation and shortcut isolation", async ({ page }) =>
{
  const input: SheetNote = { ...output, kind: "Input", text: "Drive", marker: { reference: { x: 5, y: 10 }, subtype: -1 } };
  await open(page, "tsm", true, input);
  await page.locator('[data-note-id="8"] text').dblclick();
  const dialog = page.getByRole("dialog", { name: "Set Label" });
  await dialog.getByRole("textbox").fill("Discard");
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator('[data-command-id="mnEditAttributes"]').click();
  await expect(dialog.getByRole("textbox")).toHaveValue("Drive");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await edits(page)).toEqual([]);
});

for (const legacy of [
  { ...output, nativeCaptionAbsent: true },
  { ...output, kind: "Input" as const, marker: { reference: { x: 0, y: 0 }, subtype: -2 } },
  { ...output, marker: undefined },
])
{
  test(`legacy marker without a writable label is read-only (${legacy.marker?.subtype ?? "unpaired"})`, async ({ page }) =>
  {
    await open(page, "tsc", true, legacy);
    await expect(page.getByText("This marker has no editable label.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Set Label" })).toHaveCount(0);
    await page.locator('[data-note-id="8"] text').dblclick();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
    await expect(page.locator('[data-command-id="mnEditAttributes"]')).toBeDisabled();
  });
}

async function edits(page: Page)
{
  return page.evaluate(() => (window as unknown as { __edits: Edit[] }).__edits);
}

async function position(page: Page, x: number, y: number)
{
  return page.locator(".schematic").evaluate((element, point) =>
  {
    const rect = element.getBoundingClientRect();
    const { cameraX, cameraY, zoom } = (element as SVGSVGElement).dataset;
    return { x: rect.left + Number(cameraX) + point.x * point.grid * Number(zoom),
      y: rect.top + Number(cameraY) + point.y * point.grid * Number(zoom) };
  }, { x, y, grid: GRID });
}

for (const [kind, command, caption, format] of [
  ["Input", "mnInput", "In1", "tsm"], ["Output", "mnOutput", "Out1", "tsc"],
] as const)
{
  test(`Insert ${kind} previews and commits both snapped terminals in ${format.toUpperCase()}`, async ({ page }) =>
  {
    await open(page, format);
    await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
    await page.locator(`[data-command-id="${command}"]`).click();
    const first = kind === "Input" ? { x: -2, y: -2 } : { x: 14, y: 8 };
    const at = kind === "Input" ? await position(page, -1.5, -1.5) : await position(page, 14.2, 8.15);
    const reference = await position(page, 6.24, 5.18);
    await page.mouse.move(at.x, at.y);
    await page.mouse.down();
    await page.mouse.move(reference.x, reference.y, { steps: 6 });
    const span = page.locator("[data-marker-preview] [data-marker-span]");
    await expect(span).toHaveAttribute("x1", String(first.x * GRID));
    await expect(span).toHaveAttribute("y1", String(first.y * GRID));
    await expect(span).toHaveAttribute("x2", String(6 * GRID));
    expect(await edits(page)).toEqual([]);
    await page.mouse.up();
    await expect(page.locator("[data-marker-preview]")).toHaveCount(0);
    await expect(page.locator(".sheet-note.selected")).toHaveText(caption);
    await expect(page.locator(".schematic")).toHaveClass(/tool-select/);
    await expect.poll(() => edits(page)).toEqual([
      { type: "analysisMarker", kind, at: first, reference: { x: 6, y: 5 } },
    ]);
    await expect(page.locator("[data-wire-id]")).toHaveCount(0);
  });
}

test("marker shortcuts allow cancellation and ignore a click on one terminal", async ({ page }) =>
{
  await open(page, "tsm");
  const sheet = page.locator(".schematic");
  await sheet.press("Control+i");
  await expect(sheet).toHaveClass(/tool-marker:Input/);
  const at = await position(page, 6, 8), reference = await position(page, 10, 8);
  await page.mouse.click(at.x, at.y);
  await expect(page.locator("[data-marker-preview]")).toHaveCount(0);
  expect(await edits(page)).toEqual([]);
  await sheet.press("Control+u");
  await expect(sheet).toHaveClass(/tool-marker:Output/);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(reference.x, reference.y);
  await expect(page.locator("[data-marker-preview]")).toBeVisible();
  await sheet.press("Escape");
  await page.mouse.up();
  await expect(sheet).toHaveClass(/tool-select/);
  await expect(page.locator("[data-marker-preview]")).toHaveCount(0);
  await expect(page.locator(".sheet-note")).toHaveCount(0);
  expect(await edits(page)).toEqual([]);
});

test("Insert Output and its shortcut respect the native output slot limit", async ({ page }) =>
{
  await open(page, "tsc", false);
  const sheet = page.locator(".schematic");
  await sheet.press("Control+u");
  await expect(sheet).toHaveClass(/tool-select/);
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await expect(page.locator('[data-command-id="mnOutput"]')).toBeDisabled();
  await expect(page.locator('[data-command-id="mnInput"]')).toBeEnabled();
});
