import { schematicPins, visible } from "./LibraryDrawing";
import { implicitPins, validSupply } from "./PowerPins";
import { pinStacks } from "./pinStacks";
import type { Detail, PackageBonds, SavedLibrary, SymbolPart } from "./types";

export function readOnlyFormat(library?: SavedLibrary)
{
  switch (library?.format)
  {
    case "ddb": return "TINA DDB";
    case "tld": return "TINA TLD";
    case "schlib": return "Altium SchLib";
    case "intlib": return "Altium IntLib";
    default: return undefined;
  }
}

export function libraryLabel(library: SavedLibrary)
{
  const format = readOnlyFormat(library);
  return format ? `${library.name} (${format})` : library.name;
}

// An omitted choice keeps the library field, even when its link cannot be resolved.
export type FootprintChoice = { kind: "unassigned" } | { kind: "selected"; id: number; library: string; name: string };
export type SymbolSelection = { id: number; unit: number; style: number; footprint?: FootprintChoice };

// An empty list groups units physically without connecting any of their pads.
// Only offer it for units validated by the library service.
export function packageBonds(detail: Detail | undefined, unit: number): PackageBonds | undefined
{
  if (detail?.asset.kind !== "symbol") { return undefined; }
  const bonds = detail.asset.data.package_bonds;
  if (bonds?.length) { return bonds.some(group => group.some(([owner]) => owner === unit)) ? bonds : undefined; }
  return detail.disjointUnits?.includes(unit) ? [] : undefined;
}

// Unit zero is shared artwork or pins. It only represents unit one on its
// own when there are no numbered units.
export function symbolUnits(symbol: SymbolPart)
{
  const units = new Set<number>();
  for (const pin of symbol.pins) { if (pin.unit) { units.add(pin.unit); } }
  for (const graphic of symbol.artwork.graphics) { if (graphic.unit) { units.add(graphic.unit); } }
  return units.size ? [...units].sort((a,b) => a-b) : [1];
}

export function unitStyles(symbol: SymbolPart, unit: number)
{
  const styles = new Set<number>();
  for (const pin of symbol.pins) { if (pin.unit === unit) { styles.add(pin.style); } }
  for (const graphic of symbol.artwork.graphics) { if (graphic.unit === unit) { styles.add(graphic.style); } }
  return symbol.body_styles.map((_,i) => i+1).filter(id => !styles.size || styles.has(0) || styles.has(id));
}

export const mechanicalHint = "This mechanical part has no electrical pins and is excluded from simulation.";

// Match configured_placement and is_mechanical. A filtered pin list can be
// empty on an electrical symbol, so check the entire source symbol first.
function isMechanical(symbol: SymbolPart, unit: number, style: number)
{
  if (symbol.pins.some(p => !p.unit || p.unit === unit || p.hidden || p.electrical !== "passive") ||
      symbol.power || symbol.bonds?.length || symbol.package_bonds?.length ||
      !symbol.include_in_bom || !symbol.on_board || !symbol.exclude_from_sim ||
      !unit || !symbol.body_styles[style-1]?.trim()) { return false; }
  const graphics = symbol.artwork.graphics;
  const owner = unit === 1 && !symbol.pins.length && graphics.every(g => !g.unit) ? 0 : unit;
  return graphics.some(g => g.unit === owner && visible(g, unit, style));
}

export function symbolPlacement(symbol: SymbolPart | undefined, unit: number, style: number)
{
  const pins = symbol ? schematicPins(symbol,unit,style) : [];
  const { stacks, error:stackError } = pinStacks(pins);
  const supplies = symbol ? implicitPins(symbol,unit,style) : [];
  const pads = [...pins,...supplies];
  const validPower = !symbol?.power || (pins.length === 1 && !pins[0].functions?.length && ["power_in","power_out"].includes(pins[0].electrical));
  const mechanical = !!symbol && isMechanical(symbol, unit, style);
  const supported = mechanical || validPower && supplies.every(validSupply) && stacks !== null && pins.length > 0 && pads.length <= 512 &&
    pads.every(p => p.number.trim()) && new Set(pads.map(p => p.number)).size === pads.length;
  return { pins, stacks, stackError, supplies, validPower, mechanical, supported };
}
