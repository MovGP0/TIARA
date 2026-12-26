import { useState } from "react";
import { parseQuantity, quantity } from "./controls/units";
import type { LoadSettings } from "./powerTypes";

export function rangeFor({ mode, range }: LoadSettings)
{
  const low = range === "low";
  switch (mode)
  {
    case "cc": return { min: 0, max: low ? 4 : 40, unit: "A", labels: ["0–4 A", "0–40 A"] };
    case "cv": return { min: 0, max: low ? 15 : 150, unit: "V", labels: ["0–15 V", "0–150 V"] };
    case "cr": return { min: range === "high" ? 2 : 0.08, max: low ? 15 : 15000, unit: "Ω", labels: ["0.08–15 Ω", "2 Ω–15 kΩ"] };
    case "cp": return { min: 0, max: 200, unit: "W", labels: [] };
  }
}

export function LoadField({ label, value, min, max, unit = "", change, compact }: {
  label: string; value: number; min: number; max: number; unit?: string;
  change: (next: number) => void; compact?: boolean;
})
{
  const [draft, setDraft] = useState<string | null>(null);
  const number = draft === null ? value : parseQuantity(draft, unit);
  const valid = number !== undefined && number >= min && number <= max && (unit !== "" || Number.isInteger(number));
  const display = (n: number) => unit === "mAh" ? Number(n.toPrecision(12)) + " mAh" : quantity(n, unit);
  function commit()
  {
    if (!valid || draft === null) { return; }
    setDraft(null);
    if (number !== value) { change(number); }
  }
  return <label>
    <span className={compact ? "vi-sr" : undefined}>{label}</span>
    <input type="text" spellCheck={false} aria-invalid={!valid} aria-label={label} value={draft ?? display(value)}
      onChange={event => setDraft(event.target.value)} onFocus={event => event.target.select()} onBlur={commit}
      onKeyDown={event =>
      {
        if (event.key === "Escape") { setDraft(null); }
        else if (event.key === "Enter") { commit(); }
        else { return; }
        event.preventDefault();
        event.stopPropagation();
      }} />
    {!valid && <small role="alert">Enter {display(min)} to {display(max)}{unit ? "" : " (integer)"}.</small>}
  </label>;
}
