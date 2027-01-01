import type { Bounds, Part, PartSymbol, Point } from "./types";
import { draftDefinition } from "./draftSymbols.ts";
import { symbol_extent, symbol_measurement, symbol_orientation, symbol_oriented_bounds } from "./wasm.ts";

export const angles: Record<Part["rotation"], number> = { None: 0, Quarter: 90, Half: 180, ThreeQuarters: 270 };

export function draftLayoutMatches(part: Part): boolean {
  return draftDefinition(part) !== undefined;
}

export function asBounds([left, top, right, bottom]: Float64Array): Bounds {
  return { left, top, right, bottom };
}

function pack(area?: Bounds) {
  return new Float64Array(area ? [area.left, area.top, area.right, area.bottom] : []);
}

function extent(part: Part, symbol: PartSymbol | undefined, world: boolean): Bounds {
  const body = symbol?.bounds ?? draftDefinition(part)?.bounds;
  const pins = new Float64Array(part.pins.length * 2);
  part.pins.forEach(({ offset }, i) => { pins[2 * i] = offset.x; pins[2 * i + 1] = offset.y; });
  return asBounds(symbol_extent(pack(body), !symbol?.bounds, pins, world ? angles[part.rotation] : 0,
    world && part.mirrored, world ? part.at.x : 0, world ? part.at.y : 0));
}

export function localBounds(part: Part, symbol?: PartSymbol) { return extent(part, symbol, false); }
export function worldBounds(part: Part, symbol?: PartSymbol) { return extent(part, symbol, true); }

export function orientPoint(part: Part, point: Point): Point {
  const [x, y] = symbol_orientation(angles[part.rotation], part.mirrored, point.x, point.y);
  return { x, y };
}

export function orientedBounds(part: Part, area: Bounds): Bounds {
  return asBounds(symbol_oriented_bounds(angles[part.rotation], part.mirrored, area.left, area.top, area.right, area.bottom));
}

export function symbolMeasurement(source: Bounds, box: DOMRect, at: Point) {
  const data = symbol_measurement(pack(source), box.x, box.y, box.width, box.height, at.x, at.y);
  return { bounds: asBounds(data), world: asBounds(data.subarray(4)) };
}
