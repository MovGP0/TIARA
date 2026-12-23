// Three-point arc construction for KiCad graphics drawn as SVG (TIARA-s10v.18.7).
// The caller converts units and negates Y before calling. Points are in SVG
// coordinates: x to the right, y down. The arc starts at `start`, passes
// through `mid` and ends at `end`.
//
// Everything is worked out relative to `start`, so a large absolute offset
// does not change the radius or the flags. Degenerate input still returns a
// usable path:
// - all three points equal: a bare move, "M x y";
// - collinear points, or a middle point equal to an end: a line from start to end;
// - start equal to end, with a separate middle point: the whole circle, as two
//   half arcs through the middle point.

export type SvgPoint = [number, number];

const RELATIVE_TOLERANCE = 1e-12;

function svgNumber(value: number): string
{
  return String(value === 0 ? 0 : value);
}

function svgPoint(point: SvgPoint): string
{
  return `${svgNumber(point[0])} ${svgNumber(point[1])}`;
}

export function arcPath(start: [number, number], mid: [number, number], end: [number, number]): string
{
  for (const [x, y] of [start, mid, end])
  {
    if (!Number.isFinite(x) || !Number.isFinite(y))
    {
      throw new RangeError("arc points must be finite numbers");
    }
  }

  const bx = mid[0] - start[0];
  const by = mid[1] - start[1];
  const cx = end[0] - start[0];
  const cy = end[1] - start[1];
  const bb = bx * bx + by * by;
  const cc = cx * cx + cy * cy;
  const move = `M ${svgPoint(start)}`;

  if (bb === 0 && cc === 0)
  {
    return move;
  }

  if (Math.sqrt(cc) <= RELATIVE_TOLERANCE * Math.sqrt(bb))
  {
    const radius = svgNumber(Math.sqrt(bb) / 2);
    return `${move} A ${radius} ${radius} 0 0 1 ${svgPoint(mid)} A ${radius} ${radius} 0 0 1 ${svgPoint(end)}`;
  }

  // cross > 0: start -> mid -> end turns in the positive-angle direction
  // (clockwise on screen), which is SVG sweep-flag 1.
  const cross = bx * cy - by * cx;
  if (Math.abs(cross) <= RELATIVE_TOLERANCE * Math.max(bb, cc))
  {
    return `${move} L ${svgPoint(end)}`;
  }

  // Circumcentre relative to start.
  const denominator = 2 * cross;
  const ux = (cy * bb - by * cc) / denominator;
  const uy = (bx * cc - cx * bb) / denominator;
  const radius = svgNumber(Math.hypot(ux, uy));

  // The arc is the large one when the centre is on the same side of the
  // chord as the middle point.
  const centreSide = cx * uy - cy * ux;
  const midSide = cx * by - cy * bx;
  const large = centreSide * midSide > 0 ? 1 : 0;
  const sweep = cross > 0 ? 1 : 0;

  return `${move} A ${radius} ${radius} 0 ${large} ${sweep} ${svgPoint(end)}`;
}
