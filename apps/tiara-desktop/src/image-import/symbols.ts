import type { Box, Detection, Point, Raster } from "./types.ts";

const mid = (a: number, b: number) => Math.round((a + b) / 2);

// Use one coordinate system for both orientations. The terminals lie on the
// v-axis and a capacitor's plates or ground bars run parallel to the u-axis.
function frame(r: Raster, vertical: boolean) {
  const size = vertical ? r.width : r.height;
  const depth = vertical ? r.height : r.width;
  const stroke = Math.max(1, Math.round(r.stroke));
  function point(u: number, v: number): Point {
    return vertical ? { x: u, y: v } : { x: v, y: u };
  }
  function ink(u: number, v: number) {
    return u >= 0 && u < size && v >= 0 && v < depth
      && r.ink[vertical ? v * r.width + u : u * r.width + v] !== 0;
  }
  function lead(u: number, v: number, direction: number, breadth: number) {
    const length = Math.max(stroke + 2, Math.round(breadth / 5));
    const radius = Math.max(1, Math.floor(stroke / 2));
    for (let d = 1; d <= length; d++) {
      const row = v + direction * d;
      if (!ink(u, row) && !ink(u - radius, row) && !ink(u + radius, row)) return false;
    }
    // A continuation of the whole body (or a fat letter) isn't a lead.
    const side = Math.max(stroke + 1, Math.round(breadth / 4));
    const y = v + direction * length;
    return !ink(u - side, y) && !ink(u + side, y);
  }
  return { vertical, size, depth, stroke, point, ink, lead };
}
type Frame = ReturnType<typeof frame>;

// White connected components are independent of all the wires attached to a
// symbol. Keep the area and bounds of enclosed paper, ignoring the background.
function cavities(r: Raster, visit: (box: Box, area: number) => void) {
  const { width, height, ink } = r;
  const seen = ink.slice();
  const queue = new Int32Array(ink.length);
  let count = 0;
  function add(i: number) {
    if (!seen[i]) {
      seen[i] = 1;
      queue[count++] = i;
    }
  }
  for (let start = 0; start < ink.length; start++) {
    if (seen[start]) continue;
    count = 0;
    add(start);
    let left = width, right = 0, top = height, bottom = 0;
    for (let i = 0; i < count; i++) {
      const p = queue[i], x = p % width, y = Math.floor(p / width);
      left = Math.min(left, x); right = Math.max(right, x);
      top = Math.min(top, y); bottom = Math.max(bottom, y);
      if (x > 0) add(p - 1);
      if (x + 1 < width) add(p + 1);
      if (y > 0) add(p - width);
      if (y + 1 < height) add(p + width);
    }
    if (left > 0 && top > 0 && right + 1 < width && bottom + 1 < height && count >= 24) {
      visit({ left, right, top, bottom }, count);
    }
  }
}

// A voltage source must contain distinct + and − marks. Inspect the two
// halves inside the rim. A rotated minus may be either a row or a column.
function sign(f: Frame, u: number, v: number, radius: number, side: number) {
  let left = radius, right = -radius, top = radius, bottom = 0;
  for (let y = 1; y < radius * 0.88; y++) {
    const span = Math.floor(Math.sqrt((0.88 * radius) ** 2 - y ** 2));
    for (let x = -span; x <= span; x++) {
      if (!f.ink(u + x, v + side * y)) continue;
      left = Math.min(left, x); right = Math.max(right, x);
      top = Math.min(top, y); bottom = Math.max(bottom, y);
    }
  }
  const w = right - left + 1, h = bottom - top + 1;
  if (Math.max(w, h) < radius * 0.22 || Math.abs(left + right) > radius * 0.4) return "";
  if (Math.min(w, h) <= Math.max(w, h) * 0.44) return "-";
  if (Math.min(w, h) < Math.max(w, h) * 0.62) return "";
  const x = u + mid(left, right), y = v + side * mid(top, bottom);
  // Check both arms, as X or a letter can have the same bounding square.
  for (let i = left + 1; i < right; i++) if (!f.ink(u + i, y)) return "";
  for (let i = top + 1; i < bottom; i++) if (!f.ink(x, v + side * i)) return "";
  return "+";
}

