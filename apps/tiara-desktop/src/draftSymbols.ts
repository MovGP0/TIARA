import { DraftCatalogue } from "./wasm.ts";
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

// Current placement takes precedence over earlier instruments and inline glyphs.
const variants: Record<string, DraftSymbol[]> = Object.create(null);
for (const [kind, definition] of Object.entries(draftSymbols)) {
  const items = [definition];
  if (Object.hasOwn(instruments.legacy, kind)) {
    items.push(...instruments.legacy[kind as keyof typeof instruments.legacy] as DraftSymbol[]);
  }
  if (Object.hasOwn(instruments.placements, kind)) {
    items.push(instruments.symbols[kind as keyof typeof instruments.placements] as DraftSymbol);
  } else if (Object.hasOwn(catalogue.placements, kind)) {
    items.push(catalogue.symbols[kind as keyof typeof catalogue.placements] as DraftSymbol);
  }
  variants[kind] = items;
}
const symbols = new DraftCatalogue(JSON.stringify(variants));

export function paletteViewBox(kind: string): string
{
  return symbols.view_box(kind);
}

export function draftRail(part: Part): Rail | undefined
{
  return part.registry ? undefined : draftDefinition(part)?.rail;
}

export function draftPlacementReason(kind: string, native: boolean): string | undefined
{
  return symbols.placement_reason(kind, native);
}

export function draftDefinition(part: Part): DraftSymbol | undefined
{
  if (part.catalogue) return;
  const index = symbols.definition(part.kind, JSON.stringify(part.pins));
  return index === undefined ? undefined : variants[part.kind][index];
}
