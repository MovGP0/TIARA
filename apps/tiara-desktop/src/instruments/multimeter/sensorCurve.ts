import type { MultimeterSettings } from "../preferenceTypes";

export interface SensorCurve {
  name: string;
  unit: string;
  pairs: { input: string; quantity: string }[];
}

export function newCurve(): SensorCurve
{
  return { name: "", unit: "", pairs: [{ input: "", quantity: "" }, { input: "", quantity: "" }] };
}

export function curveError(curve: SensorCurve)
{
  if (typeof curve.name !== "string" || !curve.name.trim() || curve.name.length > 48) { return "Enter a sensor name."; }
  if (typeof curve.unit !== "string" || !curve.unit.trim() || [...curve.unit.trim()].length > 2)
  {
    return "Enter a one- or two-character output unit.";
  }
  if (!Array.isArray(curve.pairs) || curve.pairs.length < 2) { return "Enter at least two calibration pairs."; }
  let previous = -Infinity;
  for (const pair of curve.pairs)
  {
    if (!pair || [pair.input, pair.quantity].some(v => typeof v !== "string" || !v.trim() || !Number.isFinite(Number(v))))
    {
      return "Enter finite numbers in both columns.";
    }
    const input = Number(pair.input);
    if (input <= previous) { return "Measured inputs must increase without duplicates."; }
    previous = input;
  }
}

/** Linear interpolation within the calibration domain. Never extrapolate. */
export function sensorValue(curve: SensorCurve, raw: number)
{
  if (!Number.isFinite(raw) || curveError(curve)) { return; }
  for (const [i, endpoint] of curve.pairs.entries())
  {
    const right = Number(endpoint.input);
    if (raw === right) { return Number(endpoint.quantity); }
    if (raw < right)
    {
      if (!i) { return; }
      const start = curve.pairs[i - 1];
      const left = Number(start.input);
      const span = right - left;
      const t = Number.isFinite(span) ? (raw - left) / span :
        (raw / 2 - left / 2) / (right / 2 - left / 2);
      return (1 - t) * Number(start.quantity) + t * Number(endpoint.quantity);
    }
  }
}

/** Calibration is local to the same instrument slot as the measurement preferences.
 * Read again before writing so saving one curve cannot erase a newly added sibling. */
export class SensorLibrary
{
  private readonly key: string;

  constructor(slot: number, mode: MultimeterSettings["mode"])
  {
    this.key = "tiara.bench.sensor.v1." + slot + "." + mode;
  }

  load(): SensorCurve[]
  {
    const profiles: unknown = JSON.parse(localStorage.getItem(this.key) ?? "[]");
    if (!Array.isArray(profiles) || profiles.some(p => !p || curveError(p)))
    {
      throw new Error("Unrecognized sensor data.");
    }
    return profiles;
  }

  save(curve: SensorCurve, editing: string)
  {
    const invalid = curveError(curve);
    if (invalid) { throw new Error(invalid); }
    const profiles = this.load();
    const name = curve.name.trim();
    if (profiles.some(item => item.name === name && item.name !== editing))
    {
      throw new Error("Choose a different name or recall that sensor to edit it.");
    }
    const entry = { ...curve, name, unit: curve.unit.trim() };
    const index = profiles.findIndex(item => item.name === editing);
    if (index < 0) { profiles.push(entry); }
    else { profiles[index] = entry; }
    localStorage.setItem(this.key, JSON.stringify(profiles));
    return profiles;
  }
}
