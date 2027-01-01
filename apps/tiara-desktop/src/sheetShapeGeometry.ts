import type { Bounds, SheetShape } from "./types";
import { sheet_shape_geometry } from "./wasm.ts";

export type DrawingShape = Omit<SheetShape, "id">;

// Paths use SVG pixels, bounds use grid units.
export function sheetShapeGeometry(shape: DrawingShape, grid: number): { path: string; bounds: Bounds } {
  return JSON.parse(sheet_shape_geometry(JSON.stringify(shape), grid));
}
