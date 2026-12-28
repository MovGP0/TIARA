import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { Artwork, colour, PadMark, padHint } from "./FootprintLayers";
import { belongs, copperContours, format, layerList, padView, stackLayers } from "./footprintDrawing";
import type { Geometry } from "./footprintDrawing";
import type { Footprint, Point } from "./types";
import "./footprintPreview.css";

export type { Geometry } from "./footprintDrawing";
type Props = { footprint: Footprint; geometry?: Geometry | null; defaultNumbers?: boolean; fitSmdNumbers?: boolean };
type View = { x:number; y:number; width:number; height:number };

function zoom(view:View, factor:number, focus?:Point)
{
  const {x,y,width,height} = view;
  const [a,b] = focus ?? [x+width/2,y+height/2];
  return {x:a+(x-a)/factor,y:b+(y-b)/factor,width:width/factor,height:height/factor};
}

function local(canvas:SVGSVGElement, {clientX,clientY}:{clientX:number;clientY:number}):Point
{
  const transform = canvas.getScreenCTM();
  if (!transform) { return [0,0]; }
  const point = new DOMPoint(clientX,clientY).matrixTransform(transform.inverse());
  return [point.x,point.y];
}

function useWindow(footprint:Footprint, geometry:Geometry|null|undefined, board:boolean)
{
  const canvas = useRef<SVGSVGElement>(null);
  const initial = useRef<View>({x:-5,y:-5,width:10,height:10});
  const [view,setView] = useState(initial.current);
  const [factor,setFactor] = useState(1);
  function fit()
  {
    setView(initial.current);
    setFactor(1);
  }
  useLayoutEffect(() =>
  {
    const box = canvas.current?.getBBox();
    if (!box || (!box.width && !box.height)) { return; }
    const margin = Math.max(box.width,box.height,1)*0.1;
    initial.current = {x:box.x-margin, y:box.y-margin,width:box.width+2*margin,height:box.height+2*margin};
    fit();
  }, [footprint,geometry,board]);

  function magnify(step:number, point?:Point)
  {
    const next = Math.max(0.25,Math.min(128,factor*step));
    setView(current => zoom(current,next/factor,point));
    setFactor(next);
  }
  useEffect(() =>
  {
    const svg = canvas.current;
    if (!svg) { return; }
    function wheel(event:WheelEvent)
    {
      if (!svg || !event.ctrlKey) { return; }
      event.preventDefault();
      magnify(event.deltaY < 0 ? 1.25 : 0.8, local(svg,event));
    }
    svg.addEventListener("wheel",wheel,{passive:false});
    return () => svg.removeEventListener("wheel",wheel);
  },[factor]);

  const drag = useRef<Point | null>(null);
  function key(event:KeyboardEvent)
  {
    const delta:Record<string,Point> = {ArrowUp:[0,-1],ArrowDown:[0,1],ArrowLeft:[-1,0],ArrowRight:[1,0]};
    if (event.key in delta)
    {
      const [dx,dy] = delta[event.key];
      setView(v => ({...v,x:v.x+dx*v.width*0.1,y:v.y+dy*v.height*0.1}));
    }
    else if (event.key === "Home") { fit(); }
    else if (event.key === "+" || event.key === "=") { magnify(2); }
    else if (event.key === "-") { magnify(0.5); }
    else { return; }
    event.preventDefault();
    event.stopPropagation();
  }
  const readout = useRef<HTMLSpanElement>(null);
  const pointer = {
    onKeyDown:key,
    onPointerDown(event:PointerEvent<SVGSVGElement>) {
      if (event.button !== 0) { return; }
      drag.current = local(event.currentTarget,event);
      // Capture on the actual target so clicks still select individual pads.
      (event.target as Element).setPointerCapture(event.pointerId);
    },
    onLostPointerCapture() { drag.current = null; },
    onPointerUp() { drag.current = null; },
    onPointerMove(event:PointerEvent<SVGSVGElement>) {
      const [x,y] = local(event.currentTarget,event);
      if (drag.current)
      {
        const [startX,startY] = drag.current;
        setView({...view,x:view.x+startX-x,y:view.y+startY-y});
      }
      if (readout.current) { readout.current.textContent = "X "+format(x)+"  Y "+format(y)+" mm"; }
    },
  };
  return {canvas,readout,pointer,fit,magnify,factor,box:[view.x,view.y,view.width,view.height].join(" ")};
}

