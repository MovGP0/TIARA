import { memo, useId, useRef, useState, type PointerEvent } from "react";
import { padBounds, rotate, snap, xy } from "./geometry";
import type { Land, Layout, Package, Point } from "./types";

export type Tool = "select" | "place" | "route";
interface Props
{
  layout: Layout;
  selected?: Package;
  tool: Tool;
  net: string;
  track?: number;
  draft: Point[];
  busy: boolean;
  onPart: (part: Package) => void;
  onPad: (part: Package, pad: Land) => void;
  onTrack: (index: number) => void;
  onPoint: (point: Point) => void;
  onMove: (part: Package, at: Point) => void;
}
interface Gesture
{
  id: number;
  start: Point;
  pan: Point;
  part?: Package;
  at?: Point;
  scale: number;
}

function Pad({ pad, part, highlight, onPad }: {
  pad: Land; part: Package; highlight: boolean; onPad: Props["onPad"];
})
{
  const [x, y] = rotate(pad.at, part.rotation);
  const [w, h] = pad.size;
  const radius = pad.shape === "roundrect" ? pad.radius ?? 0 : pad.shape === "rect" ? 0 : Math.min(w, h) / 2;
  const label = part.reference + "." + (pad.number || "hole") + (pad.net ? " · " + pad.net : "");
  return <g transform={"translate(" + x + " " + y + ")"} data-pad={pad.number} data-net={pad.net}
    className={"pcb-pad" + (highlight ? " highlight" : "")} onClick={event => { event.stopPropagation(); onPad(part, pad); }}>
    <title>{label} · {pad.layers.join(", ")}</title>
    <g transform={"rotate(" + (part.rotation + pad.angle) + ")"}>
      <rect x={-w / 2} y={-h / 2} width={w} height={h} rx={radius} fill={pad.kind === "np_thru_hole" ? "#adbdc1" : "#f5be68"} />
      {pad.drill && <rect x={-pad.drill[0] / 2} y={-pad.drill[1] / 2} width={pad.drill[0]} height={pad.drill[1]}
        rx={Math.min(...pad.drill) / 2} fill="#090f17" />}
    </g>
    {!pad.drill && pad.number && <text textAnchor="middle" dominantBaseline="central" fill="#422409"
      fontSize={Math.min(h, w, Math.min(w, h) * 1.3 / pad.number.length) * 0.6}>{pad.number}</text>}
  </g>;
}

// Cursor motion and camera changes need not redraw every pad and segment.
const Copper = memo(function Copper({ layout: { tracks }, net, tool, track, onTrack }:
  Pick<Props, "layout" | "net" | "tool" | "track" | "onTrack">)
{
  return <>
    {tracks.map((trace, index) => <g key={index} data-track={index} data-net={trace.net}
      onClick={event => { if (tool === "select") { event.stopPropagation(); onTrack(index); } }}>
      <title>{trace.net} · {trace.width} mm</title>
      <polyline points={trace.points.join(" ")} fill="none" stroke="transparent" strokeWidth="9" vectorEffect="non-scaling-stroke" />
      <polyline points={trace.points.join(" ")} fill="none" strokeWidth={trace.width} strokeLinejoin="round" strokeLinecap="round"
        stroke={track === index ? "#fff" : net === trace.net ? "#ffed80" : "#ee8560"} />
    </g>)}
  </>;
});

const PackageGraphic = memo(function PackageGraphic({ part, at, active, extent, tool, net, onPart, onPad }:
  Pick<Props, "tool" | "net" | "onPart" | "onPad"> & { part: Package; at: Point | null; active: boolean; extent: number })
{
  if (!at) { return null; }
  const bounds = padBounds(part);
  return <g data-package={part.reference} transform={"translate(" + at.join(" ") + ")"}
    opacity={at === part.at ? 1 : 0.7}
    onClick={event => { if (tool === "select") { event.stopPropagation(); onPart(part); } }}>
    <title>{part.reference} · {part.footprint} · {xy(at)}</title>
    <rect {...bounds} rx="0.35" fill={active ? "#bcbcff22" : "#fff0"}
      stroke={active ? "#c7bfff" : "#9bc8b1"} strokeWidth={active ? 1.8 : 1}
      strokeDasharray={active ? "4 3" : undefined} vectorEffect="non-scaling-stroke" />
    <text x={bounds.x + bounds.width / 2} y={bounds.y - 0.55} textAnchor="middle" fill="#e7fff5"
      fontSize={Math.min(1.7, extent * 0.027)}>{part.reference}</text>
    {part.pads.map((pad, index) => <Pad key={index} part={part} pad={pad} highlight={!!net && pad.net === net} onPad={onPad} />)}
  </g>;
});

