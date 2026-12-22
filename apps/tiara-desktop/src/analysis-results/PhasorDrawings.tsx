import { useState, useSyncExternalStore } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { createPortal } from "react-dom";
import { DrawingPropertiesDialog, drawingName } from "./DrawingPropertiesDialog";
import { ObjectMenu as ResultObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import { dashes } from "./presentation";
import type { DrawingKind, PlotPen } from "./presentation";
import { moveDrawing, origin, subtract } from "./phasorGeometry";
import type { PhasorDrawing, VectorPoint } from "./phasorGeometry";
import type { ResultSession } from "./resultPlot";

export interface DrawingTool { kind: DrawingKind; pen: PlotPen }

interface Placement { id: number; tool: DrawingTool; pointer?: number }
interface Move
{
  id: number;
  pointer: number;
  drawing: PhasorDrawing;
  start: VectorPoint;
  delta: VectorPoint;
}

let nextDrawing = 1;
const step: Readonly<Partial<Record<string, VectorPoint>>> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] };

function DrawingShape({ drawing, project, hit = false }: { drawing: PhasorDrawing; project: (point: VectorPoint) => VectorPoint; hit?: boolean })
{
  const pen = drawing.pen;
  if (!hit && pen.lineStyle === "clear") { return null; }
  const stroke = hit ? {
    className: "phasor-drawing-hit", strokeWidth: 14, vectorEffect: "non-scaling-stroke" as const,
  } : {
    className: "phasor-drawing-stroke", strokeWidth: pen.lineWidth || 1, strokeDasharray: dashes[pen.lineStyle],
    vectorEffect: pen.lineWidth === 0 ? "non-scaling-stroke" as const : undefined,
  };
  if (drawing.kind === "line")
  {
    const points = drawing.points.map(project);
    if (points.length === 1)
    {
      return <circle cx={points[0][0]} cy={points[0][1]} r={hit ? 5 : 1} {...stroke} />;
    }
    return <polyline points={points.map(([x, y]) => `${x},${y}`).join(" ")} {...stroke} />;
  }
  const [x1, y1] = project(drawing.first);
  const [x2, y2] = project(drawing.second);
  const rx = Math.abs(x2 - x1) / 2;
  const ry = Math.abs(y2 - y1) / 2;
  if (rx === 0 && ry === 0) { return <circle cx={x1} cy={y1} r={hit ? 5 : 1} {...stroke} />; }
  if (rx === 0 || ry === 0) { return <line x1={x1} y1={y1} x2={x2} y2={y2} {...stroke} />; }
  return <ellipse cx={(x1 + x2) / 2} cy={(y1 + y2) / 2} rx={rx} ry={ry} {...stroke} />;
}

