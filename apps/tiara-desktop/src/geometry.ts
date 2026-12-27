import type { Bounds, Part, PartSymbol, Point, Snapshot } from "./types";
import { worldBounds } from "./symbolGeometry";
import { sheetShapeGeometry } from "./sheetShapeGeometry";
import type { AnnotationMeasurement } from "./AnnotationDrawing";
import type { PageInfo } from "./page-setup/types";

export interface Camera { x: number; y: number; scale: number; fit?: "pageWidth" | "wholePage" }
export const GRID = 12;
export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 4;
export interface PartMeasurement { part: Part; symbol?: PartSymbol; bounds: Bounds }

export function worldPoint(screen: Point, camera: Camera): Point
{
  return { x: (screen.x - camera.x) / camera.scale / GRID, y: (screen.y - camera.y) / camera.scale / GRID };
}
export function snap(point: Point): Point
{
  return { x: Math.round(point.x), y: Math.round(point.y) };
}
export function zoomAt(camera: Camera, factor: number, anchor: Point): Camera
{
  const scale = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, camera.scale * factor));
  const ratio = scale / camera.scale;
  return { x: anchor.x - (anchor.x - camera.x) * ratio, y: anchor.y - (anchor.y - camera.y) * ratio, scale };
}
// main schematic_editor/viewport.rs::fit_zoom_window uses continuous fitting
// with a 12-pixel margin, independently of the percentage zoom ladder.
export function fitWindow(from: Point, to: Point, width: number, height: number): Camera | null
{
  const across = Math.abs(to.x - from.x) * GRID;
  const down = Math.abs(to.y - from.y) * GRID;
  if (across === 0 || down === 0) { return null; }
  const scale = Math.max(0.000001, Math.min(Math.max(1, width - 24) / across, Math.max(1, height - 24) / down));
  return { x: width / 2 - (from.x + to.x) * GRID / 2 * scale,
    y: height / 2 - (from.y + to.y) * GRID / 2 * scale, scale };
}
export function fitPageWidth(page: PageInfo, width: number): Camera
{
  return fitPage(page, width, 0, true);
}
export function fitWholePage(page: PageInfo, width: number, height: number): Camera
{
  return fitPage(page, width, height, false);
}
function fitPage(page: PageInfo, width: number, height: number, widthOnly: boolean): Camera
{
  const across = Math.max(1, width - 24) / page.widthUnits;
  const down = Math.max(1, height - 24) / page.heightUnits;
  const scale = Math.max(0.000001, widthOnly ? across : Math.min(across, down));
  return { x: width / 2 - page.widthUnits / 2 * scale,
    y: widthOnly ? 12 : height / 2 - page.heightUnits / 2 * scale, scale, fit: widthOnly ? "pageWidth" : "wholePage" };
}
export function annotationBounds(item: AnnotationMeasurement["source"], cached?: AnnotationMeasurement): Bounds
{
  // Arrowheads and circular shafts can extend beyond both anchors.
  if ("from" in item && item.kind.startsWith("Arrow")) { return sheetShapeGeometry(item, GRID).bounds; }
  if (cached?.source === item) { return cached.bounds; }
  const [a, b] = "from" in item ? [item.from, item.to] : [item.at, item.marker?.reference ?? item.at];
  return { left: Math.min(a.x, b.x), right: Math.max(a.x, b.x), top: Math.min(a.y, b.y), bottom: Math.max(a.y, b.y) };
}

export function fitCamera(document: Snapshot, width: number, height: number, measured?: ReadonlyMap<number, PartMeasurement>, annotations?: ReadonlyMap<number, AnnotationMeasurement>): Camera
{
  const symbols = new Map(document.symbols.map((symbol) => [symbol.id, symbol]));
  const points = [...document.parts.flatMap((part) =>
  {
    const cached = measured?.get(part.id);
    const bounds = cached?.part === part && cached.symbol === symbols.get(part.id)
      ? cached.bounds : worldBounds(part, symbols.get(part.id));
    return [{ x: bounds.left, y: bounds.top }, { x: bounds.right, y: bounds.bottom }];
  }), ...document.wires.flatMap((wire) => [wire.from, wire.to]),
    ...(document.virtualLabels ?? []).flatMap(({ at }) => at ? [at] : []),
  ...(document.pictures ?? []).flatMap((picture) => [
    { x: picture.x, y: picture.y },
    { x: picture.x + picture.width, y: picture.y + picture.height },
  ]),
  ...(document.titleBlocks ?? []).flatMap((block) => [
    { x: block.x, y: block.y },
    { x: block.x + block.width, y: block.y + block.height },
  ]),
  ...[...document.shapes, ...document.notes].flatMap((item) =>
  {
    const bounds = annotationBounds(item, annotations?.get(item.id));
    return [{ x: bounds.left, y: bounds.top }, { x: bounds.right, y: bounds.bottom }];
  })];
  if (!points.length)
  {
    return { x: 48, y: 48, scale: 1 };
  }
  const minX = Math.min(...points.map((point) => point.x)) - 6;
  const minY = Math.min(...points.map((point) => point.y)) - 6;
  const maxX = Math.max(...points.map((point) => point.x)) + 6;
  const maxY = Math.max(...points.map((point) => point.y)) + 6;
  const scale = Math.min(2, Math.max(MIN_ZOOM, Math.min(width / ((maxX - minX) * GRID), height / ((maxY - minY) * GRID))));
  return { x: width / 2 - (minX + maxX) * GRID / 2 * scale, y: height / 2 - (minY + maxY) * GRID / 2 * scale, scale };
}
