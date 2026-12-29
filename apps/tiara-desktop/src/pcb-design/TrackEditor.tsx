import { memo, useId, useRef, useState, type PointerEvent } from "react";
import { Dialog } from "../shared/Dialog";
import { Pad } from "./Canvas";
import { snap, xy } from "./geometry";
import { defaults, format } from "./rules";
import type { Layout, Point, Send } from "./types";
import "./track-editor.css";

interface Props
{
  layout: Layout;
  index: number;
  send: Send;
  busy: boolean;
  error: string;
  onClose: () => void;
}

interface Camera { x: number; y: number; span: number }
interface Drag { id: number; at: Point; scale: number; origin: Camera; bend?: number; previous: Point[]; selection: number }

function fit(points: Point[], width: number): Camera
{
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const [x, y] of points)
  {
    left = Math.min(left, x); top = Math.min(top, y); right = Math.max(right, x); bottom = Math.max(bottom, y);
  }
  return { x: (left + right) / 2, y: (top + bottom) / 2,
    span: Math.max(right - left, (bottom - top) * 1.5, width * 8, 1) * 1.45 };
}

const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const length = (points: Point[]) => points.reduce((sum, p, i) => sum + (i ? distance(p, points[i - 1]) : 0), 0);

// Keep fixed copper separate so dragging a bend doesn't regenerate every footprint.
const Surroundings = memo(function Surroundings({ layout, index }: Pick<Props, "layout" | "index">)
{
  const track = layout.tracks[index], layer = track.layer ?? "front";
  return <g pointerEvents="none">
    {layout.tracks.map((other, i) => i !== index && <polyline key={i} points={other.points.join(" ")}
      opacity={(other.layer ?? "front") === layer ? 0.85 : 0.24} stroke={other.layer === "back" ? "#70baff" : "#ee8560"}
      fill="none" strokeWidth={other.width} strokeLinejoin="round" strokeLinecap="round" />)}
    {layout.parts.map(part => part.at && <g key={part.reference} transform={"translate(" + part.at.join(" ") + ")"}>
      {part.pads.map((pad, i) => <Pad key={i} part={part} pad={pad} layer={layer} highlight={track.net === pad.net} onPad={() => {}} />)}
    </g>)}
  </g>;
});

