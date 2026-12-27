import type { AxisFont, AxisKey } from "./axes";
import { fontStyle } from "./axes";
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

// Give numeric ticks a generous column. Limit unusually long archive labels
// to their own slot without changing the displayed number or its precision.
function fit(text: string, font: AxisFont, width: number)
{
  return text.length * pixels(font) > width
    ? { textLength: width, lengthAdjust: "spacingAndGlyphs" as const }
    : {};
}

interface Props
{
  scale: Scale;
  side: number;
  line: number;
  tickWidth: number;
  onEdit: (binding: number, key: AxisKey) => void;
}

function ScaleLabels({ scale, side, line, tickWidth, onEdit }: Props)
{
  const { axis, ticks, title, key, id, binding } = scale;
  const vertical = key === "y";
  const size = pixels(axis.numberFont);
  const numberStyle = fontStyle(axis.numberFont);
  // Dense saved Y scales still need every tick, including both endpoints.
  const spacing = 310 / Math.max(1, ticks.length - 1);
  if (vertical && spacing < size * 1.2) { numberStyle.fontSize = `${spacing / 1.2}px`; }
  const titleAt = line + side * ((vertical ? tickWidth : size) + 13 + pixels(axis.axisFont) / 2);
  return <g className="result-axes" data-axis-id={id} data-axis-binding={binding} data-axis-key={key}
    onPointerDown={event => event.stopPropagation()}
    onDoubleClick={event => { event.stopPropagation(); onEdit(binding, key); }}>
    <path className="plot-axis" d={vertical ? `M${line} 30v310` : `M78 ${line}h740`} />
    {ticks.map(({ fraction, label }, i) => <text key={i} data-axis-tick={key}
      x={vertical ? line + side * 6 : 78 + fraction * 740}
      y={vertical ? 340 - fraction * 310 : line + side * (6 + size / 2)}
      textAnchor={vertical ? (side < 0 ? "end" : "start") : fraction === 0 ? "start" : fraction === 1 ? "end" : "middle"}
      dominantBaseline="central" style={numberStyle}
      {...fit(label, axis.numberFont, vertical || fraction === 0 || fraction === 1 ? tickWidth : tickWidth * 2)}>{label}</text>)}
    <text data-axis-title={key} dominantBaseline="central" textAnchor="middle" style={fontStyle(axis.axisFont)}
      transform={vertical ? `translate(${titleAt} 185) rotate(-90)` : `translate(448 ${titleAt})`}
      {...fit(title, axis.axisFont, vertical ? 306 : 736)}>{title}</text>
  </g>;
}

/** Expand the SVG margins, keeping the plot and annotation coordinates fixed. */
export function bindingAxes(layers: ProjectedBinding[], active: number, show: boolean, grid: boolean, onEdit: Props["onEdit"])
{
  const edges = { left: 78, right: 818, top: 30, bottom: 340 };
  const counts = { x: 0, y: 0 };
  const scalesById = scales(layers, active);
  const grids = layers.find(layer => layer.plot.gridAxes?.length)?.plot.gridAxes;
  const axes = [];
  const lines = [];
  for (const [identity, scale] of scalesById)
  {
    const { ticks, axis, key } = scale;
    const vertical = key === "y";
    if (grid && (!grids || grids.some(pair => pair[vertical ? 1 : 0] === scale.id)))
    {
      lines.push(<g key={identity} className="result-grid" data-grid-axis={scale.id}>
        {ticks.map(({ fraction }, i) => <path key={i} d={vertical
          ? `M78 ${340 - 310 * fraction}h740` : `M${78 + 740 * fraction} 30v310`} />)}
      </g>);
    }
    if (!show) { continue; }
    const first = counts[key]++ % 2 === 0;
    const edge = vertical ? (first ? "left" : "right") : (first ? "bottom" : "top");
    const side = edge === "left" || edge === "top" ? -1 : 1;
    const size = pixels(axis.numberFont);
    const tickWidth = vertical
      ? Math.min(180, ticks.reduce((width, tick) => Math.max(width, tick.label.length * size), 24))
      : Math.max(1, 370 / Math.max(1, ticks.length - 1) - 3);
    axes.push(<ScaleLabels key={identity} scale={scale} side={side} line={edges[edge]} tickWidth={tickWidth} onEdit={onEdit} />);
    edges[edge] += side * ((vertical ? tickWidth : size) + pixels(axis.axisFont) + 22);
  }
  const verticalPadding = show ? [...scalesById.values()].reduce((pad, scale) =>
    scale.key === "y" ? Math.max(pad, pixels(scale.axis.numberFont) * 0.7) : pad, 0) : 0;
  const left = Math.min(0, edges.left); const top = Math.min(0, edges.top, 30 - verticalPadding);
  const viewBox = [left, top, Math.max(880, edges.right) - left, Math.max(400, edges.bottom, 340 + verticalPadding) - top].join(" ");
  return { viewBox, artwork: <>{lines}{axes}</> };
}
