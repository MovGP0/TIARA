import type { Bounds, Point, SheetShape } from "./types";

export type DrawingShape = Omit<SheetShape, "id">;

// Paths use SVG pixels, bounds use grid units. Keep the same outline for drawing,
// pointer targeting and camera/selection bounds even before the first paint.
export function sheetShapeGeometry(shape: DrawingShape, grid: number): { path: string; bounds: Bounds }
{
  const { kind } = shape;
  const scale = ({ x, y }: Point) => ({ x: x * grid, y: y * grid });
  const a = scale(shape.from), b = scale(shape.to);
  const dx = b.x - a.x, dy = b.y - a.y;
  let left = Math.min(a.x, b.x), right = Math.max(a.x, b.x);
  let top = Math.min(a.y, b.y), bottom = Math.max(a.y, b.y);
  const include = (x: number, y: number) =>
  {
    left = Math.min(left, x); right = Math.max(right, x);
    top = Math.min(top, y); bottom = Math.max(bottom, y);
  };
  const end = `${b.x} ${b.y}`;
  const start = `M${a.x} ${a.y}`;
  let path = `${start} L${end}`;
  const length = Math.hypot(dx, dy);
  const sweep = dx * dy > 0 ? 1 : 0;
  if (kind === "Polygon")
  {
    // Older drafts store just two corners of a triangular polygon.
    const vertices = shape.points?.length ? shape.points.map(scale) :
      [{ x: (left + right) / 2, y: top }, { x: right, y: bottom }, { x: left, y: bottom }];
    path = vertices.map(({ x, y }, i) => `${i ? "L" : "M"}${x} ${y}`).join(" ") + " Z";
  }
  else if (kind === "Arc")
  {
    path = `${start} A${Math.abs(dx)} ${Math.abs(dy)} 0 0 ${sweep} ${end}`;
  }
  else if (kind.startsWith("Arrow") && length)
  {
    let ux = dx / length, uy = dy / length;
    if (kind === "ArrowRoundedCorner" && dx && dy)
    {
      const r = Math.min(24, Math.abs(dx), Math.abs(dy));
      path = `${start} L${b.x - Math.sign(dx) * r} ${a.y} A${r} ${r} 0 0 ${sweep} ${b.x} ${a.y + Math.sign(dy) * r} L${end}`;
      ux = 0; uy = Math.sign(dy);
    }
    else if (kind === "ArrowCircular")
    {
      const r = length / Math.SQRT2;
      path = `${start} A${r} ${r} 0 0 1 ${end}`;
      ux = (dx - dy) / (length * Math.SQRT2);
      uy = (dy + dx) / (length * Math.SQRT2);
      // A clockwise quarter-circle reaches a cardinal extremum when both
      // endpoints are on that side of its center.
      const cx = (a.x + b.x - dy) / 2, cy = (a.y + b.y + dx) / 2;
      if (left >= cx) { right = cx + r; }
      if (right <= cx) { left = cx - r; }
      if (top >= cy) { bottom = cy + r; }
      if (bottom <= cy) { top = cy - r; }
    }
    const head = Math.min(8, length);
    const x = b.x - ux * head, y = b.y - uy * head;
    const hx = uy * head / 2, hy = ux * head / 2;
    include(x - hx, y + hy);
    include(x + hx, y - hy);
    path += ` M${x - hx} ${y + hy} L${end} L${x + hx} ${y - hy}`;
  }
  return { path, bounds: { left: left / grid, right: right / grid, top: top / grid, bottom: bottom / grid } };
}
