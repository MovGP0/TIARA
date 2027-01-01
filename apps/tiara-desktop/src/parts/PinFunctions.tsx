import { Rsx } from "../instruments/Rsx";
import { pinStacks } from "./pinStacks";
import { visible } from "./LibraryDrawing";
import type { Pin, SymbolPart } from "./types";

export type Assignments = [number: string, choice: number][];

// Preview choices on the selected unit only. Placement sends just pad IDs and
// indices so the backend can resolve the electrical data from the library.
export function previewFunctions(symbol: SymbolPart, unit: number, style: number, choices: Map<string, number>): SymbolPart
{
  if (!choices.size) { return symbol; }
  const names = new Map<string,string>();
  const pins = symbol.pins.map(pin =>
  {
    const index = choices.get(pin.number);
    if (!index || pin.hidden || !visible(pin,unit,style)) { return pin; }
    const role = pin.functions?.[index];
    if (!role) { return pin; }
    names.set(pin.position_nm.join(","), role.name);
    return { ...pin, ...role, function:index };
  });
  return { ...symbol, pins:pins.map(pin =>
  {
    if (!pin.hidden || pin.electrical !== "passive" || !visible(pin,unit,style)) { return pin; }
    const name = names.get(pin.position_nm.join(","));
    return name === undefined ? pin : { ...pin, name };
  }) };
}

export function PinFunctions({ pins, disabled, onSelect, focus, onFocusPin }: {
  focus?: string; onFocusPin?: (number?: string) => void;
  pins: Pin[]; disabled?: boolean; onSelect: (pin: Pin, choice: number) => void;
})
{
  const { stacks } = pinStacks(pins);
  const shared = pins.map(pin => (stacks?.get(pin)?.length ?? 0) > 1);
  type PinEvent = { type: "Select"; index: number; choice: number } | { type: "Focus"; index: number | null };
  function send(event: PinEvent)
  {
    if (event.type === "Select") { onSelect(pins[event.index], event.choice); }
    else { onFocusPin?.(event.index === null ? undefined : pins[event.index].number); }
  }
  return <Rsx view="PinFunctions" snapshot={{ pins, shared, disabled, focus, canFocus: !!onFocusPin }} send={send} />;
}
