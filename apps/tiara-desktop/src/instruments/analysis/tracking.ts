import { position, sample, time, type Signal } from "./measurements.ts";

export interface Cursor { source: number; seconds: number; value: number }
export interface Tracking { axis: "off" | "seconds" | "value"; linked: boolean; cursors: Cursor[] }

export function move(tracking: Tracking, index: number, value: number)
{
  const axis = tracking.axis;
  if (axis === "off") { return; }
  const delta = value - tracking.cursors[index][axis];
  if (tracking.linked) { tracking.cursors[1 - index][axis] += delta; }
  tracking.cursors[index][axis] = value;
}

/** For Y tracking a flat segment has infinitely many solutions. Project
 * the saved X coordinate onto it, preferring the earlier crossing on ties. */
export function track(signal: Signal | undefined, axis: Tracking["axis"], cursor: Cursor)
{
  if (!signal || axis === "off") { return undefined; }
  const anchor = position(signal, cursor.seconds);
  let index: number | undefined = axis === "seconds" ? anchor : undefined;
  if (axis === "value")
  {
    for (let i = 1; i < signal.values.length; i++)
    {
      const a = signal.values[i - 1], b = signal.values[i];
      if (cursor.value < Math.min(a, b) || cursor.value > Math.max(a, b)) { continue; }
      const hit = a === b ? Math.min(i, Math.max(i - 1, anchor)) : i - 1 + (cursor.value - a) / (b - a);
      if (index === undefined || Math.abs(time(signal, hit) - cursor.seconds) < Math.abs(time(signal, index) - cursor.seconds)) { index = hit; }
    }
  }
  if (index === undefined) { return undefined; }
  const value = sample(signal.values, index);
  return value === undefined ? undefined : { index, value, seconds: time(signal, index), unit: signal.unit };
}
