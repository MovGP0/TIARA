/** Values are engineering units, positions are fractional sample indices. */
export interface Signal
{
  values: number[];
  step: number;
  times?: number[]; // explicit relative times in roll mode
  zero: number; // sample at trigger (or centre for free run)
  unit: string;
}

export type Edge = "rising" | "falling";
export interface Thresholds
{
  percent: boolean;
  lower: number;
  middle: number;
  upper: number;
  method: "auto" | "extrema" | "manual";
  top: number;
  base: number;
}
export const defaults: Thresholds = {
  percent: true, lower: 10, middle: 50, upper: 90, method: "auto", top: 1, base: 0,
};

export function ordered(t: Thresholds)
{
  return t.lower < t.middle && t.middle < t.upper && (!t.percent || (t.lower >= 0 && t.upper <= 100)) &&
    (t.method !== "manual" || t.top > t.base);
}

export const names = {
  period: "Period", frequency: "Frequency", rise: "Rise time", fall: "Fall time",
  posWidth: "+ Width", negWidth: "− Width", posDuty: "+ Duty", negDuty: "− Duty",
  rising: "Rising edges", falling: "Falling edges", posCount: "+ Pulses", negCount: "− Pulses",
  timeMax: "Time of max", timeMin: "Time of min", riseSlew: "+ Slew", fallSlew: "− Slew",
  top: "Top", base: "Base", amplitude: "Amplitude", upper: "Upper level", middle: "Middle level",
  lower: "Lower level", overshoot: "Overshoot", preshoot: "Preshoot",
  max: "Maximum", min: "Minimum", peak: "Peak-to-peak", mean: "Mean", rms: "RMS",
  ac: "AC RMS", cycle: "Cycle RMS", delay: "Delay", phase: "Phase",
};
export type Quantity = keyof typeof names;
export type Values = Partial<Record<Quantity, number>>;

export function unit(key: Quantity, source: string)
{
  switch (key)
  {
    case "rise": case "fall": case "period": case "posWidth": case "negWidth":
    case "timeMax": case "timeMin": case "delay": return "s";
    case "riseSlew": case "fallSlew": return source + "/s";
    case "frequency": return "Hz";
    case "phase": return "°";
    case "posDuty": case "negDuty": case "overshoot": case "preshoot": return "%";
    case "rising": case "falling": case "posCount": case "negCount": return "";
    default: return source;
  }
}

export function region(signal: Signal | undefined, zoom?: [number, number])
{
  if (!signal || !zoom) { return signal; }
  const first = Math.max(0, Math.ceil(zoom[0]));
  const last = Math.min(signal.values.length - 1, Math.floor(zoom[1]));
  return last < first ? undefined :
    { ...signal, zero: signal.zero - first, times: signal.times?.slice(first, last + 1), values: signal.values.slice(first, last + 1) };
}

export function sample(values: number[], index: number)
{
  if (!(index >= 0 && index <= values.length - 1)) { return undefined; }
  const i = Math.floor(index);
  const fraction = index - i;
  return values[i] * (1 - fraction) + values[Math.ceil(index)] * fraction;
}

export const time = (signal: Signal, index: number) =>
  signal.times ? sample(signal.times, index)! : (index - signal.zero) * signal.step;

/** Invert the sampled time axis, extrapolating beyond the record so callers
 * can distinguish a missing intersection from the exact first/last sample. */
export function position(signal: Signal, seconds: number)
{
  const { times } = signal;
  if (!times || times.length < 2) { return seconds / signal.step + signal.zero; }
  let low = 0, high = times.length - 1;
  while (low + 1 < high)
  {
    const middle = Math.floor((low + high) / 2);
    if (times[middle] <= seconds) { low = middle; } else { high = middle; }
  }
  return low + (seconds - times[low]) / (times[high] - times[low]);
}

// The first sample on the threshold completes a crossing. Equal following
// samples never create more events. Starting exactly on the threshold is unknown.
export function crosses(a: number, b: number, level: number, edge: Edge)
{
  return edge === "rising" ? a < level && b >= level : a > level && b <= level;
}

export function crossings(values: number[], level: number, edge: Edge)
{
  const result: number[] = [];
  for (let i = 1; i < values.length; i++)
  {
    const a = values[i - 1], b = values[i];
    if (crosses(a, b, level, edge)) { result.push(i - 1 + (level - a) / (b - a)); }
  }
  return result;
}

export function summary(data: number[])
{
  if (!data.length || !data.every(Number.isFinite)) { return undefined; }
  let min = data[0], max = data[0];
  for (const v of data) { min = Math.min(min, v); max = Math.max(max, v); }
  // Normalize before squaring. Accumulate variance directly to avoid losing
  // a small ripple on a large DC bias to subtraction of two squared means.
  const magnitude = Math.max(Math.abs(min), Math.abs(max));
  // Power-of-two scaling preserves representable threshold equalities.
  const scale = magnitude ? 2 ** Math.min(1023, Math.floor(Math.log2(magnitude))) : 1;
  let mean = 0, variance = 0, squares = 0, n = 0;
  for (const v of data)
  {
    const x = v / scale;
    const delta = x - mean;
    mean += delta / ++n;
    variance += delta * (x - mean);
    squares += x * x;
  }
  return { min, max, mean: mean * scale, rms: scale * Math.sqrt(squares / n),
    ac: scale * Math.sqrt(Math.max(0, variance / n)) };
}

