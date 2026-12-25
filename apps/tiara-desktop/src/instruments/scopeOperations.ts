import { filtered, filters, type PeakSettings, type WindowName } from "./scopeSpectrum.ts";

export const binary = ["A + B", "A − B", "A × B", "A ÷ B", "AND", "OR", "XOR"] as const;
export const logic = ["AND", "OR", "XOR", "NOT"] as const;
export const operations = ["Copy", ...binary, "NOT", "Absolute", "√A", "ln", "log10", "exp", "10^A",
  "AX + B", "Integral", "Derivative", ...filters, "FFT"] as const;
export type Operation = typeof operations[number];
export interface OperationSettings
{
  operation: Operation;
  other: number;
  a: number;
  b: number;
  low: number;
  high: number;
  integralOffset: number;
  smoothing: number;
  thresholdA: number;
  thresholdB: number;
  peaks: PeakSettings;
  window: WindowName;
  log: boolean;
  start: number;
  stop: number;
}

export function defaults(): OperationSettings
{
  return { operation: "Copy", other: 1, a: 1, b: 0, low: 1000, high: 10000, integralOffset: 0,
    smoothing: 1, peaks: { count: 0, threshold: 0, excursion: 0, order: "amplitude" }, thresholdA: 0, thresholdB: 0, window: "Hanning", log: false, start: 0, stop: 0 };
}

type Signal = { values: number[]; unit: string };
export function calculate(config: OperationSettings, input: Signal, second: Signal | undefined, dt: number)
{
  const { operation: op, low, high, smoothing } = config;
  const { values, unit } = input;
  const other = second?.unit ?? "";
  const filter = filters.find(f => f === op);
  if (filter) { return { values: filtered(values, dt, filter, low, high), unit }; }
  if ((op === "A + B" || op === "A − B") && unit !== other) { throw Error("Input units must match"); }
  if (op === "Derivative" && (!Number.isInteger(smoothing) || smoothing < 1 || smoothing >= values.length))
  {
    throw Error("Choose a positive sample radius shorter than the record");
  }
  const units: Partial<Record<Operation, string>> = {
    "A × B": unit === other ? "(" + unit + ")²" : unit + "·" + other,
    "A ÷ B": unit === other ? "1" : unit + "/(" + other + ")",
    Integral: unit + "·s", Derivative: unit + "/s", "√A": "√(" + unit + ")",
    ln: "1", log10: "1", exp: "1", "10^A": "1", AND: "logic", OR: "logic", XOR: "logic", NOT: "logic",
  };
  let integral = config.integralOffset;
  const output = values.map((v, i) =>
  {
    const w = second?.values[i] ?? 0;
    if (!Number.isFinite(v) || !Number.isFinite(w)) { return NaN; }
    const a = v > config.thresholdA, b = w > config.thresholdB;
    switch (op)
    {
      case "A + B": return v + w;
      case "A − B": return v - w;
      case "A × B": return v * w;
      case "A ÷ B": return w === 0 ? 0 : v / w;
      case "AND": return +(a && b);
      case "OR": return +(a || b);
      case "XOR": return +(a !== b);
      case "NOT": return +!a;
      case "Absolute": return Math.abs(v);
      case "√A": return Math.sqrt(v);
      case "ln": return Math.log(v);
      case "log10": return Math.log10(v);
      case "exp": return Math.exp(v);
      case "10^A": return 10 ** v;
      case "AX + B": return config.a * v + config.b;
      case "Integral":
        if (i === 0 || !Number.isFinite(values[i - 1])) { integral = config.integralOffset; }
        else { integral += (v / 2 + values[i - 1] / 2) * dt; }
        return integral;
      case "Derivative": {
        const left = Math.max(0, i - smoothing), right = Math.min(values.length - 1, i + smoothing);
        return (values[right] - values[left]) / ((right - left) * dt);
      }
      default: return v;
    }
  });
  return { values: output, unit: units[op] ?? unit };
}
