import { useId, useMemo, useRef } from "react";
import type { AnalysisPlot, DigitalEvent, DigitalLane } from "../analysis";
import { ArchiveTable } from "./ArchiveTable";
import { CursorMarker } from "./CursorMarker";
import { axisTicks, defaultAxes, digitalDomain, fontStyle, forward, inverse } from "./axes";
import { digitalAxis } from "./digitalAxis";
import { digitalBus } from "./digitalBus";
import type { AxisFont } from "./axes";
import { curveStyle, dashes } from "./presentation";
import type { CurveStyle } from "./presentation";
import type { PlotState } from "./resultPlot";
import { SavedFigures } from "./SavedFigures";
import { ResultTextLayer } from "./ResultTextLayer";
import type { DiagramText } from "./resultText";

const width = 880;
const left = 144;
const right = 858;
const top = 14;
const laneHeight = 42;

// The timing writer stores black text and a blue pen on white paper.
// Only those defaults follow the screen theme. Preserve custom inks.
const defaultText = (font?: AxisFont) => font?.color === "#000000" || undefined;

function tickPositions(ticks: { fraction: number; label: string }[], font: AxisFont)
{
  // Keep the grid at its exact time coordinate. Fit the last caption inside
  // the view box and reserve space for it before placing intermediate labels.
  const context = document.createElement("canvas").getContext("2d");
  if (context) context.font = `${font.italic ? "italic" : "normal"} ${font.bold ? "bold" : "normal"} ${font.sizePoints}pt ${font.family}`;
  const positions = ticks.map(({ fraction, label }) => {
    const half = (context?.measureText(label).width ?? label.length * 8) / 2;
    const gridX = left + fraction * (right - left);
    return { label, gridX, center: Math.min(gridX, width - half - 3), half };
  });
  const last = positions.at(-1);
  let end = 0;
  return positions.map(({ label, gridX, center, half }, i) => {
    const fits = center - half >= end && (!last || i === positions.length - 1 || center + half + 4 <= last.center - last.half);
    if (fits) end = center + half + 4;
    return { label, gridX, center, fits };
  });
}

function eventIndex(events: DigitalEvent[], time: number): number
{
  let low = 0;
  let high = events.length;
  while (low < high)
  {
    const middle = Math.floor((low + high) / 2);
    if (events[middle].time <= time) { low = middle + 1; }
    else { high = middle; }
  }
  return low - 1;
}

function Waveform({ lane, display, style, stateFont, selected, y, lower, upper, x }: {
  display: ReturnType<typeof digitalBus>;
  lane: DigitalLane; style: CurveStyle; stateFont?: AxisFont; selected: boolean; y: number; lower: number; upper: number; x: (time: number) => number;
})
{
  const commands: string[] = [];
  const labels: { position: number; value: string }[] = [];
  const bus = lane.members.length > 0;
  const level = (value: string) => y + (value === "1" ? -11 : value === "0" ? 11 : 0);
  const first = Math.max(0, eventIndex(lane.events, lower));
  // Include all coincident events at the lower edge when they are in view.
  let start = first;
  while (start > 0 && lane.events[start].time === lower) { start--; }
  for (let index = start; index < lane.events.length; index++)
  {
    const { time, value: raw } = lane.events[index];
    if (time > upper) { break; }
    const next = lane.events[index + 1];
    if (next && next.time < lower) { continue; }
    const from = x(Math.max(time, lower));
    const to = x(Math.min(next?.time ?? upper, upper));
    const value = display.value(raw);
    if (bus)
    {
      const tip = Math.min(4, (to - from) / 2);
      commands.push(`M${from},${y} L${from + tip},${y - 11} H${to - tip} L${to},${y} L${to - tip},${y + 11} H${from + tip} Z`);
    }
    else
    {
      commands.push(`M${from},${level(value)} H${to}`);
      if (next && next.time <= upper) { commands.push(`V${level(next.value)}`); }
    }
    if ((bus || (value !== "0" && value !== "1")) && to - from > value.length * 7 + 4)
    {
      labels.push({ position: (from + to) / 2, value });
    }
  }
  const path = commands.join(" ");
  const width = style.lineWidth || 1 / window.devicePixelRatio;
  return <g className="digital-waveform" data-timing-default={style.color?.toLowerCase() === "#0048a0" || undefined}
    aria-label={display.members.length ? `${style.title} (${display.members.join(", ")})` : style.title} style={{ color: style.color ?? undefined }}>
    <path d={path} fill="none" stroke={style.lineStyle === "clear" ? "none" : "currentColor"} strokeWidth={width} strokeDasharray={dashes[style.lineStyle]} vectorEffect={style.lineWidth === 0 ? "non-scaling-stroke" : undefined} />
    {selected && style.lineStyle !== "clear" && <path d={path} className="result-selection" strokeWidth={width + 2} />}
    {labels.map(({ position, value }, index) => <text key={index} x={position} y={bus ? y + 4 : y - 4}
      textAnchor="middle" data-timing-default={defaultText(stateFont)} style={stateFont && fontStyle(stateFont)}>{value}</text>)}
  </g>;
}

