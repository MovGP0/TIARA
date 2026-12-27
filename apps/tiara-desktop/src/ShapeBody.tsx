import { GRID } from "./geometry";
import { sheetShapeGeometry, type DrawingShape } from "./sheetShapeGeometry";

export function ShapeBody({ shape, hit = false }: { shape: DrawingShape; hit?: boolean })
{
  const { kind, from, to } = shape;
  if (kind === "Rectangle" || kind === "Ellipse")
  {
    const x = Math.min(from.x, to.x) * GRID, y = Math.min(from.y, to.y) * GRID;
    const width = Math.abs(to.x - from.x) * GRID, height = Math.abs(to.y - from.y) * GRID;
    if (kind === "Rectangle")
    {
      const box = { x, y, width, height };
      return <><rect data-shape-body {...box} />{hit && <rect data-annotation-hit {...box} />}</>;
    }
    const oval = { cx: x + width / 2, cy: y + height / 2, rx: width / 2, ry: height / 2 };
    return <><ellipse data-shape-body {...oval} />{hit && <ellipse data-annotation-hit {...oval} />}</>;
  }
  const { path } = sheetShapeGeometry(shape, GRID);
  return <><path data-shape-body d={path} />{hit && <path data-annotation-hit d={path} />}</>;
}
