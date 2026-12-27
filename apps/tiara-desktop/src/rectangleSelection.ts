import type { AnnotationMeasurement } from "./AnnotationDrawing";
import { annotationBounds, type PartMeasurement } from "./geometry";
import { worldBounds } from "./symbolGeometry";
import type { Bounds, Point, Snapshot } from "./types";

// All coordinates are unsnapped world grid units, including measured text.
export function rectangleSelection(document: Snapshot, from: Point, to: Point,
  parts: ReadonlyMap<number, PartMeasurement>, annotations: ReadonlyMap<number, AnnotationMeasurement>): number[]
{
  const left = Math.min(from.x, to.x), right = Math.max(from.x, to.x);
  const top = Math.min(from.y, to.y), bottom = Math.max(from.y, to.y);
  const contains = (bounds: Bounds) => bounds.left >= left && bounds.right <= right && bounds.top >= top && bounds.bottom <= bottom;
  const symbols = new Map(document.symbols.map((symbol) => [symbol.id, symbol]));
  return [
    ...(document.virtualLabels ?? []).flatMap(({ id, at }) => id != null && at &&
      contains({ left: at.x, right: at.x, top: at.y, bottom: at.y }) ? [id] : []),
    ...document.parts.filter((part) =>
    {
      const cached = parts.get(part.id), symbol = symbols.get(part.id);
      return contains(cached?.part === part && cached.symbol === symbol ? cached.bounds : worldBounds(part, symbol));
    }).map((part) => part.id),
    ...document.wires.filter((wire) => contains({ left: Math.min(wire.from.x, wire.to.x), right: Math.max(wire.from.x, wire.to.x),
      top: Math.min(wire.from.y, wire.to.y), bottom: Math.max(wire.from.y, wire.to.y) })).map((wire) => wire.id),
    ...[...document.shapes, ...document.notes].filter(item => contains(annotationBounds(item, annotations.get(item.id))))
      .map(item => item.id),
    ...(document.pictures ?? []).filter((picture) => contains({ left: picture.x, right: picture.x + picture.width,
      top: picture.y, bottom: picture.y + picture.height })).map((picture) => picture.id),
    ...(document.titleBlocks ?? []).filter((block) => contains({ left: block.x, right: block.x + block.width,
      top: block.y, bottom: block.y + block.height })).map((block) => block.id),
  ].sort((a, b) => a - b);
}