function enclosed(f: Frame, hole: Box, area: number, found: Detection[]) {
  const { stroke, vertical, point, lead } = f;
  const [left, right, top, bottom] = vertical
    ? [hole.left, hole.right, hole.top, hole.bottom]
    : [hole.top, hole.bottom, hole.left, hole.right];
  const w = right - left + 1, h = bottom - top + 1;
  const fill = area / (w * h);
  const resistor = fill >= 0.965 && h >= w * 1.65 && h <= w * 6;
  const source = fill > 0.52 && fill < 0.82 && Math.abs(w - h) <= 0.1 * w;
  if (!(resistor || source) || w < Math.max(5, stroke * 2)) return;
  const u = mid(left, right), v = mid(top, bottom);
  const start = Math.round(top - (stroke + 1) / 2);
  const end = Math.round(bottom + (stroke + 1) / 2);
  if (!lead(u, start, -1, w) || !lead(u, end, 1, w)) return;
  const box = {
    left: Math.max(0, hole.left - stroke), top: Math.max(0, hole.top - stroke),
    right: Math.min((vertical ? f.size : f.depth) - 1, hole.right + stroke),
    bottom: Math.min((vertical ? f.depth : f.size) - 1, hole.bottom + stroke),
  };
  const a = point(u, start), b = point(u, end);
  if (resistor) {
    found.push({ kind: "R", a, b, box, score: 0.97 * fill });
    return;
  }

  const radius = (w + h) / 4;
  // Confirm the rim near the diagonals so a square with markings is rejected.
  const diagonal = Math.round((radius + stroke / 2) / Math.SQRT2);
  for (const x of [-1, 1]) for (const y of [-1, 1]) {
    const dx = u + diagonal * x, dy = v + diagonal * y;
    if (!f.ink(dx, dy) && !f.ink(dx - x, dy) && !f.ink(dx + x, dy)) return;
  }
  const first = sign(f, u, v, radius, -1), last = sign(f, u, v, radius, 1);
  if (!first || !last || first === last) return;
  const score = 0.96 - Math.abs(w - h) / w;
  found.push({ kind: "V", a: first === "+" ? a : b, b: first === "+" ? b : a, box, score });
}

interface Bar { left: number; right: number; top: number; bottom: number; width: number }

function bar(f: Frame, left: number, right: number, top: number): Bar | undefined {
  const width = right - left + 1;
  const inset = Math.floor(width / 4);
  const matches = (v: number) => f.ink(left + inset, v) && f.ink(right - inset, v);
  if (matches(top - 1)) return;
  let bottom = top;
  while (matches(bottom + 1)) {
    if (bottom - top >= 2 * f.stroke) return;
    bottom++;
  }
  // Round caps may first appear as a short run. Measure the central row.
  const center = mid(top, bottom);
  while (f.ink(left - 1, center)) left--;
  while (f.ink(right + 1, center)) right++;
  return { left, right, top, bottom, width: right - left + 1 };
}

function following(f: Frame, prev: Bar, u: number) {
  let y = prev.bottom + 1;
  if (f.ink(u, y)) return;
  while (y <= prev.bottom + prev.width * 0.8 && y < f.depth) {
    if (f.ink(u, y)) {
      let left = u, right = u;
      while (left > u - prev.width && f.ink(left - 1, y)) left--;
      while (right < u + prev.width && f.ink(right + 1, y)) right++;
      if (right - left < 1) return;
      const next = bar(f, left, right, y);
      if (next && Math.abs(mid(next.left, next.right) - u) <= Math.max(1, prev.width * 0.08)) return next;
      return;
    }
    y++;
  }
}

function parallel(f: Frame, first: Bar, found: Detection[]) {
  const u = mid(first.left, first.right), v = mid(first.top, first.bottom);
  if (!f.lead(u, v, -1, first.width)) return;
  const second = following(f, first, u);
  if (!second) return;
  const a = f.point(u, v), end = mid(second.top, second.bottom);
  if (Math.abs(second.width - first.width) <= first.width * 0.16 && f.lead(u, end, 1, second.width)) {
    const left = Math.min(first.left, second.left), right = Math.max(first.right, second.right);
    // Closed rectangles also have a pair of opposed bars.
    const gap = mid(first.bottom, second.top);
    for (let x = left; x <= right; x++) if (f.ink(x, gap)) return;
    const p = f.point(left, first.top), q = f.point(right, second.bottom);
    const box = { left: p.x, top: p.y, right: q.x, bottom: q.y };
    const score = 0.93 - Math.abs(second.width - first.width) / first.width;
    found.push({ kind: "C", a, b: f.point(u, end), box, score });
  } else if (f.vertical && second.width <= first.width * 0.86 && second.width >= first.width * 0.4) {
    const last = following(f, second, u);
    if (!last || last.width >= second.width * 0.9 || last.width < first.width * 0.13) return;
    const spacing = (mid(last.top, last.bottom) - end) / (end - v);
    if (spacing < 0.55 || spacing > 1.65) return;
    const box = { left: first.left, top: first.top, right: first.right, bottom: last.bottom };
    found.push({ kind: "GND", a, b: a, box, score: 0.96 - 0.2 * Math.abs(1 - spacing) });
  }
}

