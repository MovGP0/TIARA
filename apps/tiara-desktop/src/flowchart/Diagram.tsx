import { useId, useLayoutEffect, useMemo, useRef, useState, type PointerEvent } from "react";
import type { BlockSpec, FlowAction, FlowBlock, FlowView } from "./bridge";
import { caption, description, names } from "./blocks";

type XY = { x: number; y: number };
type Camera = XY & { scale: number };
type Drag = { pointer: number; start: XY; block?: FlowBlock; camera: Camera };

function frame(view: FlowView, width: number, height: number) {
  let left = Infinity, right = -Infinity, top = Infinity, bottom = -Infinity;
  function include(x: number, y: number) {
    left = Math.min(left, x); right = Math.max(right, x);
    top = Math.min(top, y); bottom = Math.max(bottom, y);
  }
  for (const block of view.blocks) {
    include(block.x - 80, block.y - 36);
    include(block.x + 80, block.y + 36);
  }
  for (const item of [...view.blocks, ...view.connections]) {
    for (const path of item.paths) { for (const [x, y] of path) { include(x, y); } }
  }
  if (!Number.isFinite(left)) { return { x: 0, y: 0, scale: 1 }; }
  const scale = Math.min(1.45, Math.max(1, width - 72) / (right - left + 40),
    Math.max(1, height - 90) / (bottom - top + 44));
  return { x: (left + right) / 2, y: (top + bottom) / 2, scale };
}

const snap = (n: number) => Math.round(n / 10) * 10;
const points = (line: number[][]) => line.map(p => p.join(",")).join(" ");

function shape(block: FlowBlock) {
  const [outline, ...pins] = block.paths;
  const title = caption(block);
  const label = block.userLabel;
  return <>
    {outline?.length ? <polygon points={points(outline)} /> :
      <rect x={block.x - 80} y={block.y - 30} width={160} height={60} rx={8} />}
    {pins.map((path, i) => <polyline key={i} points={points(path)} />)}
    <text x={block.x} y={block.y + (label ? 8 : 0)}>{title.length > 21 ? title.slice(0, 20) + "…" : title}</text>
    {label && <text className="fc-label" x={block.x} y={block.y - 9}>{label.length > 24 ? label.slice(0, 23) + "…" : label}</text>}
    {(block.kind === "testBit" || block.kind === "compare") && <>
      <text className="fc-label" x={block.x + 89} y={block.y - 10}>Yes</text>
      <text className="fc-label" x={block.x + 17} y={block.y + 40}>No</text>
    </>}
  </>;
}

interface Props {
  view: FlowView;
  selected?: FlowBlock;
  select: (id?: number) => void;
  place: BlockSpec | null;
  locked: boolean;
  movable: boolean;
  run: (action: FlowAction) => void;
}

