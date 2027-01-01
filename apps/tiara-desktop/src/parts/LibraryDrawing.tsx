import { Rsx } from "../instruments/Rsx";
import { pinStacks } from "./pinStacks";
import type { Artwork, Pin, SymbolPart } from "./types";

export const drawingUnitNm = 100000;

export function visible(item: { unit: number; style: number }, unit: number, style: number)
{
  return (!item.unit || item.unit === unit) && (!item.style || item.style === style);
}

export function schematicPins(symbol: SymbolPart, unit: number, style: number)
{
  const pads = symbol.pins.filter(p => visible(p,unit,style)
    && !(p.hidden && (p.electrical === "no_connect" || (p.electrical === "free" && !p.functions?.length))));
  if (symbol.power && pads.length === 1) { return [{ ...pads[0], hidden:false }]; }
  return pads.filter(p => !p.hidden || p.electrical !== "power_in");
}

function drawing(pins: Pin[], artwork: Artwork)
{
  const { stacks } = pinStacks(pins);
  const indices = new Map(pins.map((pin, index) => [pin, index]));
  const groups = stacks && Array.from(stacks.values(), group => group.map(pin => indices.get(pin)!));
  return { pins, artwork, groups };
}

export function LibraryDrawing({ pins, artwork }: { pins: Pin[]; artwork: Artwork })
{
  return <Rsx svg view="LibraryDrawing" snapshot={drawing(pins, artwork)} />;
}

export function SymbolPreview({ symbol, unit, style, iecReference, focus, reset }: {
  symbol: SymbolPart; unit: number; style: number; iecReference?: string; focus?: string; reset?: () => void;
})
{
  const pins = schematicPins(symbol, unit, style);
  const graphics = symbol.artwork.graphics.filter(g => visible(g, unit, style));
  return <Rsx view="SymbolPreview" send={() => reset?.()} snapshot={{
    ...drawing(pins, { ...symbol.artwork, graphics }), focus, iecReference, power: !!symbol.power,
    reference: symbol.fields.find(f => f.name === "Reference")?.value, style: symbol.body_styles[style - 1],
  }} />;
}
