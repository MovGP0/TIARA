import { useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent } from "react";
import type { PhasorDiagram as Diagram, PhasorVector } from "../analysis";
import type { ResultSession } from "./resultPlot";
import { add, angleArc, origin, snapVector, subtract, vectorDirection, vectorLabels, vectorStyle } from "./phasorGeometry";
import type { VectorLabelStyle, VectorPoint, VectorStyle } from "./phasorGeometry";
import { dashes } from "./presentation";
import type { DrawingKind } from "./presentation";
import { PhasorPropertiesDialog } from "./PhasorPropertiesDialog";
import { PhasorDrawings } from "./PhasorDrawings";
import type { DrawingTool } from "./PhasorDrawings";
import { ObjectMenu as ResultObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import { ResultTextLayer } from "./ResultTextLayer";
import type { DiagramText } from "./resultText";

const width = 680;
const height = 432;
const center: VectorPoint = [width / 2, height / 2];
const keyboardDirections: Record<string, VectorPoint> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] };
const number = new Intl.NumberFormat(undefined, { maximumSignificantDigits: 7 });
const phaseText = (phase: number | null) => phase === null ? "—" : `${number.format(phase)}°`;

function description(vector: PhasorVector)
{
  return `${vector.name} · ${number.format(vector.amplitude)} ${vector.unit} · ${phaseText(vector.phase)}`;
}

export function PhasorTable({ diagram, session }: { diagram: Diagram; session: ResultSession })
{
  const { styles } = useSyncExternalStore(session.subscribe, session.getPhasor);
  return <div className="run-results"><table aria-label="Phasor values">
    <thead><tr>{["Vector", "Real part", "Imaginary part", "Amplitude", "Phase", "Unit"].map((label) => <th key={label} scope="col">{label}</th>)}</tr></thead>
    <tbody>{diagram.vectors.map((vector, index) => <tr key={index}><th scope="row">{styles[index]?.name ?? vector.name}</th>
      {[vector.real, vector.imaginary, vector.amplitude].map((value, column) => <td key={column} title={String(value)}>{number.format(value)}</td>)}
      <td title={vector.phase === null ? undefined : String(vector.phase)}>{phaseText(vector.phase)}</td><td>{vector.unit}</td></tr>)}</tbody>
  </table></div>;
}

interface Drag
{
  pointer: number;
  vector: number;
  cursor: VectorPoint;
  original: VectorPoint;
  offset: VectorPoint;
  scale: number;
}

export interface PhasorTools
{
  helpAvailable: boolean;
  autoLabel?: VectorLabelStyle;
  onLabelled?: () => void;
  drawing?: DrawingTool;
  armDrawing?: (kind: DrawingKind) => void;
  finishDrawing?: () => void;
}

