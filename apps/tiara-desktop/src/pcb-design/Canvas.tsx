import { memo, useId, useLayoutEffect, useMemo, useRef, useState, type PointerEvent } from "react";
import { usePanelState } from "../docking/panelState";
import { DrcMarkers, locate, type Review } from "./DrcResults";
import { padBounds, rotate, snap, xy } from "./geometry";
import { defaults, trackWidth } from "./rules";
import { LegendObjects, textLayers, type CanvasText, type Visibility } from "./Legends";
import { LegendGraphic } from "./LegendGraphic";
import { PackageArtwork } from "./PackageArtwork";
import type { Land, Layer, Layout, Package, Point, Proposal } from "./types";

export type Tool = "select" | "place" | "route" | "text";
interface Props
{
  layout: Layout;
  boardText: CanvasText;
  review?: Review;
  proposal?: Proposal | null;
  accepted: Set<string>;
  layer: Layer;
  selected?: Package;
  tool: Tool;
  net: string;
  track?: number;
  draft: Point[];
  endPad?: Point;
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

export function Pad({ pad, part, layer, highlight, onPad }: {
  pad: Land; part: Package; layer: Layer; highlight: boolean; onPad: Props["onPad"];
})
{
  const [x, y] = rotate(pad.at, part.rotation);
  const face = layer === "back" ? pad.stack?.back : undefined;
  const [dx, dy] = face?.offset ?? [0, 0];
  const { size: [w, h], shape } = face ?? pad;
  const radius = shape === "roundrect" ? pad.radius ?? 0 : shape === "rect" ? 0 : Math.min(w, h) / 2;
  const label = part.reference + "." + (pad.number || "hole") + (pad.net ? " · " + pad.net : "");
  return <g transform={"translate(" + x + " " + y + ")"} data-pad={pad.number} data-net={pad.net}
    opacity={layer === "back" && !pad.drill ? 0.4 : 1}
    className={"pcb-pad" + (highlight ? " highlight" : "")} onClick={event => { event.stopPropagation(); onPad(part, pad); }}>
    <title>{label} · {pad.layers.join(", ")}</title>
    <g transform={"rotate(" + (part.rotation + pad.angle) + ")"}>
      <rect x={dx - w / 2} y={dy - h / 2} width={w} height={h} rx={radius} fill={pad.kind === "np_thru_hole" ? "#adbdc1" : "#f5be68"} />
      {pad.drill && <rect x={-pad.drill[0] / 2} y={-pad.drill[1] / 2} width={pad.drill[0]} height={pad.drill[1]}
        rx={Math.min(...pad.drill) / 2} fill="#090f17" />}
    </g>
    {!pad.drill && pad.number && <text textAnchor="middle" dominantBaseline="central" fill="#422409"
      fontSize={Math.min(h, w, Math.min(w, h) * 1.3 / pad.number.length) * 0.6}>{pad.number}</text>}
  </g>;
}

// Cursor motion and camera changes need not redraw every pad and segment.
const Copper = memo(function Copper({ layout: { tracks }, net, layer, tool, track, onTrack }:
  Pick<Props, "layout" | "net" | "layer" | "tool" | "track" | "onTrack">)
{
  return <>
    {[false, true].map(active => tracks.map((trace, index) => ((trace.layer ?? "front") === layer) === active &&
      <g key={index} data-track={index} data-net={trace.net} data-layer={trace.layer ?? "front"} opacity={active || index === track ? 1 : 0.5}
      onClick={event => { if (tool === "select") { event.stopPropagation(); onTrack(index); } }}>
      <title>{trace.net} · {trace.layer === "back" ? "Back" : "Front"} · {trace.width} mm</title>
      <polyline points={trace.points.join(" ")} fill="none" stroke="transparent" strokeWidth="9" vectorEffect="non-scaling-stroke" />
      <polyline points={trace.points.join(" ")} fill="none" strokeWidth={trace.width} strokeLinejoin="round" strokeLinecap="round"
        stroke={track === index ? "#fff" : net === trace.net ? "#ffed80" : trace.layer === "back" ? "#70baff" : "#ee8560"} />
    </g>))}
  </>;
});

const PackageGraphic = memo(function PackageGraphic({ part, at, active, extent, tool, net, layer, visible, onPart, onPad }:
  Pick<Props, "tool" | "net" | "layer" | "onPart" | "onPad"> & { part: Package; at: Point | null; active: boolean; extent: number; visible: Visibility })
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
    {!!part.graphics?.length && <g transform={"rotate(" + part.rotation + ")"} pointerEvents="none">
      {textLayers.map(side => visible[side] && <g key={side} data-text-layer={side}>
        <PackageArtwork part={part} layer={side} />
      </g>)}
    </g>}
    {part.pads.map((pad, index) => <Pad key={index} part={part} pad={pad} layer={layer} highlight={!!net && pad.net === net} onPad={onPad} />)}
  </g>;
});

const ProposedCopper = memo(function ProposedCopper({ proposal, net, accepted }: Pick<Props, "proposal" | "net" | "accepted">)
{
  return <>{proposal?.tracks.map((trace, index) => accepted.has(trace.net) &&
    <polyline key={index} data-proposed-track={index} data-net={trace.net}
      points={trace.points.join(" ")} fill="none" strokeWidth={trace.width} strokeLinejoin="round" strokeLinecap="round"
      stroke={!net || net === trace.net ? "#59f5e3" : "#59f5e346"}>
      <title>{trace.net} · Proposed · {trace.width} mm</title>
    </polyline>)}</>;
});

