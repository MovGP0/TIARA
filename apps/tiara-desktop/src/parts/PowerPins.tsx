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
  if (!pins?.length) { return null; }
  return <div className="power-pins">
    <strong>Hidden power inputs</strong>
    <ul>{pins.map((p,i) => <li key={i}><span>Pad {p.number}</span><b>{p.name || "Unnamed"}</b></li>)}</ul>
    <small>{pins.every(validSupply) ? "Wire a power symbol with the same value in this circuit. Names are case-sensitive." :
      "Check the supply names in the library before placement."}</small>
  </div>;
}