export function Diagram({ view, selected, select, place, locked, movable, run }: Props) {
  const id = useId();
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<Drag | null>(null);
  const [preview, setPreview] = useState<XY & { id: number }>();
  const [size, setSize] = useState({ w: 1, h: 1 });
  const [camera, setCamera] = useState<Camera>();
  const fit = useMemo(() => frame(view, size.w, size.h), [view, size]);
  const current = camera ?? fit;
  const { x, y, scale } = current;
  const ox = size.w / 2 - x * scale;
  const oy = size.h / 2 - y * scale;
  const blocks = useMemo(() => new Map(view.blocks.map(b => [b.id, b])), [view.blocks]);

  useLayoutEffect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const { width: w, height: h } = entry.contentRect;
      if (w && h) { setSize({ w, h }); }
    });
    observer.observe(svg.current!);
    return () => observer.disconnect();
  }, []);
  function zoom(factor: number, dx = 0, dy = 0) {
    const next = Math.max(fit.scale / 4, Math.min(6, scale * factor));
    setCamera({ x: x + dx * (1 / scale - 1 / next), y: y + dy * (1 / scale - 1 / next), scale: next });
  }
  function pointerDown(event: PointerEvent<SVGSVGElement>) {
    if (event.button !== 0 || drag.current || !event.isPrimary) { return; }
    const root = event.currentTarget;
    if (event.isTrusted) { root.focus(); }
    if (place && !locked) {
      const bounds = root.getBoundingClientRect();
      run({ type: "add", block: place, x: snap((event.clientX - bounds.left - ox) / scale),
        y: snap((event.clientY - bounds.top - oy) / scale) });
      return;
    }
    const target = (event.target as Element).closest("[data-flow-id]");
    const block = !locked && target ? blocks.get(Number(target.getAttribute("data-flow-id"))) : undefined;
    // Opening the inspector resizes the canvas. Wait until pointer-up
    // so the dragged block stays under the pointer for the whole gesture.
    drag.current = { pointer: event.pointerId, start: { x: event.clientX, y: event.clientY }, block, camera: current };
    // A detached view captures its own pointer before forwarding the gesture.
    if (event.isTrusted) { root.setPointerCapture(event.pointerId); }
  }
  function pointerMove(event: PointerEvent<SVGSVGElement>) {
    const op = drag.current;
    if (!op || op.pointer !== event.pointerId) { return; }
    const dx = (event.clientX - op.start.x) / op.camera.scale;
    const dy = (event.clientY - op.start.y) / op.camera.scale;
    if (op.block) {
      if (movable) { setPreview({ id: op.block.id, x: snap(dx), y: snap(dy) }); }
    } else {
      setCamera({ x: op.camera.x - dx, y: op.camera.y - dy, scale: op.camera.scale });
    }
  }
  function finish(event: PointerEvent<SVGSVGElement>, accept: boolean) {
    const op = drag.current;
    if (!op || op.pointer !== event.pointerId) { return; }
    drag.current = null;
    setPreview(undefined);
    if (!accept || locked) { return; }
    if (!op.block) {
      if (event.clientX === op.start.x && event.clientY === op.start.y) { select(); }
      return;
    }
    const dx = snap((event.clientX - op.start.x) / op.camera.scale);
    const dy = snap((event.clientY - op.start.y) / op.camera.scale);
    if (movable && (dx || dy)) {
      setCamera(op.camera);
      run({ type: "move", id: op.block.id, x: op.block.x + dx, y: op.block.y + dy });
    } else {
      select(op.block.id);
    }
  }

  return <div className="fc-stage" data-place={place?.kind} data-drag={preview && "true"}>
    <svg ref={svg} role="group" aria-label="Flowchart canvas" tabIndex={0}
      onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={event => finish(event, true)}
      onLostPointerCapture={event => finish(event, false)} onPointerCancel={event => finish(event, false)}
      onWheel={event => {
        if (drag.current) { return; }
        const rect = event.currentTarget.getBoundingClientRect();
        zoom(event.deltaY < 0 ? 1.15 : 1 / 1.15, event.clientX - rect.left - size.w / 2, event.clientY - rect.top - size.h / 2);
      }}
      onKeyDown={event => {
        if (event.ctrlKey || event.metaKey || event.altKey) { return; }
        if (event.key === "Escape") { drag.current = null; setPreview(undefined); }
        if (event.key === "Enter" && place && !locked) {
          run({ type: "add", block: place, x: snap(x), y: snap(y) });
        }
        if (!selected || locked || !movable || place || drag.current) { return; }
        const focused = (event.target as Element).closest("[data-flow-id]");
        if (focused && focused.getAttribute("data-flow-id") !== String(selected.id)) { return; }
        if (event.key === "Delete" && !event.repeat) {
          event.preventDefault();
          run({ type: "delete", id: selected.id });
        }
        if (!event.key.startsWith("Arrow")) { return; }
        event.preventDefault();
        const step = event.shiftKey ? 40 : 10;
        const dx = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
        const dy = event.key === "ArrowUp" ? -step : event.key === "ArrowDown" ? step : 0;
        setCamera(current);
        run({ type: "move", id: selected.id, x: selected.x + dx, y: selected.y + dy });
      }}>
      <defs>
        <pattern id={id} width={20} height={20} patternUnits="userSpaceOnUse" x={ox % 20} y={oy % 20}>
          <circle cx={1} cy={1} r={0.85} fill="var(--grid)" />
        </pattern>
        <marker id={id + "-arrow"} markerWidth="7" markerHeight="7" refX="6" refY="3" orient="auto">
          <path d="M0 0L6 3L0 6Z" fill="var(--muted)" />
        </marker>
      </defs>
      <rect width="100%" height="100%" fill={"url(#" + id + ")"} />
      <g transform={`translate(${ox} ${oy}) scale(${scale})`}>
        {view.connections.map(c => {
          const source = blocks.get(c.source);
          const dest = blocks.get(c.destination);
          if (!source || !dest) { return null; }
          return <g className="fc-edge" key={c.source + "-" + c.branch}
            data-linked={selected?.id === source.id || selected?.id === dest.id || undefined}>
            <title>{description(source)} → {description(dest)}</title>
            {c.paths.length ? c.paths.map((path, i) => <polyline key={i} points={points(path)} />)
              : <line x1={source.x} y1={source.y} x2={dest.x} y2={dest.y - 30} markerEnd={"url(#" + id + "-arrow)"} />}
          </g>;
        })}
        {view.blocks.map(block => <g key={block.id} data-flow-id={block.id} data-kind={block.kind} role="button"
          tabIndex={locked || place ? -1 : 0} aria-disabled={locked || !!place} aria-label={description(block)}
          aria-pressed={selected?.id === block.id}
          onClick={event => { if (!locked && !place && event.detail === 0) { select(block.id); } }}
          onKeyDown={event => {
            if (locked || place) { return; }
            if (event.key === " " || event.key === "Enter") {
              event.preventDefault(); select(block.id);
            }
          }}
          transform={preview?.id === block.id ? `translate(${preview.x} ${preview.y})` : undefined}>
          <title>{description(block)}</title>{shape(block)}
        </g>)}
      </g>
    </svg>
    {place && <div className="fc-placement">Click to place {names[place.kind]} · Esc to cancel</div>}
    <div className="fc-zoom">
      <button type="button" aria-label="Zoom out" onClick={() => zoom(1 / 1.2)}>−</button>
      <output aria-label="Zoom">{Math.round(scale / fit.scale * 100)}%</output>
      <button type="button" aria-label="Zoom in" onClick={() => zoom(1.2)}>+</button>
      <button type="button" title="Fit chart" onClick={() => setCamera(undefined)}>Fit</button>
    </div>
  </div>;
}
