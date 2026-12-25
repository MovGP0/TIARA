import { useState } from "react";
import { parseQuantity, quantity, readingText } from "../controls/units";
import type { Signal } from "./measurements";

export function formatted(value: number | undefined, unit: string)
{
  if (value === undefined || !Number.isFinite(value)) { return "—"; }
  if (unit === "°" || unit === "%") { return quantity(value, "", 6) + unit; }
  return readingText(value, unit);
}

export const name = (i: number) => i < 4 ? "CH" + (i + 1) : "Math" + (i - 3);

export function Source({ label, value, set, traces }: {
  label: string; value: number; set: (value: number) => void; traces?: (Signal | undefined)[];
})
{
  return <label>{label}<select value={value} onChange={event => set(Number(event.target.value))}>
    {Array.from({ length: traces ? 8 : 4 }, (_, i) =>
      <option key={i} value={i} disabled={i >= 4 && !traces?.[i]}>{name(i)}</option>)}
  </select></label>;
}

export function Entry({ label, value, unit = "", set, accept }: {
  label: string; value: number; unit?: string; set: (value: number) => void; accept?: (value: number) => boolean;
})
{
  const [draft, edit] = useState<string>();
  const [invalid, warn] = useState(false);
  const suffix = unit === "%" ? "" : unit;
  function commit()
  {
    if (draft === undefined) { return; }
    const next = parseQuantity(draft, suffix);
    if (next === undefined || (accept && !accept(next))) { warn(true); return; }
    edit(undefined);
    warn(false);
    if (next !== value) { set(next); }
  }
  return <label>{label}{unit === "%" && " (%)"}
    <input value={draft ?? quantity(value, suffix)} aria-invalid={invalid} onBlur={commit}
      onFocus={event => event.target.select()} onChange={event => { edit(event.target.value); warn(false); }}
      onKeyDown={event =>
      {
        if (event.key === "Escape") { edit(undefined); warn(false); }
        else if (event.key === "Enter") { commit(); }
        else { return; }
        event.preventDefault();
        event.stopPropagation();
      }} />
    {invalid && <small role="alert">Invalid value. Esc restores it.</small>}
  </label>;
}
