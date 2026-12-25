import { sample, summary, time, type Signal } from "./measurements.ts";

export class Statistics
{
  private data: number[] = [];
  private index = 0;
  private last?: number;
  result?: ReturnType<typeof summary> & { count: number };

  reset(skip?: number)
  {
    this.data = [];
    this.index = 0;
    this.last = skip;
    this.result = undefined;
  }

  push(stamp: number, value: number | undefined, limit: number)
  {
    if (stamp === this.last || value === undefined || !Number.isFinite(value)) { return; }
    this.last = stamp;
    this.data[this.index] = value;
    this.index = (this.index + 1) % limit;
    const stats = summary(this.data);
    if (stats) { this.result = { ...stats, count: this.data.length }; }
  }
}

export interface Area
{
  source: number;
  direction: "horizontal" | "vertical";
  left: number;
  right: number;
  low: number;
  high: number;
  bins: number;
}

export class Histogram
{
  bins: number[];
  width: number;
  start: number;
  count = 0;
  peak = 0;
  mean = 0;
  min = Infinity;
  max = -Infinity;
  private variance = 0;
  private last?: number;
  readonly area: Area;

  constructor(area: Area, skip?: number)
  {
    this.area = { ...area };
    this.last = skip;
    this.bins = Array(area.bins).fill(0);
    const horizontal = area.direction === "horizontal";
    this.start = horizontal ? area.left : area.low;
    this.width = ((horizontal ? area.right : area.high) - this.start) / area.bins;
  }

  get deviation() { return this.count ? Math.sqrt(this.variance / this.count) : 0; }

  private add(value: number)
  {
    const index = Math.max(0, Math.min(this.bins.length - 1, Math.floor((value - this.start) / this.width)));
    this.peak = Math.max(this.peak, ++this.bins[index]);
    this.min = Math.min(this.min, value);
    this.max = Math.max(this.max, value);
    const delta = value - this.mean;
    this.mean += delta / ++this.count;
    this.variance += delta * (value - this.mean);
  }

  push(stamp: number, signal?: Signal)
  {
    if (this.last === stamp || !signal) { return; }
    this.last = stamp;
    const { left, right, low, high, direction } = this.area;
    const { values } = signal;
    for (let i = 0; i < values.length; i++)
    {
      const t = time(signal, i), v = values[i];
      if (direction === "vertical")
      {
        if (t >= left && t <= right && v >= low && v <= high) { this.add(v); }
      }
      else if (i > 0)
      {
        // Use the interpolated centre crossing of the selected voltage band.
        // Jitter smaller than a sample interval remains visible.
        const level = low + (high - low) / 2;
        const previous = values[i - 1];
        if ((previous < level && v >= level) || (previous > level && v <= level))
        {
          const hit = time(signal, i - 1 + (level - previous) / (v - previous));
          if (hit >= left && hit <= right) { this.add(hit); }
        }
      }
    }
  }
}

/** Enclose the piecewise-linear reference in a time/level tolerance band.
 * Sliding extrema queues avoid scanning a large tolerance window per sample. */
export function envelope(values: number[], radius: number, margin: number)
{
  const side = (direction: 1 | -1) =>
  {
    const queue: number[] = [];
    let first = 0, next = 0;
    return values.map((_, i) =>
    {
      const left = Math.max(0, i - radius), right = Math.min(values.length - 1, i + radius);
      while (first < queue.length && queue[first] < left) { first++; }
      for (; next <= right; next++)
      {
        while (queue.length > first && (values[queue.at(-1)!] - values[next]) * direction <= 0) { queue.pop(); }
        queue.push(next);
      }
      return direction * (margin + Math.max(direction * values[queue[first]],
        direction * sample(values, left)!, direction * sample(values, right)!));
    });
  };
  return { low: side(-1), high: side(1) };
}

export class Mask
{
  source: number;
  band: ReturnType<typeof envelope>;
  reference: Signal;
  running = false;
  passed = 0;
  failed = 0;
  failure?: Signal;
  lastResult?: "Pass" | "Fail" | "No matching trace";
  private last: number;

  constructor(source: number, signal: Signal, seconds: number, margin: number, stamp: number)
  {
    this.source = source;
    this.reference = { ...signal, values: signal.values.slice() };
    this.band = envelope(signal.values, seconds / signal.step, margin);
    this.last = stamp;
  }

  reset(stamp: number)
  {
    this.last = stamp;
    this.running = false;
    this.passed = this.failed = 0;
    this.failure = this.lastResult = undefined;
  }

  push(stamp: number, signal: Signal | undefined, stop: boolean)
  {
    if (stamp === this.last) { return false; }
    this.last = stamp;
    if (!this.running) { return false; }
    if (!signal || signal.values.length !== this.band.low.length || signal.step !== this.reference.step ||
      signal.unit !== this.reference.unit || !signal.values.every(Number.isFinite))
    {
      this.lastResult = "No matching trace";
      return false;
    }
    const fail = signal.values.some((v, i) => v < this.band.low[i] || v > this.band.high[i]);
    if (fail)
    {
      this.failed++;
      this.lastResult = "Fail";
      this.failure = { ...signal, values: signal.values.slice() };
      if (stop) { this.running = false; return true; }
    }
    else { this.passed++; this.lastResult = "Pass"; }
    return false;
  }
}
