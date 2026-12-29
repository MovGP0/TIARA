import type { Land, Package, Point } from "./types";

export function rotate([x, y]: Point, degrees: number): Point
{
  switch ((degrees % 360 + 360) % 360)
  {
    case 90: return [-y, x];
    case 180: return [-x, -y];
    case 270: return [y, -x];
    default: return [x, y];
  }
}

export function padCenter(part: Package, pad: Land): Point
{
  const [x, y] = rotate(pad.at, part.rotation);
  return [x + part.at![0], y + part.at![1]];
}

export function padBounds(part: Package)
{
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const pad of part.pads)
  {
    const [x, y] = rotate(pad.at, part.rotation);
    const angle = (part.rotation + pad.angle) * Math.PI / 180;
    const c = Math.abs(Math.cos(angle)), s = Math.abs(Math.sin(angle));
    const dx = (pad.size[0] * c + pad.size[1] * s) / 2;
    const dy = (pad.size[0] * s + pad.size[1] * c) / 2;
    x0 = Math.min(x0, x - dx); x1 = Math.max(x1, x + dx);
    y0 = Math.min(y0, y - dy); y1 = Math.max(y1, y + dy);
  }
  if (!part.pads.length) { return { x: -1, y: -1, width: 2, height: 2 }; }
  return { x: x0 - 0.6, y: y0 - 0.6, width: x1 - x0 + 1.2, height: y1 - y0 + 1.2 };
}

export function snap(value: number, grid = 0.25) { return Math.round(value / grid) * grid; }
export function xy([x, y]: Point) { return x.toFixed(3) + ", " + y.toFixed(3) + " mm"; }
