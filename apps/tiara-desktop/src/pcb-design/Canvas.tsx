import { memo, useId, useLayoutEffect, useMemo, useRef, useState, type MouseEvent, type PointerEvent } from "react";
import { usePanelState } from "../docking/panelState";
import { DrcMarkers, locate, type Review } from "./DrcResults";
import { pcb_gesture, pcb_viewport } from "../wasm.ts";
import { Rsx } from "../instruments/Rsx";
import { defaults, trackWidth } from "./rules";
import { LegendObjects, type CanvasText } from "./Legends";
import { LegendGraphic } from "./LegendGraphic";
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
type Camera = { zoom: number; pan: Point };
type Preview = { reference: string; at: Point };
type Motion = { ignore: boolean; cursor: Point | null; preview: Preview | null };
type ZoomCommand = "in" | "out" | "fit";
type CameraEvent = "move" | "leave" | "click" | { begin: { button: number; select: boolean; part?: Preview } }
  | { finish: { commit: boolean } } | { wheel: number } | { zoom: ZoomCommand } | { focus: Camera };
type CameraResponse = { motion: Motion; camera: Camera; capture: boolean; moved: Preview | null; point: Point | null };

export function Pad({ pad, part, layer, highlight, onPad }: {
  pad: Land; part: Package; layer: Layer; highlight: boolean; onPad: Props["onPad"];
})
{
  return <g onClick={event => { event.stopPropagation(); onPad(part, pad); }}>
    <Rsx svg view="BoardPad" snapshot={{ reference: part.reference, rotation: part.rotation, pad, layer, highlight }} />
  </g>;
}

// Only selection, route changes and live part placement invalidate copper and package drawings.
const Copper = memo(function Copper({ layout, proposal, accepted, net, layer, track }:
  Pick<Props, "layout" | "proposal" | "accepted" | "net" | "layer" | "track">) {
  return <Rsx svg view="BoardCopper" snapshot={{
    tracks: layout.tracks, proposed: proposal?.tracks, accepted: [...accepted], net, layer, track,
  }} />;
});
const Packages = memo(function Packages({ layout, net, layer, selected, preview, visible }:
  Pick<Props, "layout" | "net" | "layer" | "selected"> & { preview?: Preview; visible: CanvasText["visible"] }) {
  return <Rsx svg view="BoardPackages" snapshot={{
    parts: layout.parts, extent: Math.max(layout.width, layout.height), selected: selected?.reference,
    net, layer, preview, visible,
  }} />;
});