// Follow the centre of one stroke from a lead into a possible ANSI resistor.
// The cap on each search rejects junctions and bounds work on noisy scans.
function follow(f: Frame, u: number, v: number) {
  const limit = 3 * f.stroke + 2;
  for (let d = 0; d <= limit; d++) {
    let left = f.ink(u - d, v) ? u - d : u + d;
    if (!f.ink(left, v)) continue;
    let right = left;
    while (f.ink(left - 1, v) && left > u - limit) left--;
    while (f.ink(right + 1, v) && right < u + limit) right++;
    if (right - left >= limit) return;
    return mid(left, right);
  }
}

function zigzag(f: Frame, u: number, end: number, found: Detection[]) {
  const s = f.stroke, start = end - 2 * s;
  // Only process a straight incoming lead once, on its middle scanline.
  if (follow(f, u, start) !== u || !f.ink(u, start - s)) return;
  const peaks: { v: number; height: number }[] = [];
  let center = u, first = start, flat = 0, left = u, right = u;
  for (let v = start + 1; v < Math.min(f.depth, start + 160 * s); v++) {
    const next = follow(f, center, v);
    if (next === undefined) return;
    center = next;
    const height = center - u;
    if (Math.abs(height) > 24 * s) return;
    left = Math.min(left, center);
    right = Math.max(right, center);
    if (!height) {
      if (!peaks.length) {
        first = v;
        if (v > end + s) return;
      } else if (++flat >= 3 * s) {
        // A straight, collinear exit lead. Peaks must be evenly spaced,
        // alternating and of similar amplitude on both sides of the axis.
        const last = v - flat + 1, period = (last - first) / peaks.length;
        const amplitude = (right - left) / 2;
        if (![4, 6, 8, 10].includes(peaks.length) || amplitude < Math.max(3, 1.6 * s)
          || period < 0.5 * amplitude || period > 2.5 * amplitude) return;
        if (peaks.some((p, i) => Math.abs(p.v - first - (i + 0.5) * period) > 0.35 * period
          || Math.abs(Math.abs(p.height) - amplitude) > 0.28 * amplitude)) return;
        // A wide brush starts to leave the centreline before the true bend.
        // Infer the endpoints from the phase of the first and last peaks.
        const margin = Math.floor(s / 2);
        const bend = Math.round((peaks[peaks.length - 1].v - peaks[0].v) / (2 * (peaks.length - 1)));
        const startV = Math.max(first, Math.min(first + margin, peaks[0].v - bend));
        const endV = Math.min(last, Math.max(last - margin, peaks[peaks.length - 1].v + bend));
        const p = f.point(Math.max(0, left - margin), first);
        const q = f.point(Math.min(f.size - 1, right + margin), last);
        const box = { left: p.x, top: p.y, right: q.x, bottom: q.y };
        found.push({ kind: "R", a: f.point(u, startV), b: f.point(u, endV), box, score: 0.88 });
        return;
      }
    } else {
      flat = 0;
      const prev = peaks.at(-1);
      if (!prev || Math.sign(height) !== Math.sign(prev.height)) {
        if (peaks.length >= 10) return;
        peaks.push({ v, height });
      } else if (Math.abs(height) > Math.abs(prev.height)) {
        prev.height = height;
        prev.v = v;
      }
    }
  }
}

function lines(f: Frame, along: Frame, found: Detection[]) {
  const minimum = Math.max(6, 4 * f.stroke);
  for (let v = 0; v < f.depth; v++) {
    for (let u = 0; u < f.size;) {
      if (!f.ink(u, v)) { u++; continue; }
      const start = u;
      while (f.ink(u, v)) u++;
      if (u - start < minimum) continue;
      const first = bar(f, start, u - 1, v);
      if (first) parallel(f, first, found);
      zigzag(along, v, u - 1, found);
    }
  }
}

/** Recognize axis-aligned schematic bodies without erasing any of the input. */
export function detectSymbols(raster: Raster): Detection[] {
  const found: Detection[] = [];
  const vertical = frame(raster, true), horizontal = frame(raster, false);
  cavities(raster, (box, area) => {
    enclosed(vertical, box, area, found);
    enclosed(horizontal, box, area, found);
  });
  lines(vertical, horizontal, found);
  lines(horizontal, vertical, found);
  return found.sort((a, b) => a.box.top - b.box.top || a.box.left - b.box.left);
}
