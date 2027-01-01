import type { Bounds, Part, PartSymbol, Point, Snapshot } from "./types";
import { asBounds, worldBounds } from "./symbolGeometry.ts";
import { sheetShapeGeometry } from "./sheetShapeGeometry.ts";
import type { AnnotationMeasurement } from "./AnnotationDrawing";
import type { PageInfo } from "./page-setup/types";
import { sheet_endpoints, sheet_fit, sheet_fit_page, sheet_fit_window, sheet_scales, sheet_snap, sheet_world, sheet_zoom } from "./wasm.ts";

export interface Camera { x: number; y: number; scale: number; fit?: "pageWidth" | "wholePage" }
export const [GRID, MIN_ZOOM, MAX_ZOOM] = sheet_scales();
export interface PartMeasurement { part: Part; symbol?: PartSymbol; bounds: Bounds }

function camera([x, y, scale]: Float64Array): Camera { return { x, y, scale }; }

export function worldPoint(screen: Point, view: Camera): Point {
  const [x, y] = sheet_world(screen.x, screen.y, view.x, view.y, view.scale);
  return { x, y };
}
export function snap(point: Point): Point {
  const [x, y] = sheet_snap(point.x, point.y);
  return { x, y };
}
export function zoomAt(view: Camera, factor: number, anchor: Point): Camera {
  return camera(sheet_zoom(view.x, view.y, view.scale, factor, anchor.x, anchor.y));
}
export function fitWindow(from: Point, to: Point, width: number, height: number): Camera | null {
  const fitted = sheet_fit_window(from.x, from.y, to.x, to.y, width, height);
  return fitted ? camera(fitted) : null;
}
export function fitPageWidth(page: PageInfo, width: number): Camera {
  return { ...camera(sheet_fit_page(page.widthUnits, page.heightUnits, width, undefined)), fit: "pageWidth" };
}
export function fitWholePage(page: PageInfo, width: number, height: number): Camera {
  return { ...camera(sheet_fit_page(page.widthUnits, page.heightUnits, width, height)), fit: "wholePage" };
}

export function annotationBounds(item: AnnotationMeasurement["source"], cached?: AnnotationMeasurement): Bounds {
  if ("from" in item && item.kind.startsWith("Arrow")) return sheetShapeGeometry(item, GRID).bounds;
  if (cached?.source === item) return cached.bounds;
  const [a, b] = "from" in item ? [item.from, item.to] : [item.at, item.marker?.reference ?? item.at];
  return asBounds(sheet_endpoints(a.x, a.y, b.x, b.y));
}

// Measurements refer to a particular render. Reuse them only for the same source objects.
// Pass geometry alone so picture buffers and native symbol libraries stay in the browser.
export function sheetExtents(sheet: Snapshot, measured?: ReadonlyMap<number, PartMeasurement>, annotations?: ReadonlyMap<number, AnnotationMeasurement>) {
  const symbols = new Map(sheet.symbols.map(symbol => [symbol.id, symbol]));
  const panel = ({ id, x, y, width, height }: BoundsPanel) => ({ id, x, y, width, height });
  return {
    labels: (sheet.virtualLabels ?? []).flatMap(({ id, at }) => at ? [[id, at]] : []),
    parts: sheet.parts.map(part => {
      const cached = measured?.get(part.id), symbol = symbols.get(part.id);
      return [part.id, cached?.part === part && cached.symbol === symbol ? cached.bounds : worldBounds(part, symbol)];
    }),
    wires: sheet.wires.map(({ id, from, to }) => [id, from, to]),
    annotations: [...sheet.shapes, ...sheet.notes].map(item => [item.id, annotationBounds(item, annotations?.get(item.id))]),
    pictures: (sheet.pictures ?? []).map(panel),
    blocks: (sheet.titleBlocks ?? []).map(panel),
  };
}
type BoundsPanel = { id: number; x: number; y: number; width: number; height: number };

export function fitCamera(sheet: Snapshot, width: number, height: number, measured?: ReadonlyMap<number, PartMeasurement>, annotations?: ReadonlyMap<number, AnnotationMeasurement>): Camera {
  return camera(sheet_fit(JSON.stringify(sheetExtents(sheet, measured, annotations)), width, height));
}
