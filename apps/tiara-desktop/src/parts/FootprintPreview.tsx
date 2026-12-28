import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { Artwork, colour, PadMark, padHint } from "./FootprintLayers";
import { belongs, copperContours, format, layerList, padView, stackLayers } from "./footprintDrawing";
import type { Geometry } from "./footprintDrawing";
import type { Footprint, Point } from "./types";
import "./footprintPreview.css";

export type { Geometry } from "./footprintDrawing";
type Origin = { point: Point; base: Point; move:(point:Point)=>void; disabled:boolean };
type Props = { footprint: Footprint; geometry?: Geometry | null; defaultNumbers?: boolean; fitSmdNumbers?: boolean; origin?:Origin };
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

function OriginMarker({origin,box,readout}:{
  origin:Origin; box:string; readout:{current:HTMLSpanElement|null};
})
{
  const marker = useRef<SVGGElement>(null);
  const drag = useRef<{id:number; x:number; y:number; inverse:DOMMatrix; point:Point} | null>(null);
  const [scale,setScale] = useState(1);
  const [moving,setMoving] = useState<Point>();
  const [x,y] = moving ?? origin.point;
  useLayoutEffect(() =>
  {
    const svg = marker.current?.ownerSVGElement;
    if (!svg) { return; }
    const resize = () =>
    {
      const pixels = svg.getScreenCTM()?.a;
      if (pixels) { setScale(1/pixels); }
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(svg);
    return () => observer.disconnect();
  },[box]);

  function cancel()
  {
    drag.current = null;
    setMoving(undefined);
    if (readout.current) { readout.current.textContent = "Drag to pan · Ctrl + wheel to zoom"; }
  }
  function move(event:PointerEvent<SVGGElement>, commit:boolean)
  {
    const start = drag.current;
    if (!start || start.id !== event.pointerId) { return; }
    event.stopPropagation();
    // Keep the pointer-down scale even if a pending preview refits the view.
    // Map a displacement (w=0) so translation cannot shift the origin.
    const delta = new DOMPoint(event.clientX-start.x,event.clientY-start.y,0,0).matrixTransform(start.inverse);
    const mm = (value:number) => Math.round(value*1e6)/1e6;
    const point:Point = [mm(start.point[0]+delta.x),mm(start.point[1]+delta.y)];
    if (commit)
    {
      cancel();
      if (!origin.disabled && point.some((n,i) => n !== start.point[i])) { origin.move(point); }
      return;
    }
    setMoving(point);
    if (readout.current) { readout.current.textContent = "Origin X "+point[0]+"  Y "+point[1]+" mm"; }
  }
  return <g className="fp-origin" ref={marker} transform={"translate("+(x-origin.base[0])+" "+(y-origin.base[1])+") scale("+scale+")"}
    onPointerDown={event => {
      const screen = event.currentTarget.ownerSVGElement?.getScreenCTM();
      if (origin.disabled || !screen || !event.isPrimary || event.button !== 0) { return; }
      event.stopPropagation();
      event.preventDefault();
      drag.current = {id:event.pointerId,x:event.clientX,y:event.clientY,inverse:screen.inverse(),point:origin.point};
      event.currentTarget.setPointerCapture(event.pointerId);
    }}
    onPointerMove={event => move(event,false)} onPointerUp={event => move(event,true)}
    onPointerCancel={cancel} onLostPointerCapture={cancel}>
    <title>Drag to set the local origin</title>
    <circle r={12} fill="transparent" />
    {["#0c1722","#ff8098"].map((stroke,i) => <g key={stroke} stroke={stroke} strokeWidth={i?2:4} fill="none">
      <circle r={7} />
      <path d="M-14 0 H-3 M3 0 H14 M0 -14 V-3 M0 3 V14" />
    </g>)}
  </g>;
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
    // Keep the zero point in view, but exclude the zoom-invariant marker.
    const scene = canvas.current?.querySelector<SVGGElement>("[data-origin-scene]");
    const box = (scene ?? canvas.current)?.getBBox();
    if (!box || (!box.width && !box.height)) { return; }
    const x = scene ? Math.min(box.x,0) : box.x, y = scene ? Math.min(box.y,0) : box.y;
    const width = scene ? Math.max(box.x+box.width,0)-x : box.width;
    const height = scene ? Math.max(box.y+box.height,0)-y : box.height;
    const margin = Math.max(width,height,1)*0.1;
    initial.current = {x:x-margin, y:y-margin,width:width+2*margin,height:height+2*margin};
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

export function FootprintPreview({footprint,geometry,defaultNumbers=false,fitSmdNumbers=false,origin}:Props)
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
      {geometry && !origin && <button type="button" aria-pressed={board} onClick={() => setBoard(!board)}>Board</button>}
    </div>
    <svg ref={canvas} role="img" aria-label="Pad locations" tabIndex={0} viewBox={box} {...pointer}>
      <title>Click a pad for dimensions. Drag to pan, Ctrl + wheel to zoom. Arrow keys pan and Home fits.</title>
      {origin ? <><g data-origin-scene="">{scene}</g><OriginMarker origin={origin} box={box} readout={readout}/></>
        : transformed ? <g transform={"translate("+geometry.translate+") rotate("+(-geometry.rotate)+") scale("+geometry.scale+")"}>{scene}</g> : scene}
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
      {!!faces.length && (layer.endsWith(".Paste") || (layer.endsWith(".Mask")
          && pads.some((p,i) => p.copper_faces?.length && !geometry?.pads[i]))) &&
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
