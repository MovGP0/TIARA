import { useState } from "react";
import type { PointerEvent } from "react";
import { createPortal } from "react-dom";
import { ObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import type { SavedFigure } from "../analysis";
import { DrawingPropertiesDialog, drawingName } from "./DrawingPropertiesDialog";
import { DrawingShape } from "./DrawingShape";
import { asShape, geometry, translate, vertices } from "./curveDrawing";
import type { DrawingEdit } from "./curveDrawing";
import type { DrawingTool } from "./PhasorDrawings";
import type { VectorPoint } from "./phasorGeometry";

export interface CurveDrawingTools
{
  tool?: DrawingTool;
  firstPlot: boolean;
  activeRow?: number;
  start: (row: number) => void;
  helpAvailable: boolean;
  host: () => HTMLElement | null;
  commit: (edit: DrawingEdit) => void;
  cancel: () => void;
  error: (message: string) => void;
}
interface Props
{
  tools: CurveDrawingTools;
  figures?: SavedFigure[];
  row: number;
  anchor?: number;
  visible: Set<number>;
  x: (value: number) => number;
  y: (value: number) => number;
  dataAt: (x: number, y: number) => VectorPoint;
}
interface Placement
{
  tool: DrawingTool;
  anchor?: number;
  points: VectorPoint[];
  preview: VectorPoint;
  pointer?: number;
}
interface Move
{
  index: number;
  pointer: number;
  start: VectorPoint;
  delta: VectorPoint;
  vertex?: number;
}

const steps: Partial<Record<string, VectorPoint>> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
const identity = (point: VectorPoint) => point;

function position(event: PointerEvent<SVGElement>): VectorPoint
{
  const matrix = event.currentTarget.ownerSVGElement!.getScreenCTM()!.inverse();
  const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix);
  return [point.x, point.y];
}

function distance(event: PointerEvent<SVGElement>, start: VectorPoint): VectorPoint
{
  const [x, y] = position(event);
  return [x - start[0], y - start[1]];
}

