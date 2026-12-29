import { validPoint } from "./axes";
import type { AxisPair } from "./axes";

export type Extremum = "maximum" | "minimum";
export type Scope = "local" | "global";

/** Search in provider order, independent of zoom. Global scans may skip a
 * missing sample, but local climbs and descents stop at a break. */
export function cursorExtremum(points: readonly ([number, number] | null)[], axes: AxisPair,
  start: number, scope: Scope, target: Extremum): number | undefined
{
  const origin = points[start];
  if (!validPoint(origin, axes)) { return undefined; }
  const accepts = (prior: number, next: number) => target === "maximum" ? next >= prior : next <= prior;
  if (scope === "global")
  {
    let best = start;
    let value = origin[1];
    for (let i = 0; i < points.length; i++)
    {
      const point = points[i];
      if (validPoint(point, axes) && accepts(value, point[1])) { best = i; value = point[1]; }
    }
    return best;
  }

  // Follow equal values to the end of a plateau. Compare distances in X,
  // not sample counts. The forward candidate wins a distance tie.
  let best = start;
  let distance = Infinity;
  for (const step of [-1, 1])
  {
    let last = start;
    let candidate = origin;
    for (let i = start + step; i >= 0 && i < points.length; i += step)
    {
      const point = points[i];
      if (!validPoint(point, axes) || !accepts(candidate[1], point[1])) { break; }
      last = i;
      candidate = point;
    }
    const delta = Math.abs(candidate[0] - origin[0]);
    if (last !== start && delta <= distance) { best = last; distance = delta; }
  }
  return best;
}
