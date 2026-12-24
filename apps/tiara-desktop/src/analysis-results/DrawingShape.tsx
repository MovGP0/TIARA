import { dashes } from "./presentation";
import type { PhasorDrawing, VectorPoint } from "./phasorGeometry";

export function DrawingShape({ drawing, project, hit = false }: { drawing: PhasorDrawing; project: (point: VectorPoint) => VectorPoint; hit?: boolean })
{
  const pen = drawing.pen;
  if (!hit && pen.lineStyle === "clear") { return null; }
  const stroke = hit ? {
    className: "phasor-drawing-hit", strokeWidth: 14, vectorEffect: "non-scaling-stroke" as const,
  } : {
    className: "phasor-drawing-stroke", strokeWidth: pen.lineWidth || 1, strokeDasharray: dashes[pen.lineStyle],
    vectorEffect: pen.lineWidth === 0 ? "non-scaling-stroke" as const : undefined,
  };
  if (drawing.kind === "line")
  {
    const points = drawing.points.map(project);
    if (points.some(([x, y]) => !Number.isFinite(x) || !Number.isFinite(y))) { return null; }
    if (points.length === 1)
    {
      return <circle cx={points[0][0]} cy={points[0][1]} r={hit ? 5 : 1} {...stroke} />;
    }
    return <polyline points={points.map(([x, y]) => `${x},${y}`).join(" ")} {...stroke} />;
  }
  const [x1, y1] = project(drawing.first);
  const [x2, y2] = project(drawing.second);
  const rx = Math.abs(x2 - x1) / 2;
  const ry = Math.abs(y2 - y1) / 2;
  if (![x1 + x2, y1 + y2, rx, ry].every(Number.isFinite)) { return null; }
  if (rx === 0 && ry === 0) { return <circle cx={x1} cy={y1} r={hit ? 5 : 1} {...stroke} />; }
  if (rx === 0 || ry === 0) { return <line x1={x1} y1={y1} x2={x2} y2={y2} {...stroke} />; }
  return <ellipse cx={(x1 + x2) / 2} cy={(y1 + y2) / 2} rx={rx} ry={ry} {...stroke} />;
}