export function CurveDrawings({ tools, figures = [], row, anchor, visible, x, y, dataAt }: Props)
{
  const { tool, commit, cancel } = tools;
  const [pending, setPending] = useState<Placement>();
  const [move, setMove] = useState<Move>();
  const [focused, focus] = useState<number>();
  const [editing, edit] = useState<number>();
  const [menu, setMenu] = useState<(ObjectMenuPosition & { index: number })>();
  const placement = pending?.tool === tool ? pending : undefined;
  if (tool && tools.activeRow !== undefined && tools.activeRow !== row) { return null; }

  function accept(points: VectorPoint[])
  {
    if (!placement || points.length < 2) { cancel(); return; }
    const { anchor, tool: { pen, kind } } = placement;
    try { commit({ type: "insert", drawing: { kind, pen, anchor, ...geometry(points, anchor, dataAt) } }); }
    catch (error) { tools.error(String(error)); }
    setPending(undefined);
    cancel();
  }
  function place(event: PointerEvent<SVGRectElement>)
  {
    event.stopPropagation();
    if (event.button !== 0 || !tool || event.shiftKey) { return; }
    if (anchor === undefined && !placement && (!tools.firstPlot || row !== 0))
    {
      tools.error("Select a visible curve to draw on this diagram or row.");
      return;
    }
    const point = position(event);
    if (placement)
    {
      const last = placement.points.at(-1)!;
      if (tool.kind === "line" && (last[0] !== point[0] || last[1] !== point[1]))
      {
        setPending({ ...placement, points: [...placement.points, point], preview: point });
      }
      return;
    }
    tools.start(row);
    const pointer = tool.kind === "circle" ? event.pointerId : undefined;
    if (pointer !== undefined) { event.currentTarget.setPointerCapture(pointer); }
    setPending({ tool, points: [point], preview: point, anchor, pointer });
  }
  function shifted(index: number, points: VectorPoint[], vertex?: number)
  {
    const figure = figures[index];
    try { commit({ type: "move", index, ...geometry(points, figure.anchor, dataAt, figure, vertex) }); }
    catch (error) { tools.error(String(error)); }
  }
  const selected = editing === undefined ? undefined : figures[editing];
  const host = menu || selected ? tools.host() : null;
  return <g className="curve-drawing-interactions" onDoubleClick={e => e.stopPropagation()}
    onPointerDown={e => e.stopPropagation()} onPointerCancel={() => { setMove(undefined); setPending(undefined); cancel(); }}>
    {!tool && figures.map((figure, index) =>
    {
      if (figure.anchor === undefined ? row !== 0 : !visible.has(figure.anchor)) { return null; }
      const screen = vertices(figure).map(([a, b]): VectorPoint => figure.anchor === undefined ? [880 * a, 400 * b] : [x(a), y(b)]);
      if (screen.some(point => !point.every(Number.isFinite))) { return null; }
      const moving = move?.index === index;
      const points = moving ? translate(screen, move.delta, move.vertex) : screen;
      const shape = asShape(figure.kind, figure.pen, points);
      return <g key={figure.objectIndex} role="group" aria-label={drawingName[figure.kind] + " drawing"} tabIndex={0}
        className="phasor-drawing" data-edit-figure={index} style={{ color: figure.pen.color ?? undefined }}
        onFocus={() => focus(index)} onBlur={() => focus(undefined)}
        onPointerDown={event =>
        {
          if (event.button !== 0) { return; }
          const vertex = (event.target as SVGElement).dataset.vertex;
          event.preventDefault();
          event.currentTarget.focus();
          // A modal can restore DOM focus without dispatching a new React focus event.
          focus(index);
          event.currentTarget.setPointerCapture(event.pointerId);
          setMove({ index, pointer: event.pointerId, start: position(event), delta: [0, 0], vertex: vertex === undefined ? undefined : Number(vertex) });
        }}
        onPointerMove={event =>
        {
          if (moving && event.pointerId === move.pointer) { setMove({ ...move, delta: distance(event, move.start) }); }
        }}
        onPointerUp={event =>
        {
          if (!moving || event.pointerId !== move.pointer) { return; }
          const delta = distance(event, move.start);
          setMove(undefined);
          if (delta[0] || delta[1]) { shifted(index, translate(screen, delta, move.vertex), move.vertex); }
        }}
        onLostPointerCapture={() => setMove(undefined)}
        onDoubleClick={() => edit(index)}
        onContextMenu={event =>
        {
          event.stopPropagation(); event.preventDefault();
          setMenu({ index, source: event.currentTarget, x: event.clientX, y: event.clientY });
        }}
        onKeyDown={event =>
        {
          const step = steps[event.key];
          if (step) { shifted(index, translate(screen, step)); }
          else if (event.key === "Escape") { setMove(undefined); event.currentTarget.blur(); }
          else if (event.key === "Delete") { commit({ type: "delete", index }); }
          else if (event.key === "Enter") { edit(index); }
          else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
          {
            const { right, top } = event.currentTarget.getBoundingClientRect();
            setMenu({ index, source: event.currentTarget, x: right, y: top });
          }
          else { return; }
          event.preventDefault(); event.stopPropagation();
        }}>
        <DrawingShape drawing={shape} project={identity} hit />
        {moving && <DrawingShape drawing={shape} project={identity} />}
        {focused === index && points.map(([cx, cy], vertex) =>
          <circle key={vertex} data-vertex={vertex} cx={cx} cy={cy} r={4} fill="white" stroke="currentColor" cursor="move" />)}
      </g>;
    })}
    {placement && <g className="phasor-drawing-preview" style={{ color: placement.tool.pen.color ?? undefined }}>
      <DrawingShape drawing={asShape(placement.tool.kind, placement.tool.pen, [...placement.points, placement.preview])} project={identity} />
    </g>}
    {tool && <rect className="phasor-drawing-target" data-curve-drawing-tool={tool.kind} width="880" height="400" onPointerDown={place}
      onPointerMove={event =>
      {
        if (placement && (placement.pointer === undefined || placement.pointer === event.pointerId))
        { setPending({ ...placement, preview: position(event) }); }
      }}
      onPointerUp={event =>
      {
        if (placement?.pointer !== event.pointerId || !placement) { return; }
        const end = position(event);
        const first = placement.points[0];
        accept(end[0] === first[0] && end[1] === first[1] ? [] : [first, end]);
      }}
      onLostPointerCapture={event => { if (placement?.pointer === event.pointerId) { setPending(undefined); } }}
      onDoubleClick={() => { if (placement && tool.kind === "line") { accept(placement.points); } }}
      onContextMenu={event =>
      {
        event.preventDefault(); event.stopPropagation();
        if (placement && tool.kind === "line") { accept(placement.points); } else { cancel(); }
      }} />}
    {host && menu && createPortal(<ObjectMenu label="Annotation actions" position={menu} onClose={() => setMenu(undefined)}
      actions={[{ label: "Properties...", run: () => edit(menu.index) }, { label: "Delete", run: () => commit({ type: "delete", index: menu.index }) }]} />, host)}
    {host && selected && editing !== undefined && createPortal(<DrawingPropertiesDialog kind={selected.kind} pen={selected.pen}
      helpAvailable={tools.helpAvailable} onCancel={() => edit(undefined)} onAccept={pen => { commit({ type: "pen", index: editing, pen }); edit(undefined); }} />, host)}
  </g>;
}
