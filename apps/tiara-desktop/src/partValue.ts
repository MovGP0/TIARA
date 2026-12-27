import type { Part } from "./types";

const units = new Map([["R", "Ω"], ["Speaker", "Ω"], ["C", "F"], ["L", "H"], ["V", "V"], ["I", "A"]]);
const prefixes = new Map([["meg", "M"], ["u", "µ"], ["μ", "µ"], ["K", "k"], ["g", "G"], ["t", "T"]]);

/** Only annotate a bare quantity. An existing unit, expression, waveform or model name is already display text. */
function quantity(part: Pick<Part, "kind" | "value">, showUnits: boolean): string
{
  const { kind, value } = part;
  const unit = showUnits && units.get(kind);
  if (!unit) { return value; }
  const match = /^([+-]?(?:\d+(?:[.,]\d*)?|[.,]\d+)(?:[eE][+-]?\d+)?)\s*([fnpµμumMkKgGtT]|[Mm][Ee][Gg])?$/.exec(value.trim());
  if (!match) { return value; }
  const prefix = match[2] ?? "";
  const symbol = prefixes.get(prefix.length > 1 ? prefix.toLowerCase() : prefix) ?? prefix;
  return match[1] + " " + symbol + unit;
}

/** The host supplies symmetric limits in percent, independently of nominal units. */
export function displayedPartValue(part: Pick<Part, "kind" | "value">, showUnits = false, tolerancePercent?: number): string
{
  const text = quantity(part, showUnits);
  return text.trim() && tolerancePercent !== undefined && Number.isFinite(tolerancePercent) && tolerancePercent > 0
    ? `${text} ±${tolerancePercent}%`
    : text;
}
