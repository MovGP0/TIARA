import type { XYSettings } from "./xyTypes";

export const crossings = ["AA", "AB", "BA", "BB"] as const;
export type Crossing = typeof crossings[number];
export type CursorAxis = "xDiv" | "yDiv";

/** Positions are stored in divisions. The origin of the physical axes moves with the offsets. */
export function cursorAxis(settings: XYSettings, key: CursorAxis)
{
  const horizontal = key === "xDiv";
  const scale = horizontal ? settings.xPerDiv : settings.yPerDiv;
  const offset = horizontal ? settings.xOffset : settings.yOffset;
  const limit = horizontal ? 5 : 4;
  const positions = settings.cursors[key];
  const values = positions.map(position =>
  {
    const value = position * scale - offset;
    // Round-off from entering 0 V as offset/scale must not invent a direction.
    return Math.abs(value) <= Math.abs(offset) * Number.EPSILON ? 0 : value;
  });

  function move(index: number, value: number, linked: boolean)
  {
    const requested = (value + offset) / scale;
    const clamp = (n: number) => Math.min(limit, Math.max(-limit, n));
    if (!linked) { return positions.map((old, i) => i === index ? clamp(requested) : old); }
    // Stop both cursors as soon as either hits an edge, including when B precedes A.
    const delta = Math.min(limit - Math.max(...positions),
      Math.max(-limit - Math.min(...positions), requested - positions[index]));
    return positions.map(position => clamp(position + delta));
  }

  return { values, move, scale, min: -limit * scale - offset, max: limit * scale - offset };
}

export function polarCrossings(settings: XYSettings, selected: readonly Crossing[])
{
  const { cursors } = settings;
  if (!cursors.enabled || settings.axis !== "signal" || !selected.length) { return []; }
  const x = cursorAxis(settings, "xDiv").values;
  const y = cursorAxis(settings, "yDiv").values;
  return crossings.filter(name => selected.includes(name)).map(name =>
  {
    const i = name[0] === "A" ? 0 : 1;
    const j = name[1] === "A" ? 0 : 1;
    const radius = Math.hypot(x[i], y[j]);
    const degrees = radius === 0 ? null : Math.atan2(y[j], x[i]) * 180 / Math.PI;
    return { name, xDiv: cursors.xDiv[i], yDiv: cursors.yDiv[j], radius, degrees };
  });
}