export function Canvas({ layout, selected, tool, net, track, draft, busy, onPart, onPad, onTrack, onPoint, onMove }: Props)
{
  const { width, height, parts } = layout;
  const grid = useId();
  const svg = useRef<SVGSVGElement>(null);
  const gesture = useRef<Gesture | undefined>(undefined);
  const ignoreClick = useRef(false);
  const [preview, setPreview] = useState<{ part: Package; at: Point }>();
  const [cursor, setCursor] = useState<Point>();
  const [pan, setPan] = useState<Point>([0, 0]);
  const [zoom, setZoom] = useState(1);
  const scale = (factor: number) => setZoom(value => Math.min(64, Math.max(0.5, value * factor)));
  const extent = Math.max(width, height);
  const margin = 0.055 * extent;
  const viewport = [(width + margin * 2) / zoom, (height + margin * 2) / zoom];
  function point(event: React.MouseEvent): Point
  {
    const matrix = svg.current!.getScreenCTM()!;
    return [snap((event.clientX - matrix.e) / matrix.a), snap((event.clientY - matrix.f) / matrix.d)];
  }
  function begin(event: PointerEvent<SVGSVGElement>)
  {
    ignoreClick.current = false;
    if (busy || gesture.current || (event.button !== 0 && event.button !== 1)) { return; }
    const ref = (event.target as Element).closest("[data-package]")?.getAttribute("data-package");
    const part = event.button === 0 && tool === "select" && ref ? parts.find(item => item.reference === ref) : undefined;
    if (!part && event.button !== 1 && tool !== "select") { return; }
    const scale = svg.current!.getScreenCTM()!.a;
    gesture.current = { part, pan, scale, start: [event.clientX, event.clientY], id: event.pointerId };
  }
  function move(event: PointerEvent<SVGSVGElement>)
  {
    setCursor(point(event));
    const drag = gesture.current;
    if (!drag || busy || drag.id !== event.pointerId) { return; }
    const dx = event.clientX - drag.start[0], dy = event.clientY - drag.start[1];
    if (!ignoreClick.current && Math.hypot(dx, dy) < 4) { return; }
    if (!ignoreClick.current) { event.currentTarget.setPointerCapture(event.pointerId); }
    ignoreClick.current = true;
    if (drag.part?.at)
    {
      drag.at = [snap(drag.part.at[0] + dx / drag.scale), snap(drag.part.at[1] + dy / drag.scale)];
      setPreview({ part: drag.part, at: drag.at });
    }
    else { setPan([drag.pan[0] - dx / drag.scale, drag.pan[1] - dy / drag.scale]); }
  }
  function finish(event: PointerEvent<SVGSVGElement>)
  {
    const drag = gesture.current;
    if (!drag || drag.id !== event.pointerId) { return; }
    gesture.current = undefined;
    setPreview(undefined);
    if (!busy && event.type === "pointerup" && drag.part && drag.at) { onMove(drag.part, drag.at); }
  }
  return <div className="pcb-canvas">
    <svg ref={svg} aria-label="PCB layout" className={"pcb-svg " + tool}
      viewBox={[width / 2 - viewport[0] / 2 + pan[0], height / 2 - viewport[1] / 2 + pan[1], ...viewport].join(" ")}
      onWheel={event => { if (!gesture.current) { scale(event.deltaY < 0 ? 1.25 : 0.8); } }}
      onPointerDown={begin} onPointerMove={move} onPointerUp={finish} onPointerCancel={finish}
      onPointerLeave={() => { if (!ignoreClick.current) { gesture.current = undefined; } setCursor(undefined); }}
      onClickCapture={event =>
      {
        if (busy || ignoreClick.current) { event.stopPropagation(); }
        else if (tool === "place") { event.stopPropagation(); onPoint(point(event)); }
      }}
      onClick={event => onPoint(point(event))}>
      <defs><pattern id={grid} width="5" height="5" patternUnits="userSpaceOnUse">
        <circle cx="2.5" cy="2.5" r="0.07" fill="#b9eedc66" />
      </pattern></defs>
      <rect width={width} height={height} fill="#123d38" stroke="#80ccb0" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
      <rect width={width} height={height} fill={"url(#" + grid + ")"} />
      <Copper layout={layout} net={net} track={track} tool={tool} onTrack={onTrack} />
      {parts.map(part => <PackageGraphic key={part.reference} part={part} extent={extent} net={net} tool={tool}
        at={part === preview?.part ? preview.at : tool === "place" && selected === part && cursor ? cursor : part.at}
        active={selected === part || preview?.part === part} onPart={onPart} onPad={onPad} />)}
      {!!draft.length && <polyline points={(cursor ? [...draft, cursor] : draft).join(" ")} stroke="#ffe879" strokeWidth="0.25"
        strokeDasharray="0.5 0.3" fill="none" pointerEvents="none" />}
    </svg>
    <div className="pcb-zoom">
      {cursor && <span>{xy(cursor)}</span>}
      <button aria-label="Zoom out" onClick={() => scale(0.8)}>−</button>
      <span>{Math.round(zoom * 100)}%</span>
      <button aria-label="Zoom in" onClick={() => scale(1.25)}>+</button>
      <button onClick={() => { setZoom(1); setPan([0, 0]); }}>Fit</button>
    </div>
  </div>;
}
