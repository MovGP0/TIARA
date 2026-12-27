import { useLayoutEffect, useState } from "react";
import { GRID } from "./geometry";
import { ShapeBody } from "./ShapeBody";
import type { Edit, Point, ShapeKind, Snapshot, Tool } from "./types";

const maxVertices = 4096;
const same = (a: Point, b: Point) => a.x === b.x && a.y === b.y;
const validArc = (a: Point, b: Point) => a.x !== b.x && a.y !== b.y;

export function useShapeDraft(document: Snapshot, tool: Tool, onEdit: (edit: Edit) => Promise<void>)
{
  const kind = document.format === "tsm" && document.access === "edit" && tool.startsWith("shape:")
    ? tool.slice(6) as ShapeKind : undefined;
  const [points, setPoints] = useState<Point[]>([]);
  const [error, setError] = useState("");
  const first = points[0];
  const polygon = kind === "Polygon";

  useLayoutEffect(() =>
  {
    setPoints([]);
    setError("");
  }, [kind, document.documentId, document.interactiveOwner, document.macroDepth]);

  function finish()
  {
    if (!polygon) { return; }
    const [a, b] = points;
    if (points.length < 3 || !points.some(p => (p.x - a.x) * (b.y - a.y) !== (p.y - a.y) * (b.x - a.x)))
    {
      setError("Choose at least three different vertices that are not all on one line.");
      return;
    }
    void onEdit({ type: "polygon", points });
    setPoints([]);
    setError("");
  }

  function click(at: Point, double = false)
  {
    if (!kind) { return; }
    setError("");
    if (polygon)
    {
      // The first click of a double-click already added the final vertex or
      // closed the polygon. Never begin a second draft with the second click.
      if (double)
      {
        if (first) { finish(); }
      }
      else if (first && same(first, at)) { finish(); }
      else if (points.some(p => same(p, at))) { setError("That vertex is already in this polygon. Choose another point."); }
      else if (points.length >= maxVertices) { setError("A polygon can have up to 4096 vertices. Close it or remove a point."); }
      else { setPoints([...points, at]); }
    }
    else if (!first) { setPoints([at]); }
    else if (kind === "Arc" && !validArc(first, at)) { setError("Choose an arc endpoint on a different row and column."); }
    else if (same(first, at)) { setError("Choose a different endpoint."); }
    else
    {
      void onEdit({ type: "shape", kind, from: first, to: at });
      setPoints([]);
    }
  }

  function undo()
  {
    setPoints(points.slice(0, -1));
    setError("");
  }

  function preview(cursor: Point)
  {
    if (!first || !kind) { return null; }
    const vertices = polygon && points.length < maxVertices && !points.some(p => same(p, cursor))
      ? [...points, cursor] : points;
    const visible = polygon ? vertices.length > 1 : kind === "Arc" ? validArc(first, cursor) : !same(first, cursor);
    return <g className="wire-preview" data-shape-preview={kind} aria-hidden="true">
      {visible && <ShapeBody shape={{ kind, from: first, to: cursor, points: polygon ? vertices : undefined }} />}
      {points.map(({ x, y }, i) => <circle key={i} data-polygon-vertex={polygon ? i : undefined}
        cx={x * GRID} cy={y * GRID} r={i ? 2.5 : 4} fill="var(--sheet)" strokeDasharray="none" />)}
    </g>;
  }

  return { polygon, click, finish, undo, preview, error };
}
