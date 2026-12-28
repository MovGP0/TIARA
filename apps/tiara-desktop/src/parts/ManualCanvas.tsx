import { useId, useRef, useState, type PointerEvent } from "react";
import { arcPath } from "./arc";
import { colour, PadMark } from "./FootprintLayers";
import { delta, draw, finite, mm, move, show, type Item, type ManualSpec, type Tool, type Unit } from "./manualFootprint";
import type { Point } from "./types";

type Props = {
  spec:ManualSpec; selected:number; unit:Unit; tool:Tool; step:number; snap:boolean;
  select:(index:number)=>void; setOrigin:(point:Point)=>void; place:(item:Item,index?:number)=>void;
};
type Gesture = {
  id:number; start:Point; inverse:DOMMatrix; mode:Tool|"pan"; index:number; center:Point;
};
const hints:Record<Tool,string> = {
  select:"Drag an item to move it. Drag empty space to pan.",
  pad:"Click to place a numbered pad. The next pad copies its settings.",
  line:"Drag from start to end.",
  rect:"Drag between opposite corners.",
  circle:"Drag from the center to the circumference.",
  arc:"Drag between endpoints, then edit Mid X and Mid Y to set the curve.",
  text:"Click to place text, then edit the label.",
  origin:"Click to set the mounting point. The items stay in place.",
};

function Shape({item,selected}:{item:Item;selected:boolean})
{
  if (!finite(item)) { return null; }
  if (item.kind==="pad")
  {
    const {at,drill,shape,rotation,size,innerSize} = item;
    if ([...size,...(drill??[]),...(innerSize??[])].some(n=>n<=0)) { return null; }
    const radius = (s:Point) => shape==="circle" || shape==="oval" ? Math.min(...s)/2 : shape==="roundrect" ? Math.min(...s)/4:0;
    return <>
      <PadMark pad={{number:item.number,kind:drill?"thru_hole":"smd",position_mm:at,angle:rotation,shape,
        size_mm:size,drill_mm:drill??null,layers:[item.mount==="back" ? "B.Cu":"F.Cu"],corner_radius_mm:radius(size)}}
        layer="all" board={false} selected={selected} fitSmdNumbers numbers index={0} select={()=>{}}/>
      {innerSize && <rect transform={"translate("+at+") rotate("+(-rotation)+")"}
        x={-innerSize[0]/2} y={-innerSize[1]/2} width={innerSize[0]} height={innerSize[1]} rx={radius(innerSize)}
        fill="none" stroke="#56e0bc" strokeDasharray="4 2" vectorEffect="non-scaling-stroke" strokeWidth="1.5"/>}
    </>;
  }
  const tone = selected ? "#fff5a0":colour(item.layers[0] ?? "");
  if (item.kind==="text")
  {
    if (item.size<=0) { return null; }
    return <text transform={"translate("+item.at+") rotate("+(-item.rotation)+") scale("+
        (item.layers[0]?.startsWith("B.") ? -1 : 1)+" 1)"}
      textAnchor="middle" dominantBaseline="central" fill={tone} fontSize={item.size}>{item.text}</text>;
  }
  const {end:[x,y]} = item;
  const [a,b] = item.kind==="circle" ? item.center:item.start;
  const d = item.kind==="arc" ? arcPath(item.start,item.mid,item.end)
    : item.kind==="line" ? "M"+a+" "+b+" L"+x+" "+y : "M"+a+" "+b+"H"+x+"V"+y+"H"+a+"Z";
  return <g fill="none" strokeLinecap="round" strokeLinejoin="round">
    {[true,false].map(target => {
      const props = target ? {stroke:"transparent",strokeWidth:11,vectorEffect:"non-scaling-stroke"}
        : {stroke:tone,strokeWidth:Math.max(0,item.width)};
      return item.kind==="circle"
        ? <circle key={String(target)} {...props} cx={a} cy={b} r={Math.hypot(x-a,y-b)}/>
        : <path key={String(target)} {...props} d={d}/>;
    })}
  </g>;
}

function pointer(e:PointerEvent<SVGSVGElement>,inverse:DOMMatrix):Point
{
  const p = new DOMPoint(e.clientX,e.clientY).matrixTransform(inverse);
  return [p.x,p.y];
}