export function DigitalResults({ plot, mode, state, cursors = false, onCursors, focusable = false, onEditAxis, onEditLane, text }: {
  plot: AnalysisPlot; mode: "Curves" | "Table"; state?: PlotState; cursors?: boolean; focusable?: boolean;
  onCursors?: (positions: NonNullable<PlotState["digitalCursors"]>) => void;
  onEditAxis?: () => void; onEditLane?: (index: number) => void; text?: DiagramText;
})
{
  const lanes = plot.digital ?? [];
  const displays = lanes.map((lane, index) => digitalBus(lane, state, index));
  const axes = state?.showAxes ?? true;
  const grid = state?.showGrid ?? true;
  const styleAt = (index: number) => state?.styles[index] ?? curveStyle(lanes[index].name, state?.birthWidth ?? 1, lanes[index].pen);
  const axis = state?.axes.x ?? defaultAxes(plot).x;
  const [lower, upper] = digitalDomain(plot, axis, state?.adjust[0]);
  const first = forward(lower, axis);
  const span = forward(upper, axis) - first;
  const ticks = useMemo(() => tickPositions(axisTicks(first, forward(upper, axis), axis), axis.numberFont), [first, upper, axis]);
  const positions = state?.digitalCursors ?? { active: "a" };
  const cursor = positions.active;
  const svg = useRef<SVGSVGElement>(null);
  const clip = useId();
  const bottom = top + lanes.length * laneHeight;
  const timeTicks = useMemo(() => [...new Set(lanes.flatMap((lane) => lane.events.map(({ time }) => time)).filter((time) => time >= lower && time <= upper))].sort((a, b) => a - b), [lanes, lower, upper]);
  const x = (time: number) => left + (forward(time, axis) - first) / span * (right - left);
  const place = (time: number) => onCursors?.({ ...positions, [cursor]: time });
  if (mode === "Table")
  {
    return <ArchiveTable plot={{ ...plot, digital: lanes.map((lane, i) => ({ ...lane, name: styleAt(i).title })) }} state={state} />;
  }
  return <div className="digital-results">
    <svg ref={svg} aria-label="Digital waveforms" role="img" viewBox={`0 0 ${width} ${bottom + 44}`} data-result-canvas={focusable || undefined}
      tabIndex={focusable ? 0 : undefined} onPointerDown={(event) =>
      {
        if (!cursors || event.button !== 0) { return; }
        const transform = event.currentTarget.getScreenCTM();
        if (!transform) { return; }
        const { x: position, y } = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
        if (position >= left && position <= right && y >= top && y <= bottom) { place(inverse(first + span * (position - left) / (right - left), axis)); }
      }} onKeyDown={(event) =>
      {
        if (event.defaultPrevented || !cursors || !["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) { return; }
        event.preventDefault();
        const current = positions[cursor];
        if (event.key === "Home") { place(lower); }
        else if (event.key === "End") { place(upper); }
        else if (event.key === "ArrowRight") { place(timeTicks.find((time) => current === undefined || time > current) ?? upper); }
        else
        {
          let previous = lower;
          for (const time of timeTicks)
          {
            if (current !== undefined && time >= current) { break; }
            previous = time;
          }
          place(previous);
        }
      }}>
      <defs><clipPath id={clip}><rect x={left} y={top} width={right - left} height={bottom - top} /></clipPath></defs>
      {ticks.map(({ gridX, label, center, fits }, index) =>
      {
        return <g key={index}>{grid && <line className="digital-grid" x1={gridX} x2={gridX} y1={top} y2={bottom} />}
          {axes && fits && <text data-axis-tick="x" x={center} y={bottom + 16} textAnchor="middle" data-timing-default={defaultText(axis.numberFont)}
            style={fontStyle(axis.numberFont)}>{label}</text>}</g>;
      })}
      {axes && <><line className="digital-grid" x1={left} x2={right} y1={bottom} y2={bottom} />
        <text data-axis-title="x" x={(left + right) / 2} y={bottom + 34} textAnchor="middle" data-timing-default={defaultText(axis.axisFont)}
          style={fontStyle(axis.axisFont)} onDoubleClick={onEditAxis}>{axis.title || "Time"}</text></>}
      {lanes.map((lane, index) =>
      {
        const y = top + (index + 0.5) * laneHeight;
        const style = styleAt(index);
        const formatting = digitalAxis(lane, state);
        const caption = formatting?.axisFont ?? lane.captionFont;
        const edit = formatting && onEditLane ? () => onEditLane(index) : undefined;
        return <g key={index} className={`color-${index % 8}`}>
          <text x={left - 8} y={y + 4} textAnchor="end" data-timing-default={defaultText(caption)} style={caption && fontStyle(caption)}
            data-lane-axis={lane.yAxis} role={edit && "button"} tabIndex={edit ? 0 : undefined}
            aria-label={edit && `Axis properties for lane ${index + 1}, ${style.title}`}
            onDoubleClick={edit} onKeyDown={event =>
            {
              if (!edit || (event.key !== "Enter" && event.key !== " ")) { return; }
              event.preventDefault(); event.stopPropagation(); edit();
            }}>
            <title>{style.title}</title>{style.title.length > 18 ? `${style.title.slice(0, 17)}…` : style.title}
          </text>
          {(!state || state.visible.has(index)) && <g clipPath={`url(#${clip})`}><Waveform lane={lane} display={displays[index]} style={style}
            stateFont={formatting?.numberFont} selected={state?.selected.has(index) ?? false} y={y} lower={lower} upper={upper} x={x} /></g>}
        </g>;
      })}
      {cursors && (["a", "b"] as const).map((kind) =>
      {
        const time = positions[kind];
        if (time === undefined || time < lower || time > upper) { return null; }
        return <CursorMarker key={kind} kind={kind} x={x(time)} top={top} bottom={bottom}
          remove={onCursors && (() => onCursors({ ...positions, [kind]: undefined }))}>
          <line className="digital-cursor" x1={x(time)} x2={x(time)} y1={top} y2={bottom} />
          <text x={x(time) + 4} y={top + 8}>{kind.toUpperCase()}</text>
        </CursorMarker>;
      })}
      <SavedFigures figures={plot.savedFigures} width={width} height={bottom + 44} />
      {text && <ResultTextLayer {...text} width={width} height={bottom + 44} />}
    </svg>
    {cursors && <div className="result-cursors" aria-label="Cursor controls">{(["a", "b"] as const).map((kind) =>
    {
      const time = positions[kind];
      return <section className="result-readout" aria-label={`Cursor ${kind.toUpperCase()} readout`} key={kind}>
        <button aria-pressed={cursor === kind} onClick={() => { onCursors?.({ ...positions, active: kind }); svg.current?.focus(); }}>Cursor {kind.toUpperCase()}</button>
        {time === undefined ? <p>Click the waveform or use the arrow keys to place the cursor.</p> : <dl>
          <dt>{axis.title || "Time"}</dt><dd>{String(time)}</dd>
          {lanes.map((lane, index) =>
          {
            const value = lane.events[eventIndex(lane.events, time)]?.value;
            return <div key={index}><dt>{styleAt(index).title}</dt><dd>{value ? displays[index].readout(value) : "—"}</dd></div>;
          })}
        </dl>}
      </section>;
    })}{positions.a !== undefined && positions.b !== undefined &&
      <section className="result-readout" aria-label="Cursor differences"><strong>B − A</strong>
        <dl><dt>Δt [s]</dt><dd>{Number((positions.b - positions.a).toPrecision(10))}</dd></dl>
      </section>}</div>}
  </div>;
}