/** Estimate each plateau from the most populated bin in its half of
 * the waveform. Singletons (ramps or sparse data) fall back to extrema. */
function plateaus(values: number[], min: number, max: number)
{
  const count = new Uint32Array(64), means = new Float64Array(64);
  for (const value of values)
  {
    const bin = Math.min(63, Math.floor(64 * ((value - min) / (max - min))));
    means[bin] += (value - means[bin]) / ++count[bin];
  }
  let low = 0, high = 63;
  for (let i = 1; i < 32; i++)
  {
    if (count[i] > count[low]) { low = i; }
    if (count[63 - i] > count[high]) { high = 63 - i; }
  }
  return [count[low] > 1 ? means[low] : min, count[high] > 1 ? means[high] : max];
}

interface Transition { edge: Edge; at: number; span: number }
function transitions(signal: Signal, lower: number, middle: number, upper: number)
{
  const { values } = signal;
  const complete: Transition[] = [];
  if (!(upper > lower)) { return complete; }
  let start: number | undefined, at: number | undefined;
  let from: Edge | undefined;
  for (let i = 1; i < values.length; i++)
  {
    const a = values[i - 1], b = values[i];
    const index = (level: number) => i - 1 + (level - a) / (b - a);
    if (a <= lower && b > lower) { start = index(lower); from = "rising"; at = undefined; }
    if (a >= upper && b < upper) { start = index(upper); from = "falling"; at = undefined; }
    if (from && crosses(a, b, middle, from)) { at = index(middle); }
    if (from && start !== undefined && at !== undefined &&
      (from === "rising" ? b >= upper : b <= lower))
    {
      complete.push({ edge: from, at,
        span: time(signal, index(from === "rising" ? upper : lower)) - time(signal, start) });
      from = undefined;
    }
  }
  return complete;
}

export function measure(s: Signal | undefined, levels = defaults)
{
  const stats = s && summary(s.values);
  if (!s || !stats || !(s.step > 0) || !ordered(levels)) { return undefined; }
  const { min, max } = stats;
  const [base, top] = levels.method === "manual" ? [levels.base, levels.top] :
    levels.method === "auto" && min < max ? plateaus(s.values, min, max) : [min, max];
  const amplitude = top - base;
  const level = (n: number) => levels.percent ? base + amplitude * (n / 100) : n;
  const lower = level(levels.lower), middle = level(levels.middle), upper = level(levels.upper);
  const values: Values = {
    ...stats, peak: max - min, top, base, amplitude, lower, middle, upper,
    timeMin: time(s, s.values.indexOf(min)), timeMax: time(s, s.values.indexOf(max)),
  };
  if (amplitude > 0)
  {
    values.overshoot = 100 * ((max - top) / amplitude);
    values.preshoot = 100 * ((min - base) / amplitude);
  }
  const edges = transitions(s, lower, middle, upper);
  const by = (edge: Edge) => edges.filter(e => e.edge === edge);
  const rising = by("rising"), falling = by("falling");
  values.rising = rising.length;
  values.falling = falling.length;
  // Only fully bounded pulses count. An edge at the end can therefore be
  // counted without inventing a pulse width or duty cycle beyond the record.
  values.posCount = 0;
  values.negCount = 0;
  for (let i = 1; i < edges.length; i++)
  {
    const width = time(s, edges[i].at) - time(s, edges[i - 1].at);
    if (edges[i].edge === "falling") { values.posCount++; values.posWidth ??= width; }
    else { values.negCount++; values.negWidth ??= width; }
  }
  if (rising.length) { values.rise = rising[0].span; values.riseSlew = (upper - lower) / values.rise; }
  if (falling.length) { values.fall = falling[0].span; values.fallSlew = (lower - upper) / values.fall; }
  if (edges.length >= 3)
  {
    const a = edges[0].at, b = edges[2].at;
    values.period = time(s, b) - time(s, a);
    values.frequency = 1 / values.period;
    values.posDuty = 100 * (values.posWidth! / values.period);
    values.negDuty = 100 * (values.negWidth! / values.period);
    // Take samples inside the first complete, half-open cycle.
    values.cycle = summary(s.values.slice(Math.ceil(a), Math.ceil(b)))?.rms;
  }
  return { values, rising, falling, signal: s };
}

export type Analysis = ReturnType<typeof measure>;

export function compare(a: Analysis, b: Analysis, edgeA: Edge, edgeB: Edge): Values
{
  const first = a?.[edgeA][0], second = b?.[edgeB][0];
  if (!a || !b || !first || !second) { return {}; }
  const delay = time(b.signal, second.at) - time(a.signal, first.at);
  const period = a.values.period;
  if (!period) { return { delay }; }
  const angle = 360 * (delay / period);
  return { delay, phase: angle - 360 * Math.floor((angle + 180) / 360) };
}
