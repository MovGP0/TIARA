import { expect, test, type Page } from "@playwright/test";
import mainUi from "../src/reference/main-ui.json" with { type: "json" };
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const SOURCE = "fedcba9876543210";
const GRID = 12;

interface ReferenceItem { id?: string; label?: string }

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

const pictureLabel = searchJson(mainUi, "ExportWMF")?.label ?? "";

interface Export { source: string; width: number; height: number; svg: string; hasRed: boolean; hasBlue: boolean; pixelLength: number }

interface Options { empty?: boolean; picture?: boolean }

async function openSheet(page: Page, options: Options = {})
{
  await mockTauri(page, ({ empty, options }) =>
  {
    const nonEmpty = !options.empty;
    const state = {
      ...empty, access: "edit", format: "tsc", name: "Export sheet", documentId: "export", interactiveOwner: "export:[]",
      clipboardSource: "1234567890abcdef",
      pictureSource: nonEmpty ? "fedcba9876543210" : undefined,
      selected: nonEmpty ? [1] : [],
      wires: nonEmpty ? [
        { id: 1, kind: "Wire", from: { x: -3, y: 1 }, to: { x: 2, y: 1 } },
        { id: 2, kind: "Wire", from: { x: 30, y: 20 }, to: { x: 50, y: 20 } },
      ] : [],
      netNames: nonEmpty ? [{ wire: 1, name: "OUT", at: { x: 2, y: 1 }, visible: true }] : [],
      notes: nonEmpty ? [{ id: 4, kind: "Text", at: { x: 12, y: 8 }, text: "Unselected note" }] : [],
      pictures: nonEmpty && options.picture
        // The red picture fits entirely inside the blue one. Sorting by id would hide it.
        ? [{ id: 5, x: 19, y: 3, width: 6, height: 5, inset: 0, borderWidth: 0, background: null, border: null, media: "metafile" },
           { id: 3, x: 20, y: 4, width: 4, height: 3, inset: 0, borderWidth: 0, background: null, border: null, media: "metafile" }]
        : [],
    };
    const commands: string[] = [];
    const pictures: unknown[] = [];
    const clipboard: string[] = [];
    // "path" saves, "cancel" closes the native dialog, "error" fails natively.
    let mode = "path";
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      write: async () => { clipboard.push("write"); },
      writeText: async () => { clipboard.push("writeText"); },
      read: async () => { clipboard.push("read"); return []; },
      readText: async () => { clipboard.push("readText"); return ""; },
    } });
    document.addEventListener("copy", () => clipboard.push("copy-event"), true);
    document.addEventListener("cut", () => clipboard.push("cut-event"), true);
    Object.assign(window, { isTauri: true, __commands: commands, __exports: pictures, __clipboard: clipboard,
      __setExportMode: (next: string) => { mode = next; },
      __TAURI_INTERNALS__: { invoke: async (command: string, args: unknown) =>
      {
        commands.push(command);
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "schematic_picture_preview")
        {
          const image = document.createElement("canvas");
          image.width = image.height = 1;
          const context = image.getContext("2d");
          if (!context) { throw new Error("Missing test canvas"); }
          context.fillStyle = (args as { id: number }).id === 3 ? "#ff0000" : "#0000ff";
          context.fillRect(0, 0, 1, 1);
          const blob = await new Promise<Blob | null>((resolve) => image.toBlob(resolve));
          if (!blob) { throw new Error("Missing test picture"); }
          return blob.arrayBuffer();
        }
        if (command === "export_schematic_picture")
        {
          if (!(args instanceof Uint8Array)) { throw new Error("Expected a raw picture frame."); }
          const view = new DataView(args.buffer, args.byteOffset, args.byteLength);
          const source = new TextDecoder("ascii").decode(args.subarray(0, 16));
          const width = view.getUint32(16, true);
          const height = view.getUint32(20, true);
          const pixelAt = 24;
          const artworkAt = pixelAt + width * height * 4;
          const pixels = args.subarray(pixelAt, artworkAt);
          const svg = new TextDecoder().decode(args.subarray(artworkAt));
          let hasRed = false, hasBlue = false;
          for (let index = 0; index < pixels.length; index += 4)
          {
            if (pixels[index] > 200 && pixels[index + 1] < 60 && pixels[index + 2] < 60) { hasRed = true; }
            if (pixels[index] < 60 && pixels[index + 1] < 60 && pixels[index + 2] > 200) { hasBlue = true; }
            if (hasRed && hasBlue) { break; }
          }
          pictures.push({ source, width, height, svg, hasRed, hasBlue, pixelLength: pixels.length });
          if (mode === "cancel") { return null; }
          if (mode === "error") { throw new Error("Could not write C:\\Pictures\\sheet.png: access denied."); }
          return "C:\\Pictures\\sheet.png";
        }
        if (/clipboard|copy/i.test(command)) { clipboard.push(command); }
        return structuredClone(state);
      } } });
  }, { empty: emptySnapshot, options });
  await page.goto("/");
  if (!options.empty) { await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/); }
}

