import type { SavedFigure } from "../analysis";
import { DrawingShape } from "./DrawingShape";
import type { VectorPoint } from "./phasorGeometry";

interface Projection
{
  x: (value: number) => number;
  y: (value: number) => number;
  visible: Set<number>;
}

/** Free figures belong to the page. A linked figure follows the row
 * containing its trace, including after a change to the row layout. */
export function SavedFigures({ figures, row = 0, projection, width = 880, height = 400 }: {
  figures?: readonly SavedFigure[]; row?: number; projection?: Projection; width?: number; height?: number;
})
{
  return figures?.map(figure =>
  {
    const { anchor, objectIndex, pen } = figure;
    if (anchor === undefined ? row !== 0 : !projection?.visible.has(anchor)) { return null; }
    const project = ([x, y]: VectorPoint): VectorPoint => anchor !== undefined && projection
      ? [projection.x(x), projection.y(y)] : [x * width, y * height];
    return <g key={objectIndex} data-result-figure={objectIndex} aria-label={figure.kind === "circle" ? "Circle annotation" : "Line annotation"}
      pointerEvents="none" style={{ color: pen.color ?? "currentColor" }}>
      <DrawingShape drawing={figure} project={project} />
    </g>;
  });
}
