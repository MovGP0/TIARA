import { Rsx } from "../instruments/Rsx";
import type { AxisFont, AxisKey } from "./axes";
import { axisLabels } from "./PlotAxes";
import type { ProjectedBinding } from "./plotBindings";

type Labels = ReturnType<typeof axisLabels>["x"];
interface Scale extends Labels
{
  id?: number;
  key: AxisKey;
  binding: number;
}

/** Preserve native order even while switching which binding is interactive.
 * A shared axis is edited on the active binding if it occurs there. */
function scales(layers: ProjectedBinding[], active: number)
{
  const result = new Map<string, Scale>();
  for (const { plot, state, range, index } of [...layers].sort((a, b) => a.index - b.index))
  {
    const labels = axisLabels({ plot, axes: state.axes, visible: state.visible, range, wholeX: plot.harmonicStems });
    for (const key of ["x", "y"] as const)
    {
      const id = key === "x" ? plot.xAxis : plot.yAxis;
      const identity = key + (id ?? `binding-${index}`);
      if (index === active || !result.has(identity))
      {
        result.set(identity, { key, id, binding: index, ...labels[key] });
      }
    }
  }
  return result;
}

const pixels = (font: AxisFont) => font.sizePoints * 4 / 3;

/** Expand the SVG margins, keeping the plot and annotation coordinates fixed. */
export function bindingAxes(layers: ProjectedBinding[], active: number, show: boolean, grid: boolean, onEdit: (binding: number, key: AxisKey) => void)
{
  const edges = { left: 78, right: 818, top: 30, bottom: 340 };
  const counts = { x: 0, y: 0 };
  const scalesById = scales(layers, active);
  const grids = layers.find(layer => layer.plot.gridAxes?.length)?.plot.gridAxes;
  const scalesToDraw = [];
  for (const scale of scalesById.values())
  {
    const { ticks, axis, key } = scale;
    const vertical = key === "y";
    const drawGrid = grid && (!grids || grids.some(pair => pair[vertical ? 1 : 0] === scale.id));
    const first = counts[key]++ % 2 === 0;
    const edge = vertical ? (first ? "left" : "right") : (first ? "bottom" : "top");
    const side = edge === "left" || edge === "top" ? -1 : 1;
    const size = pixels(axis.numberFont);
    const tickWidth = vertical
      ? Math.min(180, ticks.reduce((width, tick) => Math.max(width, tick.label.length * size), 24))
      : Math.max(1, 370 / Math.max(1, ticks.length - 1) - 3);
    scalesToDraw.push({ ...scale, drawGrid, side, line: edges[edge], tickWidth });
    if (!show) { continue; }
    edges[edge] += side * ((vertical ? tickWidth : size) + pixels(axis.axisFont) + 22);
  }
  const verticalPadding = show ? [...scalesById.values()].reduce((pad, scale) =>
    scale.key === "y" ? Math.max(pad, pixels(scale.axis.numberFont) * 0.7) : pad, 0) : 0;
  const left = Math.min(0, edges.left); const top = Math.min(0, edges.top, 30 - verticalPadding);
  const viewBox = [left, top, Math.max(880, edges.right) - left, Math.max(400, edges.bottom, 340 + verticalPadding) - top].join(" ");
  return { viewBox, artwork: <Rsx svg view="BindingAxes" snapshot={{ show, scales: scalesToDraw }}
    send={({ binding, key }: { binding: number; key: AxisKey }) => onEdit(binding, key)} /> };
}
