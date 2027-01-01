import type { SavedFigure } from "../analysis";
import { geometry, vertices, type DrawingEdit } from "./curveDrawing";
import { DrawingLayer, type DrawingTool } from "./PhasorDrawings";
import type { VectorPoint } from "./phasorGeometry";

export interface CurveDrawingTools
{
  tool?: DrawingTool;
  firstPlot: boolean;
  activeRow?: number;
  start: (row: number) => void;
  helpAvailable: boolean;
  host: () => HTMLElement | null;
  commit: (edit: DrawingEdit) => void;
  cancel: () => void;
  error: (message: string) => void;
}
interface Props
{
  tools: CurveDrawingTools;
  figures?: SavedFigure[];
  row: number;
  anchor?: number;
  visible: Set<number>;
  x: (value: number) => number;
  y: (value: number) => number;
  dataAt: (x: number, y: number) => VectorPoint;
}

export function CurveDrawings({ tools, figures = [], row, anchor, visible, x, y, dataAt }: Props) {
  const { tool, commit } = tools;
  if (tool && tools.activeRow !== undefined && tools.activeRow !== row) return null;
  const items = figures.flatMap((figure, id) => {
    if (figure.anchor === undefined ? row !== 0 : !visible.has(figure.anchor)) return [];
    const points = vertices(figure).map(([a, b]): VectorPoint =>
      figure.anchor === undefined ? [880 * a, 400 * b] : [x(a), y(b)]);
    if (points.some(point => !point.every(Number.isFinite))) return [];
    return [{ id, key: figure.objectIndex, kind: figure.kind, pen: figure.pen, points }];
  });
  return <DrawingLayer items={items} tool={tool} host={tools.host} helpAvailable={tools.helpAvailable}
    plane={{ type: "curve", anchor, free: tools.firstPlot && row === 0 }}
    action={command => {
      switch (command.type) {
        case "start": return tools.start(row);
        case "reject": return tools.error("Select a visible curve to draw on this diagram or row.");
        case "finish": return tools.cancel();
        case "pen": return commit({ type: "pen", index: command.id, pen: command.pen });
        case "delete": return commit({ type: "delete", index: command.id });
      }
      try {
        if (command.type === "insert" && tool) {
          const selected = command.anchor ?? undefined;
          commit({ type: "insert", drawing: { ...tool, anchor: selected, ...geometry(command.points, selected, dataAt) } });
        } else if (command.type === "move") {
          const figure = figures[command.id];
          if (figure) commit({ type: "move", index: command.id,
            ...geometry(command.points, figure.anchor, dataAt, figure, command.vertex ?? undefined) });
        }
      } catch (error) { tools.error(String(error)); }
    }} />;
}
