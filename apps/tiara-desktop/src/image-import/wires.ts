import type { Detection, Point, Raster, Wire } from "./types.ts";

interface Line { start: number; end: number; center: number; cuts: number[] }

const midpoint = (a: number, b: number) => Math.round((a + b) / 2);
const within = (value: number, a: number, b: number, radius: number) =>
  value >= a - radius && value <= b + radius;

function lines(raster: Raster, vertical: boolean): Line[] {
  const { width, height, ink, stroke } = raster;
  const length = vertical ? height : width;
  const depth = vertical ? width : height;
  const min = Math.max(12, 6 * stroke);
  const stripes: { first: number; last: number; a: number; b: number }[] = [];
  let previous: typeof stripes = [];
  for (let v = 0; v < depth; v++) {
    const row: typeof stripes = [];
    let start = 0;
    for (let i = 0; i <= length; i++) {
      if (i < length && ink[vertical ? i * width + v : v * width + i]) continue;
      if (i - start >= min) {
        const end = i - 1;
        const above = previous.find(s => Math.abs(s.a - start) <= stroke * 2 && Math.abs(s.b - end) <= stroke * 2);
        if (above) {
          above.last = v;
          row.push(above);
        } else {
          const stripe = { first: v, last: v, a: start, b: end };
          stripes.push(stripe);
          if (stripes.length > 2048) throw new Error("Too many lines. Crop to a smaller, clearer circuit.");
          row.push(stripe);
        }
      }
      start = i + 1;
    }
    previous = row;
  }
  return stripes.filter(s => s.last - s.first < stroke * 2)
    .map(s => ({ start: s.a, end: s.b, center: midpoint(s.first, s.last), cuts: [] }));
}

// A real dot fills the four quadrants outside the two crossing strokes.
// Never infer a junction from a plain intersection.
function dotted({ ink, width, height, stroke }: Raster, x: number, y: number) {
  const d = Math.floor(stroke / 2) + 1;
  return [x - d, x + d].every(i => i >= 0 && i < width &&
    [y - d, y + d].every(j => j >= 0 && j < height && ink[j * width + i]));
}

function snapPins(line: Line, pins: Point[], vertical: boolean, stroke: number) {
  const along = (p: Point) => vertical ? p.y : p.x;
  const across = (p: Point) => vertical ? p.x : p.y;
  for (const end of ["start", "end"] as const) {
    const nearest = pins.filter(p => Math.abs(across(p) - line.center) <= Math.ceil(stroke / 2)
      && Math.abs(along(p) - line[end]) <= stroke + 2)
      .sort((a, b) => Math.abs(along(a) - line[end]) - Math.abs(along(b) - line[end]))[0];
    if (nearest) {
      line[end] = along(nearest);
      line.center = across(nearest);
    }
  }
}

function trim(line: Line, value: number, radius: number) {
  if (Math.abs(value - line.start) <= radius) line.start = value;
  else if (Math.abs(value - line.end) <= radius) line.end = value;
  else return false;
  return true;
}

function segments(line: Line, vertical: boolean): Wire[] {
  const point = (u: number) => vertical ? { x: line.center, y: u } : { x: u, y: line.center };
  const cuts = [...new Set([line.start, ...line.cuts, line.end])].sort((a, b) => a - b);
  return cuts.slice(1).map((u, i) => ({ a: point(cuts[i]), b: point(u) }));
}

export function detectWires(raster: Raster, symbols: Detection[]): Wire[] {
  const { width, stroke } = raster;
  const ink = raster.ink.slice();
  for (const { box } of symbols) {
    for (let y = Math.max(0, box.top); y <= Math.min(raster.height - 1, box.bottom); y++) {
      ink.fill(0, y * width + Math.max(0, box.left), y * width + Math.min(width, box.right + 1));
    }
  }
  const horizontal = lines({ ...raster, ink }, false);
  const vertical = lines({ ...raster, ink }, true);
  if (horizontal.length + vertical.length > 512) throw new Error("Crop to a circuit with fewer than 512 wire segments.");
  const pins = symbols.flatMap(s => [s.a, s.b]);
  for (const h of horizontal) snapPins(h, pins, false, stroke);
  for (const v of vertical) snapPins(v, pins, true, stroke);
  const radius = Math.max(1, Math.ceil(stroke / 2));
  for (const h of horizontal) {
    for (const v of vertical) {
      const x = v.center, y = h.center;
      if (!within(x, h.start, h.end, radius) || !within(y, v.start, v.end, radius)) continue;
      const dot = dotted(raster, x, y);
      const cap = dot ? stroke * 2 : radius;
      const hEnd = trim(h, x, cap);
      const vEnd = trim(v, y, cap);
      if (dot || hEnd || vEnd) {
        h.cuts.push(x);
        v.cuts.push(y);
      }
    }
  }
  const wires = [...horizontal.flatMap(h => segments(h, false)), ...vertical.flatMap(v => segments(v, true))];
  if (wires.length > 512) throw new Error("Too many junctions. Crop to a smaller circuit.");
  return wires;
}
