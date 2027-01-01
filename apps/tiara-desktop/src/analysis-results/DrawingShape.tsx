import { Rsx } from "../instruments/Rsx";
import type { PhasorDrawing, VectorPoint } from "./phasorGeometry";

export function DrawingShape({ drawing, project, hit = false }: { drawing: PhasorDrawing; project: (point: VectorPoint) => VectorPoint; hit?: boolean })
{
  const points = drawing.kind === "line" ? drawing.points : [drawing.first, drawing.second];
  return <Rsx svg view="DrawingShape" snapshot={{
    kind: drawing.kind, pen: drawing.pen, points: points.map(project), hit,
  }} />;
}
