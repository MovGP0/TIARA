import { useId, useMemo, useRef } from "react";
import type { AnalysisPlot } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import { ArchiveTable } from "./ArchiveTable";
import { CursorMarker } from "./CursorMarker";
import { axisTicks, defaultAxes, digitalDomain, forward, inverse } from "./axes";
import { digitalAxis } from "./digitalAxis";
import { digitalBus } from "./digitalBus";
import { curveStyle, dashes } from "./presentation";
import type { PlotState } from "./resultPlot";
import { SavedFigures } from "./SavedFigures";
import { ResultTextLayer } from "./ResultTextLayer";
import type { DiagramText } from "./resultText";

type Positions = NonNullable<PlotState["digitalCursors"]>;
type DigitalCommand =
  | { type: "axis" }
  | { type: "lane"; index: number }
  | { type: "activate"; kind: Positions["active"] }
  | { type: "place"; time: number };

const left = 144;
const right = 858;
const top = 14;
const width = 880;

export function DigitalResults({ plot, mode, state, cursors = false, onCursors, focusable = false, onEditAxis, onEditLane, text }: {
  plot: AnalysisPlot; mode: "Curves" | "Table"; state?: PlotState; cursors?: boolean; focusable?: boolean;
  onCursors?: (positions: Positions) => void;
  onEditAxis?: () => void; onEditLane?: (index: number) => void; text?: DiagramText;
})
{
  const host = useRef<HTMLDivElement>(null);
  const clip = useId();
  const lanes = plot.digital ?? [];
  const bottom = top + lanes.length * 42;
  const height = bottom + 44;
  const styleAt = (index: number) => state?.styles[index] ?? curveStyle(lanes[index].name, state?.birthWidth ?? 1, lanes[index].pen);
  const axis = state?.axes.x ?? defaultAxes(plot).x;
  const [lower, upper] = digitalDomain(plot, axis, state?.adjust[0]);
  const first = forward(lower, axis);
  const last = forward(upper, axis);
  const ticks = useMemo(() => {
    const context = document.createElement("canvas").getContext("2d");
    const font = axis.numberFont;
    if (context) context.font = `${font.italic ? "italic" : "normal"} ${font.bold ? "bold" : "normal"} ${font.sizePoints}pt ${font.family}`;
    return axisTicks(first, last, axis).map(({ label, fraction }) => ({
      label, fraction, width: context?.measureText(label).width ?? label.length * 8,
    }));
  }, [axis, first, last]);
  const positions: Positions = state?.digitalCursors ?? { active: "a" };
  const place = (time: number) => onCursors?.({ ...positions, [positions.active]: time });
  function dispatch(command: DigitalCommand)
  {
    switch (command.type) {
      case "axis": return onEditAxis?.();
      case "lane": return onEditLane?.(command.index);
      case "place": return place(command.time);
      case "activate":
        onCursors?.({ ...positions, active: command.kind });
        host.current?.querySelector("svg")?.focus();
    }
  }
  if (mode === "Table") {
    return <ArchiveTable plot={{ ...plot, digital: lanes.map((lane, i) => ({ ...lane, name: styleAt(i).title })) }} state={state} />;
  }

  return <div ref={host} className="digital-results" onPointerDown={event => {
    if (!cursors || event.button !== 0 || !(event.target instanceof SVGElement)) { return; }
    const transform = event.target.closest("svg")?.getScreenCTM();
    if (!transform) { return; }
    const { x, y } = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
    if (x >= left && x <= right && y >= top && y <= bottom) {
      place(inverse(first + (last - first) * (x - left) / (right - left), axis));
    }
  }}>
    <Rsx view="DigitalResults" send={dispatch} snapshot={{
      clip, focusable, cursors, positions, ticks, axis, lower, upper, first, last,
      bounds: { left, right, top, bottom, width, height }, pixelRatio: window.devicePixelRatio,
      axes: state?.showAxes ?? true, grid: state?.showGrid ?? true,
      lanes: lanes.map((lane, index) => {
        const style = styleAt(index);
        const formatting = digitalAxis(lane, state);
        const display = digitalBus(lane, state, index);
        const values = new Set(lane.events.map(event => event.value));
        return {
          events: lane.events, members: display.members, style, dash: dashes[style.lineStyle],
          values: Object.fromEntries([...values].map(raw => [raw, { value: display.value(raw), readout: display.readout(raw) }])),
          caption: formatting?.axisFont ?? lane.captionFont, stateFont: formatting?.numberFont,
          yAxis: lane.yAxis, editable: !!formatting && !!onEditLane,
          visible: !state || state.visible.has(index), selected: state?.selected.has(index) ?? false,
        };
      }),
    }} slots={{
      markers: cursors && (["a", "b"] as const).map(kind => {
        const time = positions[kind];
        if (time == null || time < lower || time > upper) { return null; }
        const x = left + (forward(time, axis) - first) / (last - first) * (right - left);
        return <CursorMarker key={kind} kind={kind} x={x} top={top} bottom={bottom}
          remove={onCursors && (() => onCursors({ ...positions, [kind]: undefined }))}>
          <line className="digital-cursor" x1={x} x2={x} y1={top} y2={bottom} />
          <text x={x + 4} y={top + 8}>{kind.toUpperCase()}</text>
        </CursorMarker>;
      }),
      figures: <SavedFigures figures={plot.savedFigures} width={width} height={height} />,
      text: text && <ResultTextLayer {...text} width={width} height={height} />,
    }} />
  </div>;
}
