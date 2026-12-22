import type { XYPoint, XYSettings } from "./xyTypes";
import { readingText } from "./controls/units";

export function XYPlot({ settings, points }: { settings: XYSettings; points: XYPoint[] })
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
      </svg>
    </div>
    {last && <div className="receiver-row"><span>X {x(last.x)}</span><span>Y {y(last.y)}</span></div>}
    {cursors.enabled && <>
      <div className="receiver-row"><strong>A · {x(a * xPerDiv - xOffset)}, {y(c * yPerDiv - yOffset)}</strong>
        <em>B · {x(b * xPerDiv - xOffset)}, {y(d * yPerDiv - yOffset)}</em></div>
      <div>ΔX {x((b - a) * xPerDiv)} · ΔY {y((d - c) * yPerDiv)}</div>
    </>}
  </div>;
}
