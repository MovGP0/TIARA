import catalogue from "../../../glyph/symbols/draft.json" with { type: "json" };
import instruments from "../../../glyph/symbols/instruments.json" with { type: "json" };
import type { Bounds, Part } from "./types";

type Symbols = typeof catalogue.symbols;
export type RailKind = { [K in keyof Symbols]: Symbols[K] extends { rail: unknown } ? K : never }[keyof Symbols];
export type Rail = Symbols[RailKind]["rail"];

export const railPalette = (Object.keys(catalogue.symbols) as (keyof Symbols)[])
  .filter((kind): kind is RailKind => "rail" in catalogue.symbols[kind])
  .map(kind => {
    const { name, label, group } = catalogue.symbols[kind].rail;
    return { kind, name, value: label, group };
  });

export const railSuggestions = {
  Power: ["VCC", "VDD", "VSS", "VEE", "+3V3", "+5V", "+12V", "-12V"],
  Ground: ["GND", "AGND", "DGND", "PGND"],
};

interface DraftSymbol
{
  rail?: Rail;
  nativeStock?: boolean;
  instrument?: { name: string; designator: string; summary: string };
  bounds: Bounds;
  pins: { name: string; x: number; y: number }[];
  elements: ({ type: "path"; d: string } | { type: "circle"; cx: number; cy: number; r: number })[];
}

// Authored TIARA geometry, shared with the Rust print adapter.
export const draftSymbols: Readonly<Record<string, DraftSymbol>> = Object.freeze(
  Object.assign(Object.create(null) as Record<string, DraftSymbol>, catalogue.symbols, instruments.symbols,
    catalogue.placements, instruments.placements));

export function paletteViewBox(kind: string): string
{
  const definition = draftSymbols[kind];
  if (!definition?.instrument && !definition?.rail) { return "-44 -44 88 88"; }
  const { left, top, right, bottom } = definition.bounds;
  return `${left - 6} ${top - 6} ${right - left + 12} ${bottom - top + 12}`;
}

export function draftRail(part: Part): Rail | undefined
{
  return part.registry ? undefined : draftDefinition(part)?.rail;
}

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
  if (definition && matchesSavedPins(part, definition)) { return definition; }
  // Older instrument drafts retain their original pin count and offsets.
  if (Object.hasOwn(instruments.legacy, part.kind))
  {
    const variants = instruments.legacy[part.kind as keyof typeof instruments.legacy] as DraftSymbol[];
    const previous = variants.find(symbol => matchesSavedPins(part, symbol));
    if (previous) { return previous; }
  }
  if (Object.hasOwn(instruments.placements, part.kind))
  {
    const legacy = instruments.symbols[part.kind as keyof typeof instruments.placements] as DraftSymbol;
    return matchesSavedPins(part, legacy) ? legacy : undefined;
  }
  if (!Object.hasOwn(catalogue.placements, part.kind)) { return undefined; }
  const inline = catalogue.symbols[part.kind as keyof typeof catalogue.placements] as DraftSymbol;
  return matchesSavedPins(part, inline) ? inline : undefined;
}

function matchesSavedPins(part: Part, definition: DraftSymbol): boolean
{
  return part.pins.length === definition.pins.length
    && definition.pins.every((pin, index) => {
      const saved = definition.instrument ? part.pins[index] : part.pins.find(p => p.name === pin.name);
      return saved?.name === pin.name && saved.offset.x === pin.x && saved.offset.y === pin.y;
    });
}
