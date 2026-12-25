import type { Capture, ScopeSettings } from "./scopeTypes";

export interface Screen
{
  zoom: number;
  anchor: "Center" | "Trigger" | "Left" | "Right";
  pan: number;
  main: boolean;
  sideXY: boolean;
  mathPane: boolean;
  table: boolean;
  height: number;
  grid: "Full" | "Axes" | "None";
  dots: boolean;
  intensity: number;
  scales: boolean;
  persistence: number;
  grade: boolean;
}

export const standardScreen: Screen = {
  zoom: 1, anchor: "Center", pan: 0, main: true, sideXY: false, mathPane: false,
  table: false, height: 180, grid: "Full", dots: false, intensity: 1, scales: true, persistence: 0, grade: true,
};

export function zoomRange(capture: Capture | null | undefined, screen: Screen): [number, number] | undefined
{
  if (!capture || screen.zoom <= 1 || capture.timesSeconds) { return; }
  const last = (capture.channels.find(Boolean)?.volts.length ?? 0) - 1;
  if (last < 2) { return; }
  const width = Math.max(1, Math.round(last / screen.zoom));
  const trigger = capture.triggerSeconds === null ? last / 2 :
    (capture.triggerSeconds - capture.startSeconds) / capture.stepSeconds;
  const center = { Trigger: trigger, Center: last / 2, Left: width / 2, Right: last - width / 2 }[screen.anchor];
  const start = Math.min(last - width, Math.max(0, Math.round(center - width / 2 + last * screen.pan / 100)));
  return [start, start + width];
}

export function zoomSettings(record: Capture, settings: ScopeSettings, [a,b]: [number, number])
{
  const time = (b - a) * record.stepSeconds / 10;
  const count = record.channels.find(Boolean)!.volts.length;
  const anchor = record.triggerSeconds === null ? (count - 1) * record.stepSeconds / 2 :
    record.triggerSeconds - record.startSeconds;
  return { ...settings, secondsPerDiv: time, positionDiv: (anchor - (a + b) / 2 * record.stepSeconds) / time };
}

// Preserve both extrema in acquisition order within every horizontal pixel.
// Stored records, measurements and exports keep their full resolution.
export function pixels(values: number[], x: (i: number) => number)
{
  const points: number[] = [];
  let i = 0;
  while (i < values.length)
  {
    const col = Math.floor(x(i));
    if (col < -1) { i++; continue; }
    if (col > 1001) { break; }
    let low = i, high = i;
    const start = i++;
    while (i < values.length && Math.floor(x(i)) === col)
    {
      if (values[i] < values[low]) { low = i; }
      if (values[i] > values[high]) { high = i; }
      i++;
    }
    const a = Math.min(low, high), b = Math.max(low, high);
    points.push(start);
    if (a !== start) { points.push(a); }
    if (b !== a) { points.push(b); }
    if (b < i - 1) { points.push(i - 1); }
  }
  return points;
}

// Each 2 × 2 screen cell stores one timestamp and a saturating hit counter.
// Memory is bounded independently of acquisition depth or simulated runtime.
export interface History
{
  key?: string;
  stamp?: number;
  last?: Float64Array;
  hits?: Uint8Array;
  channel?: Uint8Array;
}

export function remember(h: History, key: string, stamp: number, inputs: number[][], duration: number)
{
  if (!duration || key !== h.key || stamp < (h.stamp ?? -Infinity))
  {
    h.key = key;
    h.stamp = h.last = h.hits = h.channel = undefined;
  }
  if (!duration || stamp === h.stamp) { return; }
  h.stamp = stamp;
  const last = h.last ??= new Float64Array(500 * 400);
  const hits = h.hits ??= new Uint8Array(last.length);
  const channel = h.channel ??= new Uint8Array(last.length);
  for (const [source, cells] of inputs.entries())
  {
    for (const i of cells)
    {
      if (hits[i] && last[i] === stamp) { continue; }
      if (duration > 0 && stamp - last[i] >= duration) { hits[i] = 0; }
      last[i] = stamp;
      hits[i] = Math.min(255, hits[i] + 1);
      channel[i] = source;
    }
  }
}

export function trails(h: History, stamp: number, duration: number)
{
  const { last, hits, channel } = h;
  const layers = new Map<number, string>();
  if (!last || !hits || !channel || stamp < (h.stamp ?? 0)) { return layers; }
  for (let i = 0; i < hits.length; i++)
  {
    if (!hits[i]) { continue; }
    const remaining = duration < 0 ? 1 : 1 - (stamp - last[i]) / duration;
    if (remaining <= 0) { continue; }
    const grade = Math.min(4, Math.floor(Math.log2(hits[i])));
    const layer = (channel[i] * 5 + grade) * 4 + Math.ceil(remaining * 4) - 1;
    const mark = "M" + (i % 500 * 2) + "," + (Math.floor(i / 500) * 2 + 1) + "h2";
    layers.set(layer, (layers.get(layer) ?? "") + mark);
  }
  return layers;
}