export function ManualCanvas({spec,unit,selected,tool,snap,step,place,select,setOrigin}:Props)
{
  const scene = useRef<SVGGElement>(null);
  const grid = useId();
  const drag = useRef<Gesture|undefined>(undefined);
  const [center,setCenter] = useState<Point>([0,0]);
  const [width,setWidth] = useState(38.1);
  const [ghost,setGhost] = useState<{item?:Item;origin?:Point;index:number}>();
  const readout = useRef<HTMLSpanElement>(null);
  const changeWidth = (value:number) => setWidth(Math.min(5000,Math.max(0.1,value)));
  const dot = step*Math.max(1,Math.ceil(width/120/step));
  const size = width/750;
  const origin = ghost?.origin ?? (spec.origin.every(Number.isFinite) ? spec.origin:[0,0]);
  function fit()
  {
    const box = scene.current?.getBBox();
    if (!box || (!box.width && !box.height)) { setCenter([0,0]); setWidth(38.1); return; }
    const x = Math.min(box.x,origin[0]), y = Math.min(box.y,origin[1]);
    const w = Math.max(box.x+box.width,origin[0])-x,h = Math.max(box.y+box.height,origin[1])-y;
    setCenter([x+w/2,y+h/2]);
    changeWidth(Math.max(w,h*2,1)*1.25);
  }
  const snapPoint = (p:Point):Point => p.map(n=>mm(snap ? Math.round(n/step)*step : n)) as Point;
  function cancel() { drag.current = undefined; setGhost(undefined); }
  function start(e:PointerEvent<SVGSVGElement>)
  {
    const ctm = e.currentTarget.getScreenCTM();
    if (!ctm || e.button>1 || !e.isPrimary || drag.current) { return; }
    e.preventDefault();
    // End any active field edit so dragging has its own undo entry.
    e.currentTarget.focus({preventScroll:true});
    const inverse = ctm.inverse();
    const point = pointer(e,inverse);
    const hit = (e.target as Element).closest("[data-item]")?.getAttribute("data-item");
    const index = hit ? Number(hit) : -1;
    const mode = e.button===1 || (tool==="select" && !hit) ? "pan" : tool;
    drag.current = {id:e.pointerId,inverse,mode,start:point,index,center};
    e.currentTarget.setPointerCapture(e.pointerId);
    trace(e,false);
  }
  function trace(e:PointerEvent<SVGSVGElement>,finish:boolean)
  {
    const g = drag.current;
    const matrix = g?.inverse ?? e.currentTarget.getScreenCTM()?.inverse();
    if (!matrix) { return; }
    const point = pointer(e,matrix);
    const end = snapPoint(point);
    if (readout.current) { readout.current.textContent = "X "+show(end[0],unit)+"   Y "+show(end[1],unit)+" "+unit; }
    if (!g || g.id!==e.pointerId) { return; }
    if (finish) { cancel(); }
    const {mode,index} = g;
    if (mode==="pan") { setCenter(delta(g.center,delta(point,g.start))); return; }
    if (mode==="origin")
    {
      if (finish) { setOrigin(end); } else { setGhost({origin:end,index:-1}); }
      return;
    }
    const by = snapPoint(delta(point,g.start));
    if (mode==="select" && index<0) { return; }
    const item = mode==="select" ? move(spec.items[index],by) : draw(mode,snapPoint(g.start),end,spec.items);
    if (!finish) { setGhost({item,index:mode==="select" ? index : -1}); }
    else if (mode==="select" && !by[0] && !by[1]) { select(index); }
    else { place(item,mode==="select" ? index:undefined); }
  }
  return <>
    <div className="mf-strip mf-canvas-tools">
      <span>{hints[tool]}</span>
      <button type="button" aria-label="Zoom out drawing" onClick={()=>changeWidth(width*1.5)}>−</button>
      <button type="button" onClick={fit}>Fit</button>
      <button type="button" aria-label="Zoom in drawing" onClick={()=>changeWidth(width/1.5)}>+</button>
    </div>
    <svg className="mf-canvas" role="img" aria-label="Footprint drawing" tabIndex={-1} data-select={tool==="select"}
      viewBox={[center[0]-width/2,center[1]-width/4,width,width/2].join(" ")}
      onKeyDown={event=>{
        if (event.key==="Escape" && drag.current)
        {
          event.preventDefault();
          cancel();
        }
      }}
      onPointerDown={start} onPointerMove={event=>trace(event,false)} onPointerUp={event=>trace(event,true)}
      onLostPointerCapture={cancel} onPointerCancel={cancel}>
      <defs><pattern id={grid} x={-dot/2} y={-dot/2} width={dot} height={dot} patternUnits="userSpaceOnUse">
        <circle cx={dot/2} cy={dot/2} r={size} fill="#46627a" />
      </pattern></defs>
      <rect x={center[0]-width*2} y={center[1]-width} width={4*width} height={2*width} fill={"url(#"+grid+")"}/>
      <path d={"M"+(center[0]-2*width)+" 0h"+(4*width)+" M0 "+(center[1]-width)+"v"+(2*width)}
        stroke="#445871" vectorEffect="non-scaling-stroke" strokeWidth="1"/>
      <g ref={scene}>
        {spec.items.map((item,index)=><g key={index} data-item={index}>
          <Shape item={ghost?.index===index && ghost.item ? ghost.item:item} selected={selected===index}/>
        </g>)}
      </g>
      {ghost?.index===-1 && ghost.item && <g opacity={0.75}><Shape item={ghost.item} selected/></g>}
      <g transform={"translate("+origin+") scale("+size+")"} fill="none" stroke="#ff8098" strokeWidth={2} pointerEvents="none">
        <circle r={7}/><path d="M-14 0H-3 M3 0H14 M0 -14V-3 M0 3V14"/>
      </g>
    </svg>
    <div className="mf-coordinates"><span ref={readout}>X → · Y ↓</span>
      <span>Origin {show(origin[0],unit)}, {show(origin[1],unit)} {unit}</span></div>
  </>;
}
