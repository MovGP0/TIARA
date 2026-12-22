import type { Bounds, Part, PartSymbol, Point } from "./types";
import { GRID } from "./geometry";
import { draftDefinition } from "./draftSymbols";

export const angles: Record<Part["rotation"], number> = { None: 0, Quarter: 90, Half: 180, ThreeQuarters: 270 };

export function draftLayoutMatches(part: Part): boolean
{
  return draftDefinition(part) !== undefined;
}

export function localBounds(part: Part, symbol?: PartSymbol): Bounds
{
  const draft = draftDefinition(part)?.bounds;
  const body = symbol?.bounds ?? (draft ? { left: draft.left / GRID, top: draft.top / GRID, right: draft.right / GRID, bottom: draft.bottom / GRID } : undefined)
    ?? { left: -3.5, top: -3.5, right: 3.5, bottom: 3.5 };
  return {
    left: Math.min(body.left, ...part.pins.map((pin) => pin.offset.x)),
    top: Math.min(body.top, ...part.pins.map((pin) => pin.offset.y)),
    right: Math.max(body.right, ...part.pins.map((pin) => pin.offset.x)),
    bottom: Math.max(body.bottom, ...part.pins.map((pin) => pin.offset.y)),
  };
}

export function orientPoint(part: Part, point: Point): Point
{
  const x = part.mirrored ? -point.x : point.x;
  const y = point.y;
  switch (part.rotation)
  {
    case "Quarter": return { x: -y, y: x };
    case "Half": return { x: -x, y: -y };
    case "ThreeQuarters": return { x: y, y: -x };
    default: return { x, y };
  }
}

export function orientedBounds(part: Part, bounds: Bounds): Bounds
{
  const corners = [
    { x: bounds.left, y: bounds.top }, { x: bounds.left, y: bounds.bottom },
    { x: bounds.right, y: bounds.top }, { x: bounds.right, y: bounds.bottom },
  ].map((point) => orientPoint(part, point));
  return {
    left: Math.min(...corners.map((point) => point.x)), top: Math.min(...corners.map((point) => point.y)),
    right: Math.max(...corners.map((point) => point.x)), bottom: Math.max(...corners.map((point) => point.y)),
  };
}

export function worldBounds(part: Part, symbol?: PartSymbol): Bounds
{
  const bounds = orientedBounds(part, localBounds(part, symbol));
  return { left: part.at.x + bounds.left, top: part.at.y + bounds.top, right: part.at.x + bounds.right, bottom: part.at.y + bounds.bottom };
}