export function Canvas({ layout, boardText, review, proposal, accepted, selected, tool, net, layer, track, draft, endPad, busy, onPart, onPad, onTrack, onPoint, onMove }: Props)
{
  const { width, height, parts } = layout;
  const rules = layout.rules ?? defaults;
  const grid = useId();
  const svg = useRef<SVGSVGElement>(null);
  const [camera, persist] = usePanelState<Camera>(`canvas.${width}/${height}`, { zoom: 1, pan: [0, 0] });
  const motion = useRef<Motion | undefined>(undefined);
  const [frame, draw] = useState<Motion>();
  const cursor = frame?.cursor ?? undefined;
  const preview = frame?.preview ?? (tool === "place" && selected && cursor ? { reference: selected.reference, at: cursor } : undefined);
  const focus = useMemo(() => review?.issue && locate(layout, review.issue), [layout, review]);
  const previousReview = useRef(review);
  useLayoutEffect(() =>
  {
    if (previousReview.current === review) { return; }
    previousReview.current = review;
    if (review) { gesture({ focus: focus ?? { zoom: 1, pan: [0, 0] } }); }
  }, [review, focus]);
  const { spacing, radius, viewport } = useMemo<{ spacing: number; radius: number; viewport: string }>(
    () => JSON.parse(pcb_viewport(JSON.stringify({ camera, size: [width, height], grid: rules.grid }))),
    [camera, width, height, rules.grid],
  );
  function gesture(event: CameraEvent, source?: MouseEvent<SVGSVGElement>, id?: number)
  {
    const matrix = source && svg.current?.getScreenCTM();
    const result: CameraResponse = JSON.parse(pcb_gesture(JSON.stringify({
      event, id, camera, busy, motion: motion.current, grid: rules.grid,
      client: source && [source.clientX, source.clientY], matrix: matrix && [matrix.a, matrix.d, matrix.e, matrix.f],
    })));
    if (result.capture && id !== undefined) { svg.current?.setPointerCapture(id); }
    motion.current = result.motion;
    draw(result.motion);
    const next = result.camera;
    if (next.zoom !== camera.zoom || next.pan[0] !== camera.pan[0] || next.pan[1] !== camera.pan[1]) { persist(next); }
    if (result.moved) {
      const part = parts.find(item => item.reference === result.moved?.reference);
      if (part) { onMove(part, result.moved.at); }
    }
    if (result.point) { onPoint(result.point); }
  }
  function packageAt(target: EventTarget)
  {
    const reference = (target as Element).closest("[data-package]")?.getAttribute("data-package");
    return reference ? parts.find(part => part.reference === reference) : undefined;
  }
  function begin(event: PointerEvent<SVGSVGElement>)
  {
    const part = !review && !proposal && event.button === 0 && tool === "select" && packageAt(event.target);
    gesture({ begin: { button: event.button, select: tool === "select",
      part: part && part.at ? { reference: part.reference, at: part.at } : undefined,
    } }, event, event.pointerId);
  }
  function click(event: MouseEvent<SVGSVGElement>)
  {
    const part = packageAt(event.target);
    const target = event.target as Element;
    const index = target.closest("[data-pad-index]")?.getAttribute("data-pad-index");
    if (part && index != null) { onPad(part, part.pads[Number(index)]); return; }
    if (part && tool === "select") { onPart(part); return; }
    const trace = target.closest("[data-track]")?.getAttribute("data-track");
    if (trace != null && tool === "select") { onTrack(Number(trace)); return; }
    gesture("click", event);
  }
  const endpoint = cursor ?? endPad;
  return <div className="pcb-canvas">
    <svg ref={svg} aria-label="PCB layout" data-review={!!review} className={"pcb-svg " + tool}
      viewBox={viewport}
      onWheel={event => gesture({ wheel: event.deltaY })}
      onPointerDown={begin} onPointerMove={event => gesture("move", event, event.pointerId)}
      onPointerUp={event => gesture({ finish: { commit: !review && !proposal } }, event, event.pointerId)}
      onPointerCancel={event => gesture({ finish: { commit: false } }, event, event.pointerId)}
      onPointerLeave={() => gesture("leave")}
      onClickCapture={event =>
      {
        if (busy || review || proposal || motion.current?.ignore) { event.stopPropagation(); }
        else if (tool === "place" || tool === "text") { event.stopPropagation(); gesture("click", event); }
      }}
      onClick={click}>
      <defs><pattern id={grid} x={-spacing / 2} y={-spacing / 2} width={spacing} height={spacing} patternUnits="userSpaceOnUse">
        <circle cx={spacing / 2} cy={spacing / 2} r={radius} fill="#b9eedc66" />
      </pattern></defs>
      <rect width={width} height={height} fill="#123d38" stroke="#80ccb0" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
      <rect width={width} height={height} fill={"url(#" + grid + ")"} />
      <Copper layout={layout} net={net} layer={layer} track={track} proposal={proposal} accepted={accepted} />
      <Packages layout={layout} net={net} layer={layer} preview={preview} visible={boardText.visible} selected={selected} />
      <LegendObjects {...boardText} />
      <DrcMarkers focus={focus} />
      {boardText.placing && cursor && <g data-text-preview="" data-text-layer={boardText.placing.legend.layer} pointerEvents="none">
        <LegendGraphic legend={{ ...boardText.placing.legend, at: cursor }} />
      </g>}
      {!!draft.length && <polyline points={(endpoint ? [...draft, endpoint] : draft).join(" ")} stroke="#ffe879" strokeWidth={trackWidth(rules, net)}
        strokeDasharray="0.5 0.3" fill="none" pointerEvents="none" />}
    </svg>
    <Rsx view="BoardZoom" snapshot={{ cursor, zoom: camera.zoom }} send={(zoom: ZoomCommand) => gesture({ zoom })} />
  </div>;
}