export function Canvas({ layout, boardText, review, proposal, accepted, selected, tool, net, layer, track, draft, endPad, busy, onPart, onPad, onTrack, onPoint, onMove }: Props)
{
  const { width, height, parts } = layout;
  const rules = layout.rules ?? defaults;
  const grid = useId();
  const svg = useRef<SVGSVGElement>(null);
  const gesture = useRef<Gesture | undefined>(undefined);
  const ignoreClick = useRef(false);
  const [preview, setPreview] = useState<{ part: Package; at: Point }>();
  const [cursor, setCursor] = useState<Point>();
  const [pan, setPan] = usePanelState<Point>(`canvas.${width}/${height}.pan`, [0, 0]);
  const [zoom, setZoom] = usePanelState(`canvas.${width}/${height}.zoom`, 1);
  const focus = useMemo(() => review?.issue && locate(layout, review.issue), [layout, review]);
  // A remounted review already has its saved camera, including any manual adjustments.
  const previousReview = useRef(review);
  useLayoutEffect(() =>
  {
    if (previousReview.current === review) { return; }
    previousReview.current = review;
    if (!review) { return; }
    gesture.current = undefined;
    setPreview(undefined);
    setZoom(focus?.zoom ?? 1);
    setPan(focus?.pan ?? [0, 0]);
  }, [review, focus]);
  const scale = (factor: number) => setZoom(value => Math.min(64, Math.max(0.5, value * factor)));
  const extent = Math.max(width, height);
  // Use coarser multiples of the actual grid when zoomed out.
  const spacing = rules.grid * Math.max(1, Math.ceil(extent / (zoom * 70 * rules.grid)));
  const margin = 0.055 * extent;
  const viewport = [(width + margin * 2) / zoom, (height + margin * 2) / zoom];
  function point(event: React.MouseEvent): Point
  {
    const matrix = svg.current!.getScreenCTM()!;
    return [snap((event.clientX - matrix.e) / matrix.a, rules.grid), snap((event.clientY - matrix.f) / matrix.d, rules.grid)];
  }
  function begin(event: PointerEvent<SVGSVGElement>)
  {
    ignoreClick.current = false;
    if (busy || gesture.current || (event.button !== 0 && event.button !== 1)) { return; }
    const ref = (event.target as Element).closest("[data-package]")?.getAttribute("data-package");
    const part = !review && !proposal && event.button === 0 && tool === "select" && ref ? parts.find(item => item.reference === ref) : undefined;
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
      drag.at = [snap(drag.part.at[0] + dx / drag.scale, rules.grid), snap(drag.part.at[1] + dy / drag.scale, rules.grid)];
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
    if (!busy && !review && !proposal && event.type === "pointerup" && drag.part && drag.at) { onMove(drag.part, drag.at); }
  }
  const endpoint = cursor ?? endPad;
  return <div className="pcb-canvas">
    <svg ref={svg} aria-label="PCB layout" data-review={!!review} className={"pcb-svg " + tool}
      viewBox={[width / 2 - viewport[0] / 2 + pan[0], height / 2 - viewport[1] / 2 + pan[1], ...viewport].join(" ")}
      onWheel={event => { if (!gesture.current) { scale(event.deltaY < 0 ? 1.25 : 0.8); } }}
      onPointerDown={begin} onPointerMove={move} onPointerUp={finish} onPointerCancel={finish}
      onPointerLeave={() => { if (!ignoreClick.current) { gesture.current = undefined; } setCursor(undefined); }}
      onClickCapture={event =>
      {
        if (busy || review || proposal || ignoreClick.current) { event.stopPropagation(); }
        else if (tool === "place" || tool === "text") { event.stopPropagation(); onPoint(point(event)); }
      }}
      onClick={event => onPoint(point(event))}>
      <defs><pattern id={grid} x={-spacing / 2} y={-spacing / 2} width={spacing} height={spacing} patternUnits="userSpaceOnUse">
        <circle cx={spacing / 2} cy={spacing / 2} r={extent / (700 * zoom)} fill="#b9eedc66" />
      </pattern></defs>
      <rect width={width} height={height} fill="#123d38" stroke="#80ccb0" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
      <rect width={width} height={height} fill={"url(#" + grid + ")"} />
      <Copper layout={layout} net={net} layer={layer} track={track} tool={tool} onTrack={onTrack} />
      <ProposedCopper proposal={proposal} net={net} accepted={accepted} />
      {parts.map(part => <PackageGraphic key={part.reference} part={part} extent={extent} net={net} layer={layer} tool={tool} visible={boardText.visible}
        at={part === preview?.part ? preview.at : tool === "place" && selected === part && cursor ? cursor : part.at}
        active={selected === part || preview?.part === part} onPart={onPart} onPad={onPad} />)}
      <LegendObjects {...boardText} />
      <DrcMarkers focus={focus} />
      {boardText.placing && cursor && <g data-text-preview="" data-text-layer={boardText.placing.legend.layer} pointerEvents="none">
        <LegendGraphic legend={{ ...boardText.placing.legend, at: cursor }} />
      </g>}
      {!!draft.length && <polyline points={(endpoint ? [...draft, endpoint] : draft).join(" ")} stroke="#ffe879" strokeWidth={trackWidth(rules, net)}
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