export function PhasorDiagram({ diagram, session, penWidth = 0, tools, text }: {
  diagram: Diagram; session: ResultSession; penWidth?: number; tools?: PhasorTools; text?: DiagramText;
})
{
  const presentation = useSyncExternalStore(session.subscribe, session.getPhasor);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [inspected, inspect] = useState<number | null>(null);
  const [editing, setEditing] = useState<number | null>(null);
  const [menu, setMenu] = useState<(ObjectMenuPosition & { index: number }) | null>(null);
  const [canvasMenu, setCanvasMenu] = useState<ObjectMenuPosition | null>(null);
  const figure = useRef<HTMLElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  const marker = useId();
  const [pixelsPerUnit, setPixelsPerUnit] = useState(1);
  useLayoutEffect(() =>
  {
    const node = svg.current;
    if (!node) { return; }
    const measure = () =>
    {
      const matrix = node.getScreenCTM();
      if (matrix && matrix.a > 0) { setPixelsPerUnit(matrix.a); }
    };
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, []);
  const normalization = diagram.vectors.reduce((largest, vector) => Math.max(largest, vector.amplitude), 0) || 1;
  const vectors = diagram.vectors.map((vector, index) =>
  {
    const direction = vectorDirection(vector, normalization);
    const start = index === drag?.vector ? drag.offset : presentation.offsets[index] ?? origin;
    const style = presentation.styles[index] ?? vectorStyle(vector, penWidth);
    return { ...vector, name: style.name, style, direction, start, end: add(start, direction) };
  });
  const span = (dimension: 0 | 1) => vectors.reduce((largest, { start, end }) => Math.max(largest, Math.abs(start[dimension]), Math.abs(end[dimension])), 1);
  const scale = drag?.scale ?? Math.min(290 / span(0), 172 / span(1));
  const project = ([x, y]: VectorPoint): VectorPoint => [center[0] + x * scale, center[1] - y * scale];
  const labels = vectors.map(description);
  function localPoint(event: PointerEvent): VectorPoint | null
  {
    const matrix = svg.current?.getScreenCTM();
    if (!matrix) { return null; }
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    return [point.x, -point.y];
  }
  function planePoint(event: PointerEvent): VectorPoint | null
  {
    const point = localPoint(event);
    return point ? [(point[0] - center[0]) / scale, (point[1] + center[1]) / scale] : null;
  }
  function startDrag(event: PointerEvent<SVGGElement>, index: number)
  {
    if (event.button !== 0 || drag || tools?.drawing) { return; }
    const cursor = localPoint(event);
    if (!cursor) { return; }
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    const original = presentation.offsets[index] ?? origin;
    setDrag({ pointer: event.pointerId, vector: index, cursor, original, offset: original, scale });
  }
  function offsetAt(event: PointerEvent, move: Drag)
  {
    const cursor = localPoint(event);
    if (!cursor) { return move.offset; }
    const [dx, dy] = subtract(cursor, move.cursor);
    if (Math.hypot(dx, dy) * pixelsPerUnit < 3) { return move.original; }
    const offset = add(move.original, [dx / move.scale, dy / move.scale]);
    const direction = vectors[move.vector].direction;
    const targets = [origin, ...vectors.flatMap(({ start, end }, at) => at === move.vector ? [] : [start, end])];
    return snapVector(offset, direction, targets, 12 / move.scale);
  }
  function moveDrag(event: PointerEvent<SVGGElement>)
  {
    if (drag?.pointer === event.pointerId) { setDrag({ ...drag, offset: offsetAt(event, drag) }); }
  }
  function changeOffset(vector: number, offset: VectorPoint)
  {
    session.updatePhasor({ ...presentation, offsets: { ...presentation.offsets, [vector]: offset } });
  }
  function finishDrag(event: PointerEvent<SVGGElement>)
  {
    if (drag?.pointer !== event.pointerId) { return; }
    changeOffset(drag.vector, offsetAt(event, drag));
    setDrag(null);
  }
  function moveWithKeys(event: KeyboardEvent<SVGGElement>, index: number)
  {
    if (tools?.drawing) { return; }
    if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
    {
      const bounds = event.currentTarget.getBoundingClientRect();
      event.preventDefault();
      setMenu({ source: event.currentTarget, index, x: bounds.right, y: bounds.top });
      return;
    }
    if (event.key === "Enter")
    {
      event.preventDefault();
      if (tools?.autoLabel) { applyLabel(index, tools.autoLabel); }
      else { setEditing(index); }
      return;
    }
    const direction = keyboardDirections[event.key];
    if (!direction && event.key !== "Home") { return; }
    event.preventDefault();
    const [x, y] = direction ?? origin;
    changeOffset(index, direction ? add(vectors[index].start, [x * 8 / scale, y * 8 / scale]) : origin);
  }
  function applyLabel(index: number, format: VectorLabelStyle)
  {
    session.updatePhasor(vectorLabels(session.getPhasor(), diagram.vectors, [index], format));
    tools?.onLabelled?.();
  }
  function openContextMenu(event: MouseEvent<SVGGElement>, index: number)
  {
    event.preventDefault();
    event.stopPropagation();
    setMenu({ source: event.currentTarget, index, x: event.clientX, y: event.clientY });
  }
  function applyStyle(index: number, value: VectorStyle)
  {
    const latest = session.getPhasor();
    session.updatePhasor({ ...latest, styles: { ...latest.styles, [index]: value } });
    setEditing(null);
  }
  const drawingHint = tools?.drawing?.kind === "line" ? "Click to place vertices. Right-click or press Escape to finish."
    : tools?.drawing?.kind === "circle" ? "Drag between opposite corners." : null;
  return <figure ref={figure} className="phasor-figure" aria-label="Phasor Diagram">
    <svg ref={svg} className={`phasor-diagram result-canvas${tools?.autoLabel ? " is-auto-labelling" : ""}`} viewBox={`0 0 ${width} ${height}`} aria-label="Complex phasor vectors" tabIndex={0} data-result-canvas
      onContextMenu={(event) =>
      {
        if (tools?.drawing || tools?.autoLabel || (!tools?.armDrawing && !text?.tools?.open)) { return; }
        event.preventDefault();
        setCanvasMenu({ source: event.currentTarget, x: event.clientX, y: event.clientY });
      }}
      onKeyDown={(event) =>
      {
        if (event.target !== event.currentTarget || tools?.drawing || tools?.autoLabel || (!tools?.armDrawing && !text?.tools?.open)) { return; }
        if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
        {
          event.preventDefault();
          const { left, top } = event.currentTarget.getBoundingClientRect();
          setCanvasMenu({ source: event.currentTarget, x: left, y: top });
        }
      }}>
      <defs>{(["open", "closed"] as const).map((head) => <marker key={head} id={`${marker}-${head}`} viewBox="-1 -1 12 12" refX="10" refY="5" markerWidth="12" markerHeight="12" orient="auto" markerUnits="userSpaceOnUse">
        <path d={head === "closed" ? "M0 2 L10 5 0 8 Z" : "M0 2 L10 5 0 8"} fill="none" stroke="context-stroke" />
      </marker>)}</defs>
      {presentation.showAxes && <g aria-label="Complex axes" className="phasor-axes">
        <line x1="20" y1={center[1]} x2={width - 20} y2={center[1]} /><line x1={center[0]} y1="20" x2={center[0]} y2={height - 20} />
        <text x={width - 22} y={center[1] - 13} textAnchor="end">Real part</text><text x={center[0] + 8} y="25">Imaginary part</text>
        {[-1, -0.5, 0.5, 1].map((tick) =>
        {
          const [x, y] = project([tick, tick]);
          const label = number.format(tick * normalization);
          return <g key={tick}><line x1={x} y1={center[1] - 4} x2={x} y2={center[1] + 4} /><text x={x} y={center[1] + 17} textAnchor="middle">{label}</text>
            <line x1={center[0] - 4} y1={y} x2={center[0] + 4} y2={y} /><text x={center[0] - 9} y={y + 4} textAnchor="end">{label}</text></g>;
        })}
      </g>}
      {vectors.map(({ start, end, name, style }, index) =>
      {
        const arc = style.arc;
        if (arc.target === null) { return null; }
        const other = vectors[arc.target];
        if (!other) { return null; }
        const geometry = angleArc([project(start), project(end)], [project(other.start), project(other.end)], pixelsPerUnit, arc);
        if (!geometry) { return null; }
        const degrees = `${number.format(geometry.degrees)}°`;
        return <g key={index} data-vector-arc={index} role="img" aria-label={`${name} to ${other.name}, ${degrees}`}
            className={`phasor-arc color-${index % 8}`} style={{ color: style.color ?? undefined }}>
          <path d={geometry.path} /><text textAnchor="middle" dominantBaseline="middle" x={geometry.label[0]} y={geometry.label[1]}>{degrees}</text>
        </g>;
      })}
      {vectors.map(({ start, end, amplitude, name, style }, index) =>
      {
        const [x1, y1] = project(start);
        const [x2, y2] = project(end);
        const label = presentation.labels[index];
        const head = style.head === "current" ? "closed" : "open";
        return <g key={index} data-vector-index={index} role="group" tabIndex={0} aria-label={labels[index]}
          className={`phasor-vector color-${index % 8}`} style={{ color: style.color ?? undefined }} onPointerEnter={() => inspect(index)} onPointerLeave={() => inspect(null)}
          onFocus={() => inspect(index)} onBlur={() => inspect(null)} onPointerDown={(event) => { if (!tools?.autoLabel) { startDrag(event, index); } }}
          onPointerMove={moveDrag} onPointerUp={finishDrag} onLostPointerCapture={() => setDrag(null)}
          onClick={(event) => { if (tools?.autoLabel && !event.shiftKey) { applyLabel(index, tools.autoLabel); } }}
          onDoubleClick={() => { if (!tools?.autoLabel) { setEditing(index); } }}
          onContextMenu={(event) => openContextMenu(event, index)} onKeyDown={(event) => moveWithKeys(event, index)}>
          <title>{labels[index]}</title>
          <line className="phasor-hit-target" x1={x1} y1={y1} x2={x2} y2={y2} />
          {style.lineStyle !== "clear" && (amplitude === 0 ? <circle className="phasor-dot" cx={x1} cy={y1} r="5" />
            : <line className="phasor-stroke" x1={x1} y1={y1} x2={x2} y2={y2} strokeWidth={style.lineWidth || 1}
              strokeDasharray={dashes[style.lineStyle]} vectorEffect={style.lineWidth === 0 ? "non-scaling-stroke" : undefined}
              markerEnd={style.head === "none" ? undefined : `url(#${marker}-${head})`} />)}
          {label ? <text className="phasor-value-label" x={(x1 + x2) / 2 + 8} y={(y1 + y2) / 2 - 8}>{label}</text>
            : <text x={x2 + 8} y={y2 - 7}>{name}</text>}
        </g>;
      })}
      <PhasorDrawings width={width} height={height} session={session} tool={tools?.drawing} labelsArmed={!!tools?.autoLabel}
        project={project} pointFromEvent={planePoint} modelUnitsPerPixel={1 / (scale * pixelsPerUnit)}
        host={() => figure.current} helpAvailable={!!tools?.helpAvailable} finish={tools?.finishDrawing} />
      {text && <ResultTextLayer {...text} width={width} height={height} />}
    </svg>
    <figcaption className="phasor-readout" role="status">{drawingHint ?? (tools?.autoLabel ? "Select a vector to label." : inspected === null
      ? `${number.format(diagram.frequency)} Hz · ${diagram.basis === "sine" ? "Sine" : "Cosine"} basis`
      : labels[inspected])}</figcaption>
    {menu && <ResultObjectMenu label="Vector actions" position={menu}
      onClose={() => setMenu(null)} actions={[{ label: "Properties...", run: () => setEditing(menu.index) }]} />}
    {canvasMenu && <ResultObjectMenu label="Diagram drawing tools" position={canvasMenu}
      onClose={() => setCanvasMenu(null)} actions={[
        ...(tools?.armDrawing ? [{ label: "Line", run: () => tools.armDrawing?.("line") },
          { label: "Circle", run: () => tools.armDrawing?.("circle") }] : []),
        ...(text?.tools?.open ? [{ label: "Text...", run: text.tools.open }] : []),
      ]} />}
    {editing !== null && <PhasorPropertiesDialog index={editing} presentation={vectors[editing].style} names={vectors.map(({ name }) => name)}
      helpAvailable={!!tools?.helpAvailable} onCancel={() => setEditing(null)} onSubmit={(value) => applyStyle(editing, value)} />}
  </figure>;
}