async function openPictureExport(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  const file = page.getByRole("menu", { name: "File", exact: true });
  await file.locator('[data-command-id="Export"]').click();
  const item = page.getByRole("menu", { name: "Export", exact: true }).locator('[data-command-id="ExportWMF"]');
  await expect(item).toBeVisible();
  await expect(item.locator(".menu-caption")).toHaveText(pictureLabel);
  return item;
}

async function exportPicture(page: Page)
{
  const before = (await exports(page)).length;
  const item = await openPictureExport(page);
  await expect(item).toBeEnabled();
  await item.click();
  await expect.poll(async () => (await exports(page)).length).toBe(before + 1);
  return (await exports(page))[before];
}

async function exports(page: Page)
{
  return page.evaluate(() => (window as unknown as { __exports: Export[] }).__exports);
}

async function commands(page: Page)
{
  return page.evaluate(() => (window as unknown as { __commands: string[] }).__commands);
}

async function clipboard(page: Page)
{
  return page.evaluate(() => (window as unknown as { __clipboard: string[] }).__clipboard);
}

async function setMode(page: Page, mode: "path" | "cancel" | "error")
{
  await page.evaluate((next) => (window as unknown as { __setExportMode: (mode: string) => void }).__setExportMode(next), mode);
}

/** Read the exported SVG in the browser so the checks follow its DOM rather than its spelling. */
async function inspect(page: Page, svg: string)
{
  return page.evaluate((text) =>
  {
    const root = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
    const ids = (name: string) => [...root.querySelectorAll(`[data-${name}-id]`)].map((node) => node.getAttribute(`data-${name}-id`));
    const viewBox = (root.getAttribute("viewBox") ?? "").split(/[\s,]+/).map(Number);
    return {
      root: root.localName,
      wires: ids("wire"), notes: ids("note"), pictures: ids("picture"),
      text: root.textContent ?? "",
      decorations: root.querySelectorAll(".part-hit, .wire-hit, .selection-box, .selection-rectangle, [data-optimization-target], [data-control-object]").length,
      selected: root.querySelectorAll(".selected, [data-picture-selected='true']").length,
      world: root.querySelectorAll('[data-testid="world"]').length,
      viewBox,
    };
  }, svg);
}

