import { useState } from "react";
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
  const [query,setQuery] = useState("");
  const configurable = pins.filter(pin => !pin.hidden && pin.functions?.length);
  if (!configurable.length) { return null; }
  const { stacks } = pinStacks(pins);
  const search = query.trim().toLowerCase();
  const matches = configurable.filter(p => !search || p.number.toLowerCase().includes(search) ||
    p.functions?.some(f => f.name.toLowerCase().includes(search)));
  return <fieldset className="pin-functions" disabled={disabled}>
    <legend>Pin functions ({configurable.length})</legend>
    {configurable.length > 6 && <input type="search" aria-label="Filter pin functions"
      placeholder="Find a pin or function" value={query} onChange={event => setQuery(event.target.value)} />}
    <div>
      {!matches.length && <small>No matching pin functions</small>}
      {matches.map((pin,i) =>
      {
        const shared = (stacks?.get(pin)?.length ?? 0) > 1;
        const active = pin.number === focus;
        return <div key={i} className="pin-choice">
          {onFocusPin ? <button type="button" aria-pressed={active} aria-label={`Zoom to pin ${pin.number}`}
            title={active ? "Show whole symbol" : `Zoom to pin ${pin.number}`}
            onClick={() => onFocusPin(active ? undefined : pin.number)}>{pin.number}</button> : <span>{pin.number}</span>}
          <select aria-label={`Pin ${pin.number} function`} value={pin.function ?? 0}
            onChange={event => onSelect(pin,Number(event.target.value))}>
            {pin.functions?.map((role,index) =>
              <option key={index} value={index} disabled={shared && (role.electrical === "no_connect" || !role.name.trim() || role.name === "~")}>
                {role.name || "Unnamed"} · {role.electrical} · {role.shape}{index === 0 && " (default)"}
              </option>)}
          </select>
        </div>;
      })}
    </div>
  </fieldset>;
}
