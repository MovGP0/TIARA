import type { AnnotationMeasurement } from "./AnnotationDrawing";
import { sheetExtents, type PartMeasurement } from "./geometry.ts";
import type { Point, Snapshot } from "./types";
import { sheet_selection } from "./wasm.ts";

export function rectangleSelection(sheet: Snapshot, from: Point, to: Point,
  parts: ReadonlyMap<number, PartMeasurement>, annotations: ReadonlyMap<number, AnnotationMeasurement>): number[] {
  return JSON.parse(sheet_selection(JSON.stringify(sheetExtents(sheet, parts, annotations)), from.x, from.y, to.x, to.y));
}
