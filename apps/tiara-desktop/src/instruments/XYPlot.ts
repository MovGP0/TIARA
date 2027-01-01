import type { XYPoint, XYSettings } from "./xyTypes";
import { readingText } from "./controls/units";
import { cursorAxis, polarCrossings, type Crossing } from "./xyCursors";
import "./xy-plot.css";

export function graph(settings: XYSettings, points: XYPoint[], polar: Crossing[])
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
  return {
    x: x(xPerDiv), y: y(yPerDiv), last: last ? [x(last.x), y(last.y)] : null,
    points: points.map(position).join(" "), origin: [originX, originY],
    cursors: cursors.enabled ? [0, 1].map(i => [500 + 100 * cursors.xDiv[i], 400 - 100 * cursors.yDiv[i]]) : null,
    labels: [x(ax) + ", " + y(ay), x(bx) + ", " + y(by),
      "ΔX " + x((b - a) * xPerDiv) + " · ΔY " + y((d - c) * yPerDiv)],
    crossings: selected.map(({ name, xDiv, yDiv, radius, degrees }) => ({
      name, x: 500 + 100 * xDiv, y: 400 - 100 * yDiv,
      label: y(radius) + " ∠ " + (degrees === null ? "—" : Number(degrees.toFixed(2)) + "°"),
    })),
  };
}
