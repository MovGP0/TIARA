import { expect, type Page } from "@playwright/test";
import { draftSymbols } from "../../src/draftSymbols";
import { GRID } from "../../src/geometry";
import { emptySnapshot, type Bounds, type Edit, type Part, type Point, type SheetShape, type Snapshot } from "../../src/types";
import { mockTauri } from "./tauri";

export const at = (x: number, y: number) => ({ x, y });

function part(id: number, kind: string, label: string, value: string, x: number, y: number, rotation: Part["rotation"] = "None"): Part
{
  return { id, kind, label, value, at: at(x, y), rotation, mirrored: false, hidden: false, locked: false,
    pins: draftSymbols[kind].pins.map(pin => ({ name: pin.name, offset: at(pin.x, pin.y) })) };
}

function rcFilter(): Snapshot
{
  const wire = (id: number, x: number, y: number, endX: number, endY: number) =>
    ({ id, kind: "Wire", from: at(x, y), to: at(endX, endY) });
  return { ...emptySnapshot, documentId: "1", interactiveOwner: "1:[]", name: "RC filter.tsm",
    parts: [part(1, "R", "R1", "1k", 16, 12), part(2, "C", "C1", "100n", 24, 19, "Quarter"),
      part(3, "V", "V1", "5", 8, 19), part(4, "GND", "", "", 16, 26)],
    wires: [wire(5, 8, 16, 8, 12), wire(6, 8, 12, 13, 12), wire(7, 19, 12, 24, 12), wire(8, 24, 12, 24, 16),
      wire(9, 24, 22, 24, 26), wire(10, 24, 26, 16, 26), wire(11, 16, 26, 8, 26), wire(12, 8, 26, 8, 22)] };
}

export async function sheetFixture(page: Page, caption = "", shapes: SheetShape[] = [])
{
  let state = rcFilter();
  if (caption) { state.notes = [{ id: 13, kind: "Text", at: at(14, 2), text: caption }]; }
  state.shapes = shapes;
  const edits: Edit[] = [];
  const files: string[] = [];
  let saved: Snapshot;
  let measured: { id: number; bounds: Bounds }[] = [];
  function apply(edit: Edit)
  {
    edits.push(structuredClone(edit));
    const id = 20 + state.shapes.length;
    switch (edit.type)
    {
      case "select": state.selected = edit.id === null ? [] : [edit.id]; return;
      case "selectMany": state.selected = edit.ids; return;
      case "shape": state.shapes.push({ id, kind: edit.kind, from: edit.from, to: edit.to }); break;
      case "polygon": {
        const points = structuredClone(edit.points);
        const xs = points.map(p => p.x), ys = points.map(p => p.y);
        state.shapes.push({ id, kind: "Polygon", points, from: at(Math.min(...xs), Math.min(...ys)), to: at(Math.max(...xs), Math.max(...ys)) });
        break;
      }
      case "drag":
      case "move": {
        const dx = edit.type === "move" ? edit.dx : edit.to.x - edit.from.x;
        const dy = edit.type === "move" ? edit.dy : edit.to.y - edit.from.y;
        for (const shape of state.shapes.filter(item => state.selected.includes(item.id)))
        {
          for (const p of [shape.from, shape.to, ...shape.points ?? []]) { p.x += dx; p.y += dy; }
        }
        break;
      }
      default: throw new Error("Unexpected edit: " + edit.type);
    }
    state.modified = true;
  }
  await page.exposeFunction("sheetCommand", (command: string, args: Record<string, unknown>) =>
  {
    switch (command)
    {
      case "analysis_status": return { sources: [], result: null, canRepeat: false };
      case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
      case "edit": apply(args.edit as Edit); break;
      case "save_document":
        files.push(command);
        state.modified = false;
        saved = structuredClone(state);
        saved.selected = [];
        break;
      case "open_document":
        files.push(command);
        state = structuredClone(saved);
        break;
      case "open_print_preview":
        files.push(command);
        return { session: "shapes", document: state,
          page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } } };
      case "layout_print_preview":
        measured = args.measured as typeof measured;
        return { revision: "layout", left: 10, top: 10, scale: 1 };
      case "close_print_preview": return;
    }
    return state;
  });
  await mockTauri(page, () =>
  {
    const host = window as unknown as { sheetCommand: (command: string, args: unknown) => Promise<unknown> };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: (command: string, args = {}) => host.sheetCommand(command, args),
    } });
  });
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(sheet.locator("[data-part-id]")).toHaveCount(4);
  const position = (point: Point) => sheet.evaluate((el, { point, grid }) =>
  {
    const rect = el.getBoundingClientRect();
    const camera = (el as SVGSVGElement).dataset;
    const step = grid * Number(camera.zoom);
    return { x: rect.x + Number(camera.cameraX) + point.x * step, y: rect.y + Number(camera.cameraY) + point.y * step };
  }, { point, grid: GRID });
  const click = async (point: Point, twice = false) =>
  {
    const { x, y } = await position(point);
    if (twice) { await page.mouse.dblclick(x, y); } else { await page.mouse.click(x, y); }
  };
  const hover = async (point: Point) =>
  {
    const { x, y } = await position(point);
    await page.mouse.move(x, y);
  };
  const draw = async (kind: SheetShape["kind"]) =>
  {
    await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
    await page.locator('[data-command-id="mnShape"]').hover();
    if (kind.startsWith("Arrow")) { await page.locator('[data-command-id="mnArrow"]').hover(); }
    await page.locator('[data-command-id="mn' + kind + '"]').click();
    await expect(sheet).toHaveClass(new RegExp("tool-shape:" + kind));
  };
  const file = async (id: "Open" | "Save" | "mnPrintPreview") =>
  {
    await page.getByRole("menuitem", { name: "File", exact: true }).click();
    await page.locator('[data-command-id="' + id + '"]').click();
  };
  return { sheet, draw, position, click, hover, file, files, edits, measured: () => measured };
}