export function FootprintPreview({footprint,geometry,defaultNumbers=false,fitSmdNumbers=false}:Props)
{
  const [layer,setLayer] = useState("all");
  const [numbers,setNumbers] = useState(defaultNumbers);
  const [labels,setLabels] = useState(true);
  const [board,setBoard] = useState(false);
  const [selected,select] = useState(-1);
  const {canvas,readout,pointer,fit,magnify,factor,box} = useWindow(footprint,geometry,board);
  useLayoutEffect(() => { select(-1); setLayer("all"); },[footprint.name]);
  const {pads} = footprint;
  const faces = stackLayers(pads);
  const layers = layerList(geometry);
  for (const name of faces) { if (!layers.includes(name)) { layers.push(name); } }
  for (const pad of pads)
  {
    for (const name of pad.layers)
    {
      if (!name.includes("*") && !name.includes("&") && !layers.includes(name)) { layers.push(name); }
    }
  }
  const uncertain = pads.filter((pad,i) =>
  {
    if (pad.copper_faces?.length)
    {
      return copperContours(pad,layer).some(contour => padView(contour,undefined,layer).unknown);
    }
    return (layer === "all" || belongs(pad.layers,layer)) && padView(pad,geometry?.pads[i],layer).unknown;
  }).length;
  const cursor = pads[selected];
  if (!pads.length && !geometry?.graphics.length && !geometry?.texts.length && !geometry?.zones.length) { return null; }
  const scene = <>
    {geometry && <Artwork geometry={geometry} labels={labels} layer={layer}/>}
    {pads.map((p,i) => <PadMark key={i} pad={p} index={i} geometry={geometry} layer={layer}
      board={board} numbers={numbers} fitSmdNumbers={fitSmdNumbers} selected={selected===i} select={select} />)}
  </>;
  const transformed = geometry && board;
  const specialMargins = (layer.endsWith(".Mask") || layer.endsWith(".Paste"))
    && pads.some(p => ["custom","trapezoid"].includes(p.shape));
  return <figure className="fp-view">
    <div className="fp-tools">
      <select aria-label="Footprint layer" value={layer} onChange={event => setLayer(event.target.value)}>
        <option value="all">Layout</option>
        {layers.map(l => <option key={l}>{l}</option>)}
        <option value="holes">Drills</option>
        {!!geometry?.zones.length && <option value="zones">Zones</option>}
      </select>
      {!!faces.length && <select aria-label="Inspect pad" value={cursor ? selected : -1}
          onChange={event => select(Number(event.target.value))}>
        <option value={-1}>Inspect pad</option>
        {pads.map((p,i) => <option key={i} value={i}>Pad {p.number || "—"} · X {format(p.position_mm[0])} Y {format(p.position_mm[1])}</option>)}
      </select>}
      <button type="button" aria-label="Zoom out footprint" disabled={factor<=0.25} onClick={() => magnify(0.5)}>−</button>
      <button type="button" aria-label="Fit footprint" onClick={fit}>Fit</button>
      <button type="button" aria-label="Zoom in footprint" disabled={factor>=128} onClick={() => magnify(2)}>+</button>
      <button type="button" aria-pressed={numbers} onClick={() => setNumbers(!numbers)}>Numbers</button>
      {!!geometry?.texts.length && <button type="button" aria-pressed={labels} onClick={() => setLabels(!labels)}>Text</button>}
      {geometry && <button type="button" aria-pressed={board} onClick={() => setBoard(!board)}>Board</button>}
    </div>
    <svg ref={canvas} role="img" aria-label="Pad locations" tabIndex={0} viewBox={box} {...pointer}>
      <title>Click a pad for dimensions. Drag to pan, Ctrl + wheel to zoom. Arrow keys pan and Home fits.</title>
      {transformed ? <g transform={"translate("+geometry.translate+") rotate("+(-geometry.rotate)+") scale("+geometry.scale+")"}>{scene}</g> : scene}
    </svg>
    <figcaption>
      <div className="fp-readout">
        <span>{board?"Board":"Local"} · {format(factor)}×</span>
        <span ref={readout}>Drag to pan · Ctrl + wheel to zoom</span>
      </div>
      {transformed && <div>Origin {geometry.translate.map(format).join(", ")} mm · {format(geometry.rotate)}° · Scale {geometry.scale.map(format).join(" × ")}</div>}
      {!!faces.length && layer === "all" && <div className="fp-faces">
        {faces.map(face => <span key={face} style={{color:colour(face)}}>{face}</span>)}
        <span>Choose a layer to isolate its copper.</span>
      </div>}
      {!!faces.length && (layer.endsWith(".Mask") || layer.endsWith(".Paste")) &&
        <div className="pad-outline-note">Per-layer copper does not specify mask or paste apertures. These pads are omitted.</div>}
      {cursor && <div className="fp-measure" role="status">{padHint(cursor,geometry?.pads[selected],geometry,board,layer)}</div>}
      {geometry && !!geometry.groups.length && <details>
        <summary>Groups ({geometry.groups.length})</summary>
        {geometry.groups.map((group,i) => <div key={i}>{group.name || "Unnamed"} · {group.members} members</div>)}
      </details>}
      {uncertain > 0 && <div className="pad-outline-note">{faces.length
        ? "Dashed boxes show only the bounds of copper faces with unverified outlines."
        : uncertain === 1 ? "The dashed box marks a pad with an unverified outline." : "Dashed boxes mark " + uncertain + " pads with unverified outlines."}</div>}
      {geometry?.warnings.map((warning,i) => <div className="pad-outline-note" key={i}>{warning}</div>)}
      {specialMargins && <div className="pad-outline-note">Custom and trapezoid aperture edges are approximate. Select a pad for its margins in mm.</div>}
      {!!geometry?.texts.length && labels && <div>Text uses preview fonts.</div>}
    </figcaption>
  </figure>;
}
