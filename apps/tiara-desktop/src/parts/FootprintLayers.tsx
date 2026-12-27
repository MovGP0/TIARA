import { arcPath } from "./arc";
import { belongs, format, padView, placed } from "./footprintDrawing";
import type { Geometry, Drawing, Land } from "./footprintDrawing";
import type { Pad, Point } from "./types";

function points(path:Point[]) { return path.map(p => p.join(",")).join(" "); }

function polygon(path:Point[], arcs?:number[])
{
  if (!path.length) { return ""; }
  if (!arcs?.length) { return "M"+points(path)+"Z"; }
  let d = "", next = 0;
  for (let i=0; i<path.length; i++)
  {
    const command = i ? "L" : "M";
    if (i === arcs[next])
    {
      d += command + arcPath(path[i],path[i+1],path[i+2]).slice(1);
      next++;
      i += 2;
    }
    else { d += command + path[i]; }
  }
  return d + "Z";
}

function Mark({drawing,margin=0}:{drawing:Drawing; margin?:number})
{
  const {kind, points:p, width, fill, dash} = drawing;
  const [a,b,c,d] = p;
  const weight = Math.max(0, width + margin*2);
  const props = { fill: fill ? "currentColor" : "none", stroke: "currentColor", strokeWidth:weight,
    strokeLinecap:"round",strokeLinejoin:"round",
    strokeDasharray:dash === "dash" ? [6*weight,3*weight].join(" ")
      : dash === "dot" ? [weight,2*weight].join(" ") : undefined } as const;
  switch (kind)
  {
    case "arc": return <path {...props} fill="none" d={arcPath(a,b,c)} />;
    case "curve": return <path {...props} fill="none" d={"M"+a+" C"+b+" "+c+" "+d} />;
    case "line": return <line {...props} x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} />;
    case "poly": return <path {...props} d={polygon(p,drawing.arcs)} />;
    case "rect": return <rect {...props} x={Math.min(a[0],b[0])} y={Math.min(a[1],b[1])}
      width={Math.abs(b[0]-a[0])} height={Math.abs(b[1]-a[1])} />;
    case "circle": return <circle {...props} cx={a[0]} cy={a[1]} r={Math.hypot(a[0]-b[0],a[1]-b[1])} />;
  }
}

function colour(layer:string)
{
  if (layer.endsWith(".Mask")) { return "#46d5a5"; }
  if (layer.endsWith(".Paste")) { return "#b9dbe5"; }
  if (layer.endsWith(".Cu")) { return layer === "B.Cu" ? "#6baaff" : "#f2ae54"; }
  if (layer.endsWith(".CrtYd")) { return "#f397db"; }
  if (layer.endsWith(".Fab")) { return "#72c8c0"; }
  return "#e2e8ec";
}

export function padHint(pad:Pad,extra:Land|undefined,geometry?:Geometry|null,board=false)
{
  const [x,y] = placed(pad.position_mm,board?geometry:null);
  const deg = pad.angle - (board ? 0 : geometry?.rotate ?? 0);
  return ["Pad " + (pad.number || "—"), pad.shape, pad.size_mm.map(format).join(" × ") + " mm",
    "X " + format(x) + " Y " + format(y), format(deg)+"°",
    pad.drill_mm && "Drill " + pad.drill_mm.map(format).join(" × "),
    extra && "Mask " + format(extra.mask), extra && "Paste " + extra.paste.map(format).join(" / "),
    pad.layers.join(", ")].filter(Boolean).join(" · ");
}

