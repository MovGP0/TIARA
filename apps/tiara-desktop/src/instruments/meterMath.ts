import type { BenchMeter } from "./types";
import type { MultimeterSettings } from "./preferenceTypes";

type Mode = MultimeterSettings["mode"];
export type Operation = "off" | "relative" | "dBm" | "dB" | "statistics" | "limits" | "sensor";
export interface References {
  mode: Mode;
  operation: Operation;
  lower: string;
  upper: string;
  sensor: string;
  zero: string;
  resistance: string;
  level: string;
}

export function resetReferences(mode: Mode): References
{
  return { mode, operation: "off", sensor: "", lower: "", upper: "", zero: "", resistance: "1000", level: "0" };
}

export function voltageMode(mode: Mode)
{
  return mode === "dcVolts" || mode === "acVolts";
}

export function unit(mode: Mode)
{
  if (mode === "diode") { return "V"; }
  if (mode === "capacitance") { return "F"; }
  if (mode === "frequency") { return "Hz"; }
  if (mode === "period") { return "s"; }
  if (mode === "resistance" || mode === "continuity" || mode === "kelvin") { return "Ω"; }
  return voltageMode(mode) ? "V" : "A";
}

type Result = { error: string } | { value: number; unit: string } | undefined;

function numeric(text: string)
{
  return text.trim() === "" ? NaN : Number(text);
}

/** Display conversion only. Reference resistance never becomes a circuit element. */
export function derivedReading(ref: References, raw?: BenchMeter["reading"]): Result
{
  if (ref.operation === "off" || ref.operation === "statistics" || ref.operation === "limits" || ref.operation === "sensor") { return; }
  const sample = raw?.type === "value" && raw.unit === unit(ref.mode) && Number.isFinite(raw.value) ? raw.value : undefined;
  if (ref.operation === "relative")
  {
    const zero = numeric(ref.zero);
    if (!Number.isFinite(zero)) { return { error: "Capture a reading or enter a finite reference." }; }
    if (sample === undefined) { return; }
    const value = sample - zero;
    return Number.isFinite(value) ? { value, unit: unit(ref.mode) } : { error: "Difference exceeds numeric range." };
  }
  if (!voltageMode(ref.mode)) { return; }
  const ohms = numeric(ref.resistance);
  if (!(ohms >= 2 && ohms <= 8000)) { return { error: "Reference resistance must be 2–8000 Ω." }; }
  const level = ref.operation === "dB" ? numeric(ref.level) : 0;
  if (!(level >= -120 && level <= 120)) { return { error: "Reference level must be −120 to +120 dBm." }; }
  if (sample === undefined) { return; }

  // Split the logarithm to avoid overflow or underflow when squaring a finite voltage.
  const power = 20 * Math.log10(Math.abs(sample)) + 10 * Math.log10(1000 / ohms);
  return { value: power - level, unit: ref.operation };
}

export function compareLimits(ref: References, raw?: BenchMeter["reading"])
{
  const low = numeric(ref.lower);
  const high = numeric(ref.upper);
  if (!Number.isFinite(low) || !Number.isFinite(high) || low > high) { return "Invalid"; }
  if (raw?.type !== "value" || raw.unit !== unit(ref.mode) || !Number.isFinite(raw.value)) { return "—"; }
  return raw.value < low ? "Below" : raw.value > high ? "Above" : "Pass";
}