test("File Export Picture saves the whole sheet, including unselected objects, without decorations", async ({ page }) =>
{
  expect(pictureLabel).toBe("Picture (*.EMF;*.BMP;*.JPG;*.GIF;*PNG)...");
  await openSheet(page);
  const saved = await exportPicture(page);
  expect(saved.source).toBe(SOURCE);
  expect(saved.width).toBeGreaterThan(0);
  expect(saved.height).toBeGreaterThan(0);
  expect(saved.pixelLength).toBe(saved.width * saved.height * 4);
  expect(saved.svg).not.toBe("");

  const drawing = await inspect(page, saved.svg);
  expect(drawing.root).toBe("svg");
  expect(drawing.wires.sort()).toEqual(["1", "2"]);
  expect(drawing.notes).toEqual(["4"]);
  expect(drawing.text).toContain("Unselected note");
  expect(drawing.text).toContain("OUT");
  expect(drawing.decorations).toBe(0);
  expect(drawing.selected).toBe(0);
  expect(drawing.world).toBe(0);
  // The wires span x = -3 .. 50 grid squares, far beyond the one selected wire.
  const [, , across, down] = drawing.viewBox;
  expect(across).toBeGreaterThanOrEqual(53 * GRID);
  expect(down).toBeGreaterThanOrEqual(19 * GRID);
  expect(saved.width / saved.height).toBeCloseTo(across / down, 1);

  // Exporting changes neither the document nor the selection, and the clipboard is untouched.
  await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await clipboard(page)).toEqual([]);
  expect((await commands(page)).filter((command) => /clipboard|copy|^edit$/i.test(command))).toEqual([]);
});

test("the exported picture does not depend on the view's zoom or pan", async ({ page }) =>
{
  await openSheet(page);
  const first = await exportPicture(page);
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const world = page.getByTestId("world");
  const before = await world.getAttribute("transform");
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  await expect(world).not.toHaveAttribute("transform", before ?? "");
  const zoom = await sheet.getAttribute("data-zoom");
  const second = await exportPicture(page);
  expect(second.width).toBe(first.width);
  expect(second.height).toBe(first.height);
  expect(second.svg).toBe(first.svg);
  expect(await sheet.getAttribute("data-zoom")).toBe(zoom);
  expect(await clipboard(page)).toEqual([]);
});

test("overlapping pictures retain document order in the exported bitmap", async ({ page }) =>
{
  await openSheet(page, { picture: true });
  await expect(page.locator('[data-picture-id="3"] image')).toHaveAttribute("href", /^data:image\/png/);
  const saved = await exportPicture(page);
  expect(saved.source).toBe(SOURCE);
  expect(saved.hasRed).toBe(true);
  expect(saved.hasBlue).toBe(true);
  // A vector companion is optional with raster content, but must be complete when sent.
  if (saved.svg)
  {
    const drawing = await inspect(page, saved.svg);
    expect(drawing.pictures).toEqual(["5", "3"]);
    expect(drawing.wires.sort()).toEqual(["1", "2"]);
  }
  expect(await clipboard(page)).toEqual([]);
});

test("cancelling the native save dialog is silent and the export can be retried", async ({ page }) =>
{
  await openSheet(page);
  await setMode(page, "cancel");
  const cancelled = await exportPicture(page);
  expect(cancelled.source).toBe(SOURCE);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByRole("menu")).toHaveCount(0);

  await setMode(page, "path");
  const saved = await exportPicture(page);
  expect(saved.width).toBe(cancelled.width);
  expect(saved.svg).toBe(cancelled.svg);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await clipboard(page)).toEqual([]);
});

test("a native export failure is reported and a retry succeeds", async ({ page }) =>
{
  await openSheet(page);
  await setMode(page, "error");
  await exportPicture(page);
  await expect(page.getByRole("alert")).toContainText("access denied");
  await expect(page.locator('[data-wire-id="2"]')).toHaveCount(1);

  await setMode(page, "path");
  await exportPicture(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect((await exports(page)).length).toBe(2);
  expect(await clipboard(page)).toEqual([]);
});

test("Picture export is disabled for an empty sheet", async ({ page }) =>
{
  await openSheet(page, { empty: true });
  const item = await openPictureExport(page);
  await expect(item).toBeDisabled();
  await item.click({ force: true });
  await page.keyboard.press("Escape");
  expect(await exports(page)).toEqual([]);
  expect(await commands(page)).not.toContain("export_schematic_picture");
});
