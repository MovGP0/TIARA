import type { XYPoint, XYSettings } from "./xyTypes";
import { readingText } from "./controls/units";
import { cursorAxis, polarCrossings, type Crossing } from "./xyCursors";
import "./xy-plot.css";

export function XYPlot({ settings, points, polar }: { settings: XYSettings; points: XYPoint[]; polar: Crossing[] })
{
  const { axis, xPerDiv, yPerDiv, xOffset, yOffset, cursors } = settings;
  const x = (n: number) => readingText(n, axis === "time" ? "s" : "V");
  const y = (n: number) => readingText(n, "V");
  const last = points.at(-1);
  const coord = (value: number) => Math.round(Math.max(-1e6, Math.min(1e6, value)) * 100) / 100;
  const position = ({ x, y }: XYPoint) =>
    coord(500 + 100 * ((x + xOffset) / xPerDiv)) + "," + coord(400 - 100 * ((y + yOffset) / yPerDiv));
  const [a, b] = cursors.xDiv;
  const [c, d] = cursors.yDiv;
  const [ax, bx] = cursorAxis(settings, "xDiv").values;
  const [ay, by] = cursorAxis(settings, "yDiv").values;
  const selected = polarCrossings(settings, polar);
  const originX = 500 + 100 * xOffset / xPerDiv;
  const originY = 400 - 100 * yOffset / yPerDiv;
  return <div className="receiver-screen">
    <div className="receiver-row"><b>X {x(xPerDiv)}/div</b><b>Y {y(yPerDiv)}/div</b></div>
    <div className="receiver-grid" style={{ backgroundSize: "10% 12.5%", height: "clamp(216px, 42vh, 384px)" }}>
      <svg viewBox="0 0 1000 800" preserveAspectRatio="none" role="img"
        aria-label={axis === "time" ? "Y voltage over time" : "Y voltage against X voltage"}>
        <polyline points={points.map(position).join(" ")} />
        {cursors.enabled && [0, 1].map(i =>
        {
          const left = 500 + 100 * cursors.xDiv[i];
          const top = 400 - 100 * cursors.yDiv[i];
          return <g key={i}>
            <line x1={left} x2={left} y1={0} y2={800} style={{ stroke: i ? "#ebbaff" : "#72ddff" }} />
            <line x1={0} x2={1000} y1={top} y2={top} style={{ stroke: i ? "#ebbaff" : "#72ddff" }} />
          </g>;
        })}
        {selected.length > 0 && <g className="xy-vectors">
          {selected.map(({ name, xDiv, yDiv }) =>
          {
            const cx = 500 + 100 * xDiv;
            const cy = 400 - 100 * yDiv;
            return <g key={name}>
              <line x1={originX} y1={originY} x2={cx} y2={cy} />
              <circle cx={cx} cy={cy} r="8" />
            </g>;
          })}
          <circle cx={originX} cy={originY} r="12" fill="none" />
        </g>}
      </svg>
      {selected.map(({ name, xDiv, yDiv }) =>
        <span key={name} className="xy-crossing" style={{
          left: (50 + 10 * xDiv) + "%", top: (50 - 12.5 * yDiv) + "%",
          transform: `translate(${xDiv > 0 ? "-125%" : "25%"}, ${yDiv > 0 ? "35%" : "-135%"})`,
        }}>{name}</span>)}
    </div>
    {last && <div className="receiver-row"><span>X {x(last.x)}</span><span>Y {y(last.y)}</span></div>}
    {cursors.enabled && <>
      <div className="receiver-row"><strong>A · {x(ax)}, {y(ay)}</strong>
        <em>B · {x(bx)}, {y(by)}</em></div>
      <div>ΔX {x((b - a) * xPerDiv)} · ΔY {y((d - c) * yPerDiv)}</div>
      {selected.length > 0 && <div className="xy-polar">
        {selected.map(({ name, radius, degrees }) => <output key={name} aria-label={name + " polar"}>
          <b>{name}</b> {y(radius)} ∠ {degrees === null ? "—" : Number(degrees.toFixed(2)) + "°"}
        </output>)}
      </div>}
    </>}
  </div>;
}
