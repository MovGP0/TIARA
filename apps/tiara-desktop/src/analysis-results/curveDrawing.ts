import type { SavedFigure } from "../analysis";
import type { DrawingKind, PlotPen } from "./presentation";
import type { PhasorDrawing, VectorPoint } from "./phasorGeometry";

export interface Geometry
{
  points: readonly VectorPoint[];
  pixels: readonly VectorPoint[];
}
export interface DrawingDraft extends Geometry
{
  kind: DrawingKind;
  anchor?: number;
  pen: PlotPen;
}
export type DrawingEdit =
  | { type: "insert"; drawing: DrawingDraft }
  | ({ type: "move"; index: number } & Geometry)
  | { type: "pen"; index: number; pen: PlotPen }
  | { type: "delete"; index: number };

export type LocalDrawing = SavedFigure & { pixels: readonly VectorPoint[] };

export function vertices(drawing: PhasorDrawing): readonly VectorPoint[]
{
  return drawing.kind === "circle" ? [drawing.first, drawing.second] : drawing.points;
}

export function asShape(kind: DrawingKind, pen: PlotPen, points: readonly VectorPoint[]): PhasorDrawing
{
  return kind === "circle" ? { kind, pen, first: points[0], second: points[1] } : { kind, pen, points };
}

export function archiveDrawing(figure: LocalDrawing): DrawingDraft
{
  const { kind, pen, anchor, pixels } = figure;
  return { kind, pen, anchor, pixels, points: vertices(figure) };
}

export function localEdit(items: LocalDrawing[], edit: DrawingEdit): LocalDrawing[]
{
  if (edit.type === "insert")
  {
    const { kind, pen, anchor, pixels, points } = edit.drawing;
    const objectIndex = (items.at(-1)?.objectIndex ?? 0) + 1;
    return [...items, { ...asShape(kind, pen, points), objectIndex, anchor, pixels }];
  }
  if (edit.type === "delete") { return items.filter((_, i) => i !== edit.index); }
  return items.map((item, index) =>
  {
    if (edit.index !== index) { return item; }
    if (edit.type === "pen") { return { ...item, pen: edit.pen }; }
    return { ...asShape(item.kind, item.pen, edit.points), objectIndex: item.objectIndex, anchor: item.anchor, pixels: edit.pixels };
  });
}

// Move in view coordinates before inverting each vertex separately. Adding
// a constant data offset would stretch a drawing on a logarithmic axis.
export function translate(points: readonly VectorPoint[], [dx, dy]: VectorPoint, vertex?: number): VectorPoint[]
{
  return points.map(([x, y], i) => vertex === undefined || vertex === i ? [x + dx, y + dy] : [x, y]);
}

export function geometry(screen: readonly VectorPoint[], anchor: number | undefined,
  dataAt: (x: number, y: number) => VectorPoint, original?: SavedFigure, vertex?: number): Geometry
{
  const before = original && vertices(original);
  const points = screen.map(([x, y], i): VectorPoint =>
  {
    if (before && vertex !== undefined && i !== vertex) { return before[i]; }
    if (anchor !== undefined) { return dataAt(x, y); }
    return [x / 880, y / 400];
  });
  const pixels = screen.map(([x, y]): VectorPoint => [Math.round(x), Math.round(y)]);
  if (points.some(point => point.some(v => !Number.isFinite(v))) ||
    pixels.some(point => point.some(v => !Number.isFinite(v) || v < -2147483648 || v > 2147483647)))
  {
    throw new Error("The drawing is outside the supported axis range.");
  }
  if (anchor === undefined && points.some(point => point.some(v => v < 0 || v > 1)))
  {
    throw new Error("Keep free drawings on the page.");
  }
  return { points, pixels };
}
