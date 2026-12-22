import type { AxisKey, AxisPair } from "./axes";
import { axisTicks, fontStyle } from "./axes";
import type { Range } from "./resultPlot";

export function PlotAxes({ axes, range, box, grid = false, show = true, wholeX, onEdit }: { axes: AxisPair; range: Range; box: [number, number, number, number]; grid?: boolean; show?: boolean; wholeX?: boolean; onEdit?: (key: AxisKey) => void })
{
  const [left, top, width, height] = box;
  const x = axisTicks(range[0], range[1], axes.x, wholeX);
  const y = axisTicks(range[2], range[3], axes.y);
  return <>
    {grid && <g className="result-grid">{x.map(({ fraction }, index) => <path key={`x${index}`} d={`M${left + width * fraction} ${top}v${height}`} />)}{y.map(({ fraction }, index) => <path key={`y${index}`} d={`M${left} ${top + height * fraction}h${width}`} />)}</g>}
    {show && <g className="result-axes">
      <path className="plot-axis" d={`M${left} ${top}v${height}h${width}`} />
      {x.map(({ fraction, label }, index) => <text key={`x${index}`} data-axis-tick="x" x={left + width * fraction} y={top + height + 19} textAnchor={fraction === 0 ? "start" : fraction === 1 ? "end" : "middle"} style={fontStyle(axes.x.numberFont)}>{label}</text>)}
      {y.map(({ fraction, label }, index) => <text key={`y${index}`} data-axis-tick="y" x={left - 5} y={top + height * (1 - fraction)} textAnchor="end" style={fontStyle(axes.y.numberFont)}>{label}</text>)}
      <text data-axis-title="x" x={left + width / 2} y={top + height + 38} textAnchor="middle" style={fontStyle(axes.x.axisFont)} onDoubleClick={(event) => { event.stopPropagation(); onEdit?.("x"); }}>{axes.x.title}{axes.x.scale === "logarithmic" ? " · logarithmic" : ""}</text>
      <text data-axis-title="y" x={left + width / 2} y={top + height + 55} textAnchor="middle" style={fontStyle(axes.y.axisFont)} onDoubleClick={(event) => { event.stopPropagation(); onEdit?.("y"); }}>{axes.y.title}{axes.y.scale === "logarithmic" ? " · logarithmic" : ""}</text>
    </g>}
  </>;
}