export function PhasorDrawings({ width, height, session, tool, labelsArmed, project, pointFromEvent, modelUnitsPerPixel, host, helpAvailable, finish }: {
  width: number;
  height: number;
  session: ResultSession;
  tool?: DrawingTool;
  labelsArmed: boolean;
  project: (point: VectorPoint) => VectorPoint;
  pointFromEvent: (event: PointerEvent<SVGElement>) => VectorPoint | null;
  modelUnitsPerPixel: number;
  host: () => HTMLElement | null;
  helpAvailable: boolean;
  finish?: () => void;
})
{
  const { drawings } = useSyncExternalStore(session.subscribe, session.getPhasor);
  const [placement, setPlacement] = useState<Placement | null>(null);
  const [preview, setPreview] = useState<VectorPoint | null>(null);
  const [move, setMove] = useState<Move | null>(null);
  const [editing, edit] = useState<number | null>(null);
  const [menu, setMenu] = useState<(ObjectMenuPosition & { id: number }) | null>(null);
  const active = placement?.tool === tool ? placement : null;

  function writeDrawing(id: number, drawing: PhasorDrawing)
  {
    const latest = session.getPhasor();
    session.updatePhasor({ ...latest, drawings: { ...latest.drawings, [id]: drawing } });
  }
  function removeDrawing(id: number)
  {
    const latest = session.getPhasor();
    const next = { ...latest.drawings };
    delete next[id];
    session.updatePhasor({ ...latest, drawings: next });
  }
  function finishDrawing()
  {
    setPlacement(null);
    setPreview(null);
    finish?.();
  }
  function place(event: PointerEvent<SVGRectElement>)
  {
    if (event.button !== 0 || event.shiftKey || !tool) { return; }
    const point = pointFromEvent(event);
    if (!point) { return; }
    if (active)
    {
      const line = session.getPhasor().drawings[active.id];
      if (line?.kind === "line")
      {
        const last = line.points.at(-1);
        if (line.points.length >= 3 && last?.[0] === point[0] && last[1] === point[1]) { return; }
        writeDrawing(active.id, { ...line, points: [...line.points, point] });
        setPreview(point);
      }
      return;
    }
    const id = nextDrawing++;
    if (tool.kind === "circle")
    {
      event.currentTarget.setPointerCapture(event.pointerId);
      writeDrawing(id, { kind: "circle", first: point, second: point, pen: tool.pen });
      setPlacement({ id, tool, pointer: event.pointerId });
    }
    else
    {
      writeDrawing(id, { kind: "line", points: [point], pen: tool.pen });
      setPlacement({ id, tool });
      setPreview(point);
    }
  }
  function updatePlacement(event: PointerEvent<SVGRectElement>)
  {
    if (!active) { return; }
    const point = pointFromEvent(event);
    if (!point) { return; }
    const drawing = session.getPhasor().drawings[active.id];
    if (drawing?.kind === "circle" && event.pointerId === active.pointer)
    {
      writeDrawing(active.id, { ...drawing, second: point });
    }
    else if (drawing?.kind === "line") { setPreview(point); }
  }
  function startMove(event: PointerEvent<SVGGElement>, id: number, drawing: PhasorDrawing)
  {
    if (event.button !== 0 || tool || labelsArmed) { return; }
    const start = pointFromEvent(event);
    if (!start) { return; }
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    setMove({ id, pointer: event.pointerId, drawing, start, delta: origin });
  }
  function updateMove(event: PointerEvent<SVGGElement>, commit: boolean)
  {
    if (move?.pointer !== event.pointerId) { return; }
    const point = pointFromEvent(event);
    const delta = point ? subtract(point, move.start) : move.delta;
    if (commit)
    {
      if (delta[0] !== 0 || delta[1] !== 0) { writeDrawing(move.id, moveDrawing(move.drawing, delta)); }
      setMove(null);
    }
    else { setMove({ ...move, delta }); }
  }
  function keys(event: KeyboardEvent<SVGGElement>, id: number, drawing: PhasorDrawing)
  {
    if (tool || labelsArmed) { return; }
    const direction = step[event.key];
    if (direction)
    {
      event.preventDefault();
      writeDrawing(id, moveDrawing(drawing, [direction[0] * modelUnitsPerPixel, direction[1] * modelUnitsPerPixel]));
    }
    else if (event.key === "Delete") { event.preventDefault(); removeDrawing(id); }
    else if (event.key === "Enter") { event.preventDefault(); edit(id); }
    else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
    {
      event.preventDefault();
      const { right, top } = event.currentTarget.getBoundingClientRect();
      setMenu({ id, source: event.currentTarget, x: right, y: top });
    }
  }

  const currentLine = active ? drawings[active.id] : undefined;
  const last = currentLine?.kind === "line" ? currentLine.points.at(-1) : undefined;
  const previewDrawing = last && preview && currentLine?.kind === "line" ? { ...currentLine, points: [last, preview] } : null;
  const selected = editing === null ? undefined : drawings[editing];
  const portal = menu || selected ? host() : null;
  return <g className={`phasor-drawings${labelsArmed ? " is-label-armed" : ""}`}>
    {Object.entries(drawings).map(([key, stored]) =>
    {
      if (!stored) { return null; }
      const id = Number(key);
      const drawing = move?.id === id ? moveDrawing(move.drawing, move.delta) : stored;
      return <g key={id} role="group" tabIndex={0} aria-label={`${drawingName[drawing.kind]} annotation`}
        data-drawing-kind={drawing.kind} className="phasor-drawing color-0" style={{ color: drawing.pen.color ?? undefined }}
        onPointerDown={(event) => startMove(event, id, drawing)} onPointerMove={(event) => updateMove(event, false)}
        onPointerUp={(event) => updateMove(event, true)} onLostPointerCapture={() => setMove(null)}
        onKeyDown={(event) => keys(event, id, drawing)} onDoubleClick={() => { if (!tool && !labelsArmed) { edit(id); } }}
        onContextMenu={(event) =>
        {
          event.preventDefault(); event.stopPropagation();
          setMenu({ id, source: event.currentTarget, x: event.clientX, y: event.clientY });
        }}>
        <DrawingShape drawing={drawing} project={project} hit />
        <DrawingShape drawing={drawing} project={project} />
      </g>;
    })}
    {previewDrawing && <g aria-hidden="true" className="phasor-drawing-preview color-0" style={{ color: previewDrawing.pen.color ?? undefined }}>
      <DrawingShape drawing={previewDrawing} project={project} />
    </g>}
    {tool && <rect className="phasor-drawing-target" width={width} height={height} onPointerDown={place}
      onPointerMove={updatePlacement} onPointerUp={(event) =>
      {
        if (active?.pointer === event.pointerId) { updatePlacement(event); finishDrawing(); }
      }} onLostPointerCapture={(event) => { if (active?.pointer === event.pointerId) { finishDrawing(); } }}
      onContextMenu={(event) =>
      {
        event.preventDefault(); event.stopPropagation();
        if (active?.tool.kind === "line") { finishDrawing(); }
      }} />}
    {portal && menu && createPortal(<ResultObjectMenu label="Annotation actions" position={menu}
      onClose={() => setMenu(null)} actions={[
        { label: "Properties...", run: () => edit(menu.id) },
        { label: "Delete", run: () => removeDrawing(menu.id) },
      ]} />, portal)}
    {portal && selected && editing !== null && createPortal(<DrawingPropertiesDialog kind={selected.kind} pen={selected.pen}
      helpAvailable={helpAvailable} onCancel={() => edit(null)} onAccept={(pen) =>
      {
        const latest = session.getPhasor().drawings[editing];
        if (latest) { writeDrawing(editing, { ...latest, pen }); }
        edit(null);
      }} />, portal)}
  </g>;
}
