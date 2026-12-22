const prefixes = ["q", "r", "y", "z", "a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T", "P", "E", "Z", "Y", "R", "Q"];
const base = prefixes.indexOf("");

/** Keep extra digits for editable controls. A readout needs only six.
 * Round once before selecting the prefix so 999.9999 mV becomes 1 V.
 * Shift the decimal exponent directly, without scaling a subnormal or
 * converting a rounded maximum back into a potentially infinite number. */
export function quantity(value: number, unit: string, precision = 12)
{
  if (!Number.isFinite(value)) { return "—"; }
  const [mantissa, exponent] = value.toExponential(precision - 1).split("e");
  if (!unit)
  {
    // Ratios have no physical unit to prefix.
    return Number(exponent) < -3 || Number(exponent) >= 6 ? Number(mantissa) + "e" + exponent :
      String(Number(mantissa + "e" + exponent));
  }
  const power = Math.floor(Number(exponent) / 3);
  const prefix = prefixes[base + power];
  if (prefix === undefined) { return Number(mantissa) + "e" + exponent + " " + unit; }
  const scaled = Number(mantissa + "e" + (Number(exponent) - 3 * power));
  return scaled + " " + prefix + unit;
}

/** Readings arrive in base SI units. Held samples use the same path. */
export function readingText(value: number, unit: string)
{
  return quantity(value, unit, 6);
}

/** Accept bare SI values, scientific notation, or an optional prefix and unit. */
export function parseQuantity(text: string, unit: string): number | undefined
{
  const parts = /^([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)\s*(\S*)$/.exec(text.trim());
  if (!parts) { return undefined; }
  const suffix = parts[2];
  const prefix = unit && suffix.endsWith(unit) ? suffix.slice(0, -unit.length) : suffix;
  const index = prefixes.indexOf(prefix === "u" || prefix === "μ" ? "µ" : prefix);
  if (index < 0) { return undefined; }
  const value = Number(parts[1]) * 10 ** ((index - base) * 3);
  return Number.isFinite(value) ? Number(value.toPrecision(15)) : undefined;
}
