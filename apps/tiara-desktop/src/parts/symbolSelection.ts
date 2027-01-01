import {
  symbol_has_bonds, symbol_library_label, symbol_placement, symbol_read_only_format, symbol_unit_styles, symbol_units,
} from "../wasm.ts";
import { schematicPins } from "./LibraryDrawing";
import { implicitPins, validSupply } from "./PowerPins";
import { pinStacks } from "./pinStacks";
import type { Detail, PackageBonds, SavedLibrary, SymbolPart } from "./types";

export const readOnlyFormat = (library?: SavedLibrary) => symbol_read_only_format(library?.format ?? "");
export const libraryLabel = (library: SavedLibrary) => symbol_library_label(library.name,library.format ?? "");

// An omitted choice keeps the library field, even when its link cannot be resolved.
export type FootprintChoice = { kind: "unassigned" } | { kind: "selected"; id: number; library: string; name: string };
export type SymbolSelection = { id: number; unit: number; style: number; footprint?: FootprintChoice };

// An empty list groups units physically without connecting any of their pads.
// Only offer it for units validated by the library service.
export function packageBonds(detail: Detail | undefined, unit: number): PackageBonds | undefined
{
  if (detail?.asset.kind !== "symbol") { return undefined; }
  const bonds = detail.asset.data.package_bonds;
  const query = JSON.stringify({ bonds, disjoint: detail.disjointUnits });
  return symbol_has_bonds(query,unit) ? bonds ?? [] : undefined;
}

export const symbolUnits = (symbol: SymbolPart) => Array.from(symbol_units(JSON.stringify(symbol)));
export const unitStyles = (symbol: SymbolPart, unit: number) => Array.from(symbol_unit_styles(JSON.stringify(symbol),unit));

export const mechanicalHint = "This mechanical part has no electrical pins and is excluded from simulation.";

export function symbolPlacement(symbol: SymbolPart | undefined, unit: number, style: number)
{
  const pins = symbol ? schematicPins(symbol,unit,style) : [];
  const { stacks, error:stackError } = pinStacks(pins);
  const supplies = symbol ? implicitPins(symbol,unit,style) : [];
  const query = JSON.stringify({ symbol, pins, supplies, stacked: stacks !== null, valid_supplies: supplies.every(validSupply) });
  const result: { validPower: boolean; mechanical: boolean; supported: boolean } = JSON.parse(symbol_placement(query,unit,style));
  return { pins, stacks, stackError, supplies, ...result };
}
