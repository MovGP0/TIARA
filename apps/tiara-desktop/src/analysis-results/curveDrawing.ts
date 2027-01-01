import { archive_drawing, drawing_geometry, drawing_shape, drawing_vertices, edit_drawing, translate_drawing } from "../wasm.ts";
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

export function vertices(drawing: PhasorDrawing): readonly VectorPoint[] {
  return drawing_vertices(drawing);
}

export function asShape(kind: DrawingKind, pen: PlotPen, points: readonly VectorPoint[]): PhasorDrawing {
  return drawing_shape(kind, pen, points as VectorPoint[]);
}

export function archiveDrawing(figure: LocalDrawing): DrawingDraft {
  return archive_drawing(figure);
}

export function localEdit(items: LocalDrawing[], edit: DrawingEdit): LocalDrawing[] {
  const index = edit.type === "insert" ? undefined : edit.index;
  return edit_drawing(items, JSON.stringify({ type: edit.type, index }), edit.type === "insert" ? edit.drawing : edit);
}

export function translate(points: readonly VectorPoint[], [dx, dy]: VectorPoint, vertex?: number): VectorPoint[] {
  return translate_drawing(points as VectorPoint[], dx, dy, vertex);
}

export function geometry(screen: readonly VectorPoint[], anchor: number | undefined,
  dataAt: (x: number, y: number) => VectorPoint, original?: SavedFigure, vertex?: number): Geometry {
  const before = original && vertices(original);
  return drawing_geometry(screen as VectorPoint[], anchor !== undefined, dataAt, before as VectorPoint[] | undefined, vertex);
}
