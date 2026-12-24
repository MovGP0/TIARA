import { useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { createPortal } from "react-dom";
import { ObjectMenu as ResultObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import { ResultTextFigure } from "./ResultTextFigure";
import type { ResultTextAnnotation, ResultTextContent, ResultTextPoint, ResultTextTools } from "./resultText";

interface Move
{
  pointer: number;
  id: number;
  from: ResultTextPoint;
  original: ResultTextPoint;
  current: ResultTextPoint;
}

const directions: Readonly<Partial<Record<string, ResultTextPoint>>> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
const clamp = (value: number) => Math.min(1, Math.max(0, value));

interface Projection
{
  x: (value: number) => number;
  y: (value: number) => number;
  dataAt?: (x: number, y: number) => ResultTextPoint;
}

export function ResultTextLayer({ annotations, width, height, tools, projection }: {
  projection?: Projection;
  annotations: readonly ResultTextAnnotation[];
  width: number;
  height: number;
  tools?: ResultTextTools;
})
{
  const [preview, setPreview] = useState<{ draft: ResultTextContent; point: ResultTextPoint } | null>(null);
  const [move, setMove] = useState<Move | null>(null);
  const [menu, setMenu] = useState<(ObjectMenuPosition & { annotation: ResultTextAnnotation }) | null>(null);
  const pending = tools?.pending;
  function project([x, y]: ResultTextPoint) { return `translate(${x * width} ${y * height})`; }
  function coordinates([x, y]: ResultTextPoint): ResultTextPoint | null
  {
    if (!projection) { return null; }
    const px = projection.x(x); const py = projection.y(y);
    return Number.isFinite(px) && Number.isFinite(py) ? [px / width, py / height] : null;
  }
  function commitMove(id: number, position: ResultTextPoint)
  {
    if (annotations.find(item => item.id === id)?.curvePosition)
    {
      const data = projection?.dataAt?.(position[0] * width, position[1] * height);
      if (data?.every(Number.isFinite)) { tools?.move(id, data); }
    }
    else { tools?.move(id, position); }
  }
  function point(event: PointerEvent<SVGElement>): ResultTextPoint | null
  {
    const transform = event.currentTarget.ownerSVGElement?.getScreenCTM();
    if (!transform) { return null; }
    const cursor = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
    return Number.isFinite(cursor.x) && Number.isFinite(cursor.y) ? [cursor.x / width, cursor.y / height] : null;
  }
  function beginMove(event: PointerEvent<SVGGElement>, annotation: ResultTextAnnotation)
  {
    if (!tools || pending || event.button !== 0 || move) { return; }
    if (tools.pointer)
    {
      event.stopPropagation();
      if (tools.pointer.id === undefined) { tools.pointer.choose(annotation.id); }
      return;
    }
    const from = point(event);
    if (!from) { return; }
    event.stopPropagation();
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    setMove({ pointer: event.pointerId, id: annotation.id, from, original: annotation.position, current: annotation.position });
  }
  function moveText(event: PointerEvent<SVGGElement>, commit: boolean)
  {
    if (!move || !tools || move.pointer !== event.pointerId) { return; }
    event.stopPropagation();
    const target = point(event);
    const current: ResultTextPoint = target
      ? [clamp(move.original[0] + target[0] - move.from[0]), clamp(move.original[1] + target[1] - move.from[1])]
      : move.current;
    if (commit)
    {
      if (current[0] !== move.original[0] || current[1] !== move.original[1]) { commitMove(move.id, current); }
      setMove(null);
    }
    else { setMove({ ...move, current }); }
  }
  function keys(event: KeyboardEvent<SVGGElement>, annotation: ResultTextAnnotation)
  {
    if (!tools || pending) { return; }
    if (tools.pointer)
    {
      if (event.key === "Enter" && tools.pointer.id === undefined) { event.preventDefault(); tools.pointer.choose(annotation.id); }
      return;
    }
    const direction = directions[event.key];
    if (direction)
    {
      event.preventDefault();
      const { a, d } = event.currentTarget.ownerSVGElement?.getScreenCTM() ?? { a: 1, d: 1 };
      commitMove(annotation.id, [clamp(annotation.position[0] + direction[0] / (width * Math.abs(a || 1))),
        clamp(annotation.position[1] + direction[1] / (height * Math.abs(d || 1)))]);
    }
    else if (event.key === "Enter") { event.preventDefault(); tools.edit(annotation); }
    else if (event.key === "Delete") { event.preventDefault(); tools.remove(annotation.id); }
    else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
    {
      event.preventDefault();
      const { right, top } = event.currentTarget.getBoundingClientRect();
      setMenu({ annotation, source: event.currentTarget, x: right, y: top });
    }
  }
  const host = menu?.source.closest(".results-window");
  return <g className="result-text-layer">
    {annotations.map((item) =>
    {
      const position = item.curvePosition ? coordinates(item.position) : item.position;
      if (!position) { return null; }
      const annotation = { ...item, position };
      const origin = move?.id === item.id ? move.current : position;
      const end = item.pointTo && coordinates(item.pointTo);
      return <g key={annotation.id} role="group" aria-label="Text annotation" tabIndex={tools ? 0 : undefined}
        className={tools ? "result-text-object" : "result-text-static"} transform={project(origin)}
        onPointerDown={(event) => beginMove(event, annotation)} onPointerMove={(event) => moveText(event, false)}
        onPointerUp={(event) => moveText(event, true)} onLostPointerCapture={() => setMove(null)}
        onKeyDown={(event) => keys(event, annotation)} onDoubleClick={(event) =>
        {
          if (tools && !tools.pointer) { event.stopPropagation(); tools.edit(annotation); }
        }} onContextMenu={(event) =>
        {
          if (!tools || tools.pointer) { return; }
          event.preventDefault(); event.stopPropagation();
          setMenu({ annotation, source: event.currentTarget, x: event.clientX, y: event.clientY });
        }}>
        <title>{annotation.body}</title>
        <ResultTextFigure text={annotation} leader={end ? [(end[0] - origin[0]) * width, (end[1] - origin[1]) * height] : undefined} />
      </g>;
    })}
    {pending && preview?.draft === pending && <g aria-hidden="true" data-result-text-preview transform={project(preview.point)}>
      <ResultTextFigure text={pending} outline />
    </g>}
    {pending && <rect data-result-text-placement className="result-text-overlay" width={width} height={height}
      onPointerMove={(event) =>
      {
        const cursor = point(event);
        if (cursor) { setPreview({ draft: pending, point: cursor }); }
      }}
      onPointerLeave={() => setPreview(null)}
      onPointerDown={(event) =>
      {
        event.stopPropagation();
        if (!tools || event.button !== 0 || event.shiftKey) { return; }
        const cursor = point(event);
        if (cursor) { tools.place([clamp(cursor[0]), clamp(cursor[1])]); setPreview(null); }
      }}
      onContextMenu={(event) => { event.stopPropagation(); event.preventDefault(); }} />}
    {host && menu && tools && createPortal(<ResultObjectMenu label="Text actions" position={menu} onClose={() => setMenu(null)} actions={[
      { label: "Properties...", run: () => tools.edit(menu.annotation) },
      { label: "Delete", run: () => tools.remove(menu.annotation.id) },
    ]} />, host)}
  </g>;
}
