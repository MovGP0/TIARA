import catalogue from "../../../glyph/symbols/draft.json" with { type: "json" };
import type { Bounds, Part } from "./types";

interface DraftSymbol
{
  nativeStock?: boolean;
  bounds: Bounds;
  pins: { name: string; x: number; y: number }[];
  elements: ({ type: "path"; d: string } | { type: "circle"; cx: number; cy: number; r: number })[];
}

// Authored TIARA geometry, shared with the Rust print adapter.
export const draftSymbols: Readonly<Record<string, DraftSymbol>> = Object.freeze(
  Object.assign(Object.create(null) as Record<string, DraftSymbol>, catalogue.symbols));

export function draftPlacementReason(kind: string, native: boolean): string | undefined
{
  const definition = draftSymbols[kind];
  return native && definition && definition.nativeStock !== true
    ? `Native TSC placement is not supported for ${kind}.` : undefined;
}

export function draftDefinition(part: Part): DraftSymbol | undefined
{
  if (part.catalogue) { return undefined; }
  const definition = draftSymbols[part.kind];
  return definition && part.pins.length === definition.pins.length
    && definition.pins.every((pin) => part.pins.some((saved) => saved.name === pin.name && saved.offset.x === pin.x && saved.offset.y === pin.y))
    ? definition : undefined;
}