export function PadMark({pad,index,geometry,board,layer,numbers,select,selected}:{
  pad:Pad; index:number; geometry?:Geometry|null; board:boolean; layer:string; numbers:boolean;
  select:(i:number)=>void; selected:boolean;
})
{
  const extra = geometry?.pads[index];
  const {w,h,radius,path,unknown,mx,my} = padView(pad,extra,layer);
  const [dx,dy] = pad.offset_mm ?? [0,0];
  const showHole = pad.drill_mm && ["all","holes"].includes(layer);
  const showLand = w>0 && h>0 && (layer === "all" ? pad.kind !== "np_thru_hole" : belongs(pad.layers,layer));
  if (!showHole && !showLand) { return null; }
  const tone = selected ? "#fff5a0" : colour(layer === "all" ?
    pad.layers.find(s => s.endsWith(".Cu")) ?? "F.Cu" : layer);
  const turn = (geometry?.rotate ?? 0) - pad.angle;
  const [x,y] = pad.position_mm;
  const offset = "translate(" + dx + " " + dy + ")";
  const body = unknown
    ? <rect x={dx-w/2} y={dy-h/2} width={w} height={h} fill="none" stroke="#f8b86d"
        vectorEffect="non-scaling-stroke" strokeWidth="1.5" strokeDasharray="3 2" />
    : path ? <path transform={offset} d={path} fill="currentColor" />
    : <rect x={dx-w/2} y={dy-h/2} width={w} height={h} rx={radius} fill="currentColor" />;
  return <g transform={"translate("+x+" "+y+") rotate("+turn+")"} color={tone} className="fp-pad"
      data-pad={pad.number} onClick={() => select(index)}>
    <title>{padHint(pad,extra,geometry,board)}</title>
    {showLand && body}
    {showLand && !unknown && !!extra?.primitives.length && <g transform={offset}>
      {extra.primitives.map((drawing,i) => <Mark key={i} drawing={drawing} margin={Math.min(mx,my)} />)}
    </g>}
    {showHole && pad.drill_mm && <rect x={-pad.drill_mm[0]/2} y={-pad.drill_mm[1]/2}
      width={pad.drill_mm[0]} height={pad.drill_mm[1]} rx={Math.min(...pad.drill_mm)/2}
      fill="#0c1722" stroke={selected ? tone : "#b9ccdf"} vectorEffect="non-scaling-stroke" strokeWidth={0.75} />}
    {numbers && pad.number && <text textAnchor="middle" dominantBaseline="central"
      fontSize={Math.min(0.42*pad.size_mm[1],0.8*pad.size_mm[0]/pad.number.length)}
      fill={showHole?"white":"#0c1722"} fontWeight={650} transform={"rotate("+(board?pad.angle:-turn)+")"}>{pad.number}</text>}
  </g>;
}

export function Artwork({geometry:g,layer,labels}:{geometry:Geometry;layer:string;labels:boolean})
{
  const all = layer === "all";
  return <>
    {g.zones.map((zone,i) => (all || layer === "zones" || belongs(zone.layers,layer)) &&
      <path key={i} fillRule="evenodd" fillOpacity={0.15} fill={zone.keepout?"#ff8b89":"#89aaff"}
        stroke={zone.keepout?"#ff8b89":"#89aaff"} vectorEffect="non-scaling-stroke" strokeWidth="1"
        strokeDasharray={zone.keepout?"5 3":undefined}
        d={zone.polygons.map((p,j) => polygon(p,zone.arcs?.[j])).join(" ")}>
        <title>{[zone.name,zone.keepout?"Keepout":"Zone",zone.layers.join(", ")].filter(Boolean).join(" · ")}</title>
      </path>)}
    {g.graphics.map((graphic,i) => (all || layer === graphic.layer) &&
      <g key={i} color={colour(graphic.layer)}><title>{graphic.layer}</title><Mark drawing={graphic.drawing}/></g>)}
    {labels && g.texts.map((t,i) => !t.hidden && (all || layer === t.layer) &&
      <g key={i}>
      {t.frame && <polygon points={points(t.frame)} stroke={colour(t.layer)} strokeDasharray="3 2"
        fill="none" vectorEffect="non-scaling-stroke" strokeWidth="0.75"/>}
      <text transform={"translate("+t.at+") rotate("+(g.rotate-t.angle)+") scale("+
        (t.justify.includes("mirror") ? -1 : 1)+" 1)"}
        fill={colour(t.layer)} fontWeight={t.bold?700:400} fontStyle={t.italic?"italic":"normal"}
        fontSize={t.size[1]} textLength={t.value.length*t.size[0]*0.75} lengthAdjust="spacingAndGlyphs"
        textAnchor={t.justify.includes("left")?"start":t.justify.includes("right")?"end":"middle"}
        dominantBaseline={t.justify.includes("top")?"hanging":t.justify.includes("bottom")?"text-after-edge":"central"}>
        {t.value}</text></g>)}
  </>;
}