export function TrackEditor({ layout, index, busy, error, send, onClose }: Props)
{
  const track = layout.tracks[index], original = track.points;
  const rules = layout.rules ?? defaults;
  const grid = useId();
  const drag = useRef<Drag | undefined>(undefined);
  const [camera, setCamera] = useState(() => fit(original, track.width));
  const [points, setPoints] = useState(original);
  const [bend, setBend] = useState(original.length > 2 ? 1 : 0);
  const [segment, setSegment] = useState(0);
  const [snapping, setSnapping] = useState(true);
  const [fields, setFields] = useState<string[]>(() => bend ? points[bend].map(String) : ["", ""]);
  const [submitted, setSubmitted] = useState<Point[]>();
  const unit = camera.span / 630;
  const spacing = rules.grid * Math.max(1, Math.ceil(unit * 9 / rules.grid));
  const dirty = points.length !== original.length || points.some((p, i) => distance(p, original[i]) !== 0);
  const incomplete = bend > 0 && fields.some(s => s === "" || !Number.isFinite(Number(s)));
  const margin = rules.clearance + track.width / 2;
  const invalid = incomplete ? "Enter both bend coordinates."
    : points.some(([x, y], i) => i > 0 && i < points.length - 1 &&
      (x < margin - 1e-8 || y < margin - 1e-8 || x > layout.width - margin + 1e-8 || y > layout.height - margin + 1e-8))
      ? "Keep bends at least " + format(margin) + " mm from the board edge."
      : points.some((p, i) => i > 0 && distance(p, points[i - 1]) < 1e-8) ? "Adjacent points must be distinct." : "";

  function choose(next: Point[], selected: number)
  {
    setPoints(next);
    setBend(selected);
    setSegment(selected);
    setFields(selected ? next[selected].map(String) : ["", ""]);
  }

  function move(i: number, at: Point)
  {
    if (!i || i >= points.length - 1) { return; }
    const next = points.slice();
    next[i] = at;
    choose(next, i);
  }

  function type(axis: number, value: string)
  {
    const coords = fields.slice();
    coords[axis] = value;
    if (coords.every(s => s !== "" && Number.isFinite(Number(s))))
    {
      move(bend, [Number(coords[0]), Number(coords[1])]);
    }
    setFields(coords);
  }

  function quantize(value: number)
  {
    return Number((snapping ? snap(value, rules.grid) : value).toPrecision(12));
  }

  function add(i: number, at?: Point)
  {
    const a = points[i], b = points[i + 1];
    const middle: Point = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    const target: Point = at ?? [quantize(middle[0]), quantize(middle[1])];
    const next = points.slice();
    next.splice(i + 1, 0, distance(target, a) < 1e-8 || distance(target, b) < 1e-8 ? middle : target);
    choose(next, i + 1);
  }

  function remove(i = bend)
  {
    if (i <= 0 || i >= points.length - 1) { return; }
    const next = points.filter((_, j) => i !== j);
    choose(next, Math.min(i, next.length - 2));
  }

  function zoom(factor: number, x = camera.x, y = camera.y)
  {
    if (drag.current) { return; }
    const span = Math.max(0.01, Math.min(5000, camera.span * factor));
    setCamera({ x: x + (camera.x - x) * span / camera.span, y: y + (camera.y - y) * span / camera.span, span });
  }

  function cursor(event: PointerEvent<SVGSVGElement>): Point
  {
    const matrix = event.currentTarget.getScreenCTM()!;
    return [quantize((event.clientX - matrix.e) / matrix.a), quantize((event.clientY - matrix.f) / matrix.d)];
  }

  function start(event: PointerEvent<SVGSVGElement>)
  {
    if (busy || drag.current || event.button !== 0) { return; }
    const target = event.target as SVGElement;
    const gesture: Drag = { id: event.pointerId, at: [event.clientX, event.clientY], origin: camera,
      scale: event.currentTarget.getScreenCTM()!.a, previous: points, selection: bend };
    if (target.dataset.bend)
    {
      gesture.bend = Number(target.dataset.bend);
      choose(points, gesture.bend);
    }
    else if (target.dataset.segment)
    {
      gesture.bend = Number(target.dataset.segment);
      add(gesture.bend - 1, cursor(event));
    }
    drag.current = gesture;
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function motion(event: PointerEvent<SVGSVGElement>)
  {
    const active = drag.current;
    if (!active || active.id !== event.pointerId || busy) { return; }
    const dx = event.clientX - active.at[0], dy = event.clientY - active.at[1];
    if (active.bend) { move(active.bend, cursor(event)); }
    else { setCamera({ ...active.origin, x: active.origin.x - dx / active.scale, y: active.origin.y - dy / active.scale }); }
  }

  function finish(event: PointerEvent<SVGSVGElement>)
  {
    const active = drag.current;
    if (active?.id !== event.pointerId) { return; }
    if (event.type !== "pointerup") { choose(active.previous, active.selection); setCamera(active.origin); }
    drag.current = undefined;
  }

  async function apply()
  {
    if (drag.current || !dirty || invalid || busy) { return; }
    setSubmitted(points);
    if (await send({ kind: "edit", edit: { kind: "reshape", index, points } })) { onClose(); }
  }

  return <Dialog title="Edit track bends" className="pcb-track-editor" busy={busy} onSubmit={() => void apply()} onCancel={onClose}
    submitDisabled={!dirty || !!invalid} submitLabel="Apply bends" showHelp={false} helpAvailable={false}
    error={invalid || (submitted === points ? error : "")} initialFocus="svg"
    actions={<button type="button" disabled={busy || (!dirty && !incomplete)}
      onClick={() => choose(original, original.length > 2 ? 1 : 0)}>Reset</button>}
    onKeyDown={event =>
    {
      if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); }
      if (!(event.target instanceof SVGSVGElement) || busy || drag.current || !bend) { return; }
      if (event.key === "Delete") { event.preventDefault(); remove(); return; }
      const step = snapping ? rules.grid : 0.01;
      const dx = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
      const dy = event.key === "ArrowUp" ? -step : event.key === "ArrowDown" ? step : 0;
      if (dx || dy)
      {
        event.preventDefault();
        const [x, y] = points[bend];
        move(bend, [dx ? quantize(x + dx) : x, dy ? quantize(y + dy) : y]);
      }
    }}>
    <div className="bend-heading">
      <strong>{track.net}</strong><span>{track.layer === "back" ? "Back" : "Front"} · {format(track.width)} mm wide</span>
      <span>{length(points).toFixed(3)} mm long</span>
    </div>
    <div className="bend-workspace">
      <div className="bend-preview">
        <svg tabIndex={0} role="application" aria-label="Track preview" aria-describedby={grid + "-help"}
          viewBox={[camera.x - camera.span / 2, camera.y - camera.span / 3, camera.span, camera.span * 2 / 3].join(" ")}
          onPointerDown={start} onPointerMove={motion} onPointerUp={finish} onPointerCancel={finish} onLostPointerCapture={finish}
          onWheel={event =>
          {
            const m = event.currentTarget.getScreenCTM()!;
            zoom(event.deltaY < 0 ? 0.8 : 1.25, (event.clientX - m.e) / m.a, (event.clientY - m.f) / m.d);
          }}>
          <defs><pattern id={grid} width={spacing} height={spacing} patternUnits="userSpaceOnUse" x={-spacing / 2} y={-spacing / 2}>
            <circle cx={spacing / 2} cy={spacing / 2} r={unit * 0.85} fill="#b9eedc66" />
          </pattern></defs>
          <rect width={layout.width} height={layout.height} fill="#123d38" stroke="#80ccb0" strokeWidth={unit} />
          <rect width={layout.width} height={layout.height} fill={"url(#" + grid + ")"} />
          <Surroundings layout={layout} index={index} />
          {dirty && <polyline points={original.join(" ")} stroke="#f1faf9aa" strokeDasharray="5 4" strokeWidth={2}
            fill="none" vectorEffect="non-scaling-stroke" pointerEvents="none" />}
          <polyline points={points.join(" ")} fill="none" stroke="#59f5e3" strokeWidth={track.width} strokeLinejoin="round" strokeLinecap="round" />
          {points.slice(1).map(([x, y], i) => <line key={i} data-segment={i + 1} x1={points[i][0]} y1={points[i][1]} x2={x} y2={y}
            strokeWidth={Math.max(track.width, unit * 16)} stroke="transparent"><title>Add bend to segment {i + 1}</title></line>)}
          {points.map(([x, y], i) => i && i < points.length - 1 ?
            <circle key={i} data-bend={i} cx={x} cy={y} r={unit * (bend === i ? 7 : 6)} stroke="#10191f" strokeWidth={unit * 2}
              onContextMenu={event => { event.preventDefault(); if (!busy && !drag.current) { remove(i); } }}
              fill={bend === i ? "#ffed80" : "#f0ffff"}><title>Bend {i} · {xy([x, y])} · Right-click to delete</title></circle>
            : <rect key={i} x={x - unit * 4} y={y - unit * 4} width={unit * 8} height={unit * 8} fill="#10191f" stroke="#59f5e3" strokeWidth={unit * 2}>
              <title>Fixed endpoint · {xy([x, y])}</title></rect>)}
        </svg>
        <div className="pcb-zoom">
          <button type="button" aria-label="Zoom out" onClick={() => zoom(1.25)}>−</button>
          <button type="button" aria-label="Zoom in" onClick={() => zoom(0.8)}>+</button>
          <button type="button" onClick={() => setCamera(fit(points, track.width))}>Fit track</button>
        </div>
      </div>
      <div className="bend-tools">
        <label>Segment<select value={segment} onChange={event => setSegment(Number(event.target.value))}>
          {points.slice(1).map((_, i) => <option key={i} value={i}>Segment {i + 1} of {points.length - 1}</option>)}
        </select></label>
        <button type="button" onClick={() => add(segment)}>Add bend</button>
        <hr />
        <label>Bend<select value={bend} disabled={!bend} onChange={event => choose(points, Number(event.target.value))}>
          {!bend && <option value={0}>No bends</option>}
          {points.slice(1, -1).map((_, i) => <option key={i} value={i + 1}>Bend {i + 1} of {points.length - 2}</option>)}
        </select></label>
        <div>{["X", "Y"].map((axis, i) => <label key={axis}>{axis} (mm)
          <input type="number" step="any" disabled={!bend} value={fields[i]} onChange={event => type(i, event.target.value)} />
        </label>)}</div>
        <button type="button" disabled={!bend} onClick={() => remove()}>Delete bend</button>
        <hr />
        <label><input type="checkbox" checked={snapping} onChange={event => setSnapping(event.target.checked)} />
          Snap to grid · {format(rules.grid)} mm</label>
        <small>Typed coordinates are exact. Both endpoints stay fixed.</small>
      </div>
    </div>
    <small id={grid + "-help"}>Click a segment to add a bend. Drag a bend or use arrow keys to move it. Right-click a bend to delete it. Drag empty space to pan.</small>
  </Dialog>;
}
