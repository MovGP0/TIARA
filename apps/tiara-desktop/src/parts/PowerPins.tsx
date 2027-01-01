import { Rsx } from "../instruments/Rsx";
import { visible } from "./LibraryDrawing";
import type { Pin, SymbolPart } from "./types";

export function implicitPins(symbol: SymbolPart, unit: number, style: number)
{
  return symbol.power ? [] : symbol.pins.filter(p => visible(p,unit,style) && p.hidden && p.electrical === "power_in");
}

// Mirror tiara-parts' validation. Never treat a generic package pad as a supply rail.
export function validSupply(pin: Pin)
{
  const name = pin.name;
  return !pin.functions?.length && !pin.show_stack_numbers && name === name.trim() && new TextEncoder().encode(name).length <= 128 &&
    !/[\u0000-\u001f\u007f-\u009f]/.test(name) && !name.includes("${") && !["","~","NC","N/C","MECH","EP"].includes(name.toUpperCase());
}

export function PowerPins({ pins }: { pins?: Pin[] })
{
  return <Rsx view="PowerPins" snapshot={{ pins, valid: pins?.every(validSupply) ?? true }} />;
}
