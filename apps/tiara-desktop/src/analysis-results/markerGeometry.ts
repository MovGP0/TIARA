import type { Markers } from "./presentation";

type Point = [number, number];
type Box = [number, number, number, number];

// A repeatedly reversing XY trace can generate many more marks than the
// requested count. Limit SVG nodes without allocating the off-screen ones.
const limit = 4096;
const maxPixel = 0x7fff_ffff;

// Projected coordinates and interpolated heights use native nearest-even
// rounding. Only the horizontal interval truncates.
function pixel(value: number)
{
  const x = Math.max(-maxPixel, Math.min(maxPixel, value));
  const lower = Math.floor(x);
  return x - lower === 0.5 && lower % 2 === 0 ? lower : Math.round(x);
}

function interval(segments: Point[][], options: Markers, left: number, right: number)
{
  let min = right, max = left;
  for (const segment of segments)
  {
    for (const [x, y] of segment)
    {
      if (!Number.isFinite(x) || !Number.isFinite(y)) { continue; }
      min = Math.min(min, x);
      max = Math.max(max, x);
    }
  }
  const span = Math.min(right, pixel(max)) - Math.max(left, pixel(min));
  return Math.trunc((span - options.size - 2) / options.count);
}

// Restrict the crossing indices to the visible portion of a straight edge.
// An almost vertical edge can cross thousands of X intervals entirely above
// or below the viewport, so also restrict by Y before iterating.
function crossings(points: Point[], box: Box, anchor: number, stride: number, steps: number,
  x0: number, y0: number, x1: number, y1: number)
{
  const [left, top, width, height] = box;
  const bottom = top + height, right = left + width;
  // FUN_01A8E4C0 accepts the center or any of its four axial neighbors.
  if (Math.max(y0, y1) < top - 1 || Math.min(y0, y1) > bottom + 1) { return; }
  let low = left - 1, high = right + 1;
  if (y1 !== y0)
  {
    const slope = (x1 - x0) / (y1 - y0);
    const start = x0 + (top - 1.5 - y0) * slope;
    const end = x0 + (bottom + 1.5 - y0) * slope;
    low = Math.max(low, Math.floor(Math.min(start, end)));
    high = Math.min(high, Math.ceil(Math.max(start, end)));
  }
  if (low > high) { return; }
  const first = Math.max(1, Math.ceil(((stride > 0 ? low : high) - anchor) / stride));
  const last = Math.min(steps, Math.floor(((stride > 0 ? high : low) - anchor) / stride));
  for (let i = first; i <= last && points.length < limit; i++)
  {
    const x = anchor + stride * i;
    const y = pixel((x - x0) * (y1 - y0) / (x1 - x0) + y0);
    const tolerance = x >= left && x <= right ? 1 : 0;
    if (y >= top - tolerance && y <= bottom + tolerance) { points.push([x, y]); }
  }
}

// FUN_01AB2F90 / FUN_01AB3990 walk the projected polyline. A reversal
// crosses the previous mark again before moving on in the new direction.
export function markerGeometry(segments: Point[][], options: Markers, box: Box)
{
  const points: Point[] = [];
  const [left, , width, height] = box;
  if (![options.marker, options.count, options.size].every(n => Number.isInteger(n) && n > 0 && n <= maxPixel)
    || options.marker > 6 || !box.every(Number.isFinite) || width <= 0 || height <= 0)
  {
    return { points, radius: 0 };
  }
  const step = interval(segments, options, left, left + width);
  if (step < 1) { return { points, radius: 0 }; }
  // FUN_01D2DE80 scales independently in each dimension and uses the larger.
  const radius = Math.floor(Math.max(2, pixel(width / 400 * options.size), pixel(height / 250 * options.size)) / 2);
  for (const segment of segments)
  {
    let anchor = 0, direction = 0, previousX = 0, previousY = 0, start = true;
    for (const [sourceX, sourceY] of segment)
    {
      if (!Number.isFinite(sourceX) || !Number.isFinite(sourceY)) { start = true; continue; }
      const x = pixel(sourceX), y = pixel(sourceY);
      if (start)
      {
        anchor = x;
        direction = 0;
        start = false;
      }
      else if (x !== previousX && x !== anchor)
      {
        const next = Math.sign(x - anchor);
        if (direction && next !== direction) { anchor += direction * step; }
        direction = next;
        const steps = Math.floor(Math.abs(x - anchor) / step);
        if (steps > 0)
        {
          const stride = direction * step;
          crossings(points, box, anchor, stride, steps, previousX, previousY, x, y);
          if (points.length === limit) { return { points, radius }; }
          anchor += steps * stride;
        }
      }
      previousX = x;
      previousY = y;
    }
  }
  return { points, radius };
}
