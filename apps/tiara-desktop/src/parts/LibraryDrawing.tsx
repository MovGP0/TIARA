import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { arcPath } from "./arc";
import type { Artwork, Color, Graphic, Pin, Point, SymbolPart } from "./types";

function color(value: Color | null)
{
  return value && value[3] ? `rgba(${value[0]}, ${value[1]}, ${value[2]}, ${value[3] / 255})` : "currentColor";
}

// Keep geometry and font sizes below browser layout limits. At one SVG unit
// per 0.1 mm even large IC bodies and distant pins retain their positions.
export const drawingUnitNm = 100000;
const units = (nm: number) => nm/drawingUnitNm;
const svg = ([x, y]: Point): Point => [units(x), -units(y)];
const patterns: Record<string, string> = { dash: "6 3", dot: "1 3", dash_dot: "6 3 1 3", dash_dot_dot: "6 3 1 3 1 3" };

// Keep the raw name in the inspector and pin map. Only the SVG interprets KiCad markup.
function pinLabel(name: string): ReactNode
{
  if (name === "-") { return "−"; }
  if (!/[~_^]\{/.test(name)) { return name; }
  const stack: { start: number; mark: string; children: ReactNode[] }[] = [];
  let children: ReactNode[] = [];
  let cursor = 0;
  for (const token of name.matchAll(/([~_^]?)\{|\}/g))
  {
    const start = token.index;
    if (start > cursor) { children.push(name.slice(cursor,start)); }
    cursor = start + token[0].length;
    if (token[0] !== "}")
    {
      if (stack.length === 16) { return name; }
      stack.push({ start, mark:token[1], children });
      children = [];
      continue;
    }
    const frame = stack.pop();
    if (!frame) { return name; }
    if (!frame.mark) { frame.children.push("{", ...children, "}"); }
    else if (!children.length) { return name; }
    else if (frame.mark === "~")
    {
      frame.children.push(<tspan key={frame.start} textDecoration="overline">{children}</tspan>);
    }
    else
    {
      frame.children.push(<tspan key={frame.start} fontSize="75%"
        baselineShift={frame.mark === "^" ? "super" : "sub"}>{children}</tspan>);
    }
    children = frame.children;
  }
  if (stack.length) { return name; }
  children.push(name.slice(cursor));
  return children;
}

function Shape({ graphic }: { graphic: Graphic })
{
  const { geometry: g, stroke, fill } = graphic;
  const ink = color(stroke.color);
  const width = units(stroke.width_nm || 152400);
  const props = {
    stroke: stroke.width_nm < 0 ? "none" : ink, strokeWidth: width,
    strokeDasharray: patterns[stroke.pattern]?.split(" ").map(n => Number(n) * width).join(" "),
    // Keep an actual SVG paint value when the drawing is saved without the workbench stylesheet.
    "data-library-background": fill.kind === "background" ? "" : undefined,
    fill: fill.kind === "background" ? "#fff3c7" : fill.kind === "outline" ? ink : fill.kind === "color" ? color(fill.rgba) : "none",
  };
  switch (g.kind)
  {
    case "rectangle":
      return <rect {...props} x={units(Math.min(g.start[0],g.end[0]))} y={-units(Math.max(g.start[1],g.end[1]))}
        width={units(Math.abs(g.end[0]-g.start[0]))} height={units(Math.abs(g.end[1]-g.start[1]))} />;
    case "circle":
      return <circle {...props} cx={units(g.center[0])} cy={-units(g.center[1])} r={units(g.radius_nm)} />;
    case "polyline":
      return <polyline {...props} points={g.points.map(svg).join(" ")} />;
    case "bezier":
      return <path {...props} d={`M ${svg(g.points[0])} C ${g.points.slice(1).map(svg).join(" ")}`} />;
    case "arc":
      return <path {...props} d={arcPath(svg(g.start), svg(g.mid), svg(g.end))} />;
    case "text": {
      const t = g.label;
      const left = t.justify.includes("left"), right = t.justify.includes("right");
      const top = t.justify.includes("top"), bottom = t.justify.includes("bottom");
      const [w,h] = (t.box_size ?? [0,0]).map(units), [l,u,r,b] = t.margins.map(units);
      const lines = t.value.split("\n");
      const dy = units(t.size_nm[1]) * 1.25;
      const y = top ? u : bottom ? h-b : (h+u-b)/2;
      return <g transform={`translate(${svg(t.at)}) rotate(${-t.angle/10})`}>
        {t.box_size && <rect {...props} width={w} height={h} />}
        <text fill={color(t.color)} fontSize={dy} fontWeight={t.bold ? "bold" : undefined}
          fontStyle={t.italic ? "italic" : undefined} fontFamily={t.face ?? undefined}
          textAnchor={left ? "start" : right ? "end" : "middle"} dominantBaseline={top ? "hanging" : bottom ? "auto" : "central"}>
          {lines.map((line,i) => <tspan key={i} x={left ? l : right ? w-r : (w+l-r)/2}
            y={y + dy*(i-(top ? 0 : bottom ? lines.length-1 : (lines.length-1)/2))}>{line}</tspan>)}
        </text>
      </g>;
    }
  }
}

// A multiline pad list extends above a horizontal pin or left of a vertical
// one. Keep the full list in the tooltip if that would cover the next lead.
function numberRows(pin: Pin, numbers: string[], pins: Pin[], size: number)
{
  if (!pin.show_stack_numbers || numbers.length < 2) { return [pin.number]; }
  const compact = numbers.join(",");
  const label = `[${compact}]`;
  if (label.length * size * 0.6 <= units(pin.length_nm)) { return [label]; }
  const vertical = pin.angle === 90 || pin.angle === 270;
  const [x,y] = pin.position_nm;
  const crowded = numbers.length > 6 || pins.length > 512 || pins.some(other =>
  {
    if (other.hidden || pin.angle !== other.angle) { return false; }
    const [ox,oy] = other.position_nm;
    const distance = vertical ? x-ox : oy-y;
    return (vertical ? y === oy : x === ox) && distance > 0 && units(distance) < numbers.length*size*1.1;
  });
  if (!crowded) { return numbers; }
  return [compact.length <= 5 ? compact : `${pin.number}…`];
}

function Terminal({ pin, art, numbers, pins }: { pin: Pin; art: Artwork; numbers: string[]; pins: Pin[] })
{
  const length = units(pin.length_nm);
  const flip = pin.angle === 180 || pin.angle === 270;
  const nameInside = art.name_offset_nm > 0;
  const numberSize = units(pin.number_size_nm) * 1.2;
  const rows = numberRows(pin,numbers,pins,numberSize);
  const fit = rows.length === 1 && rows[0] !== pin.number && rows[0].length*numberSize*0.6 > length && length > 0;
  const nameSize = units(pin.name_size_nm) * 1.2;
  const invert = pin.shape.includes("inverted");
  const radius = Math.min(length / 2, 5.08);
  const side = flip ? 1 : -1;
  return <g data-library-pin={pin.number} transform={`translate(${svg(pin.position_nm)}) rotate(${-pin.angle})`} opacity={pin.hidden ? 0.4 : 1}>
    <title>{numbers.join(", ")} {pin.name}</title>
    <g fill="none" stroke="currentColor" strokeWidth={1.524}>
      <line x2={invert ? length - 2*radius : length} />
      {invert && <circle cx={length-radius} r={radius} />}
      {pin.shape.includes("clock") && <path d={`M ${length} -5.08 l 7.62 5.08 -7.62 5.08`} />}
    </g>
    <circle r={1.8} />
    {art.show_numbers && pin.number !== "~" && <text textAnchor="middle" fontSize={numberSize * (fit ? 0.85 : 1)}
      textLength={fit ? length : undefined} lengthAdjust="spacingAndGlyphs"
      transform={`translate(${length/2} ${side*2.5}) rotate(${flip ? 180 : 0})`}>
      {rows.length > 1 ? rows.map((number,i) => <tspan key={i} x={0}
        y={(i+1-rows.length)*numberSize*1.1}>{number}</tspan>) : rows[0]}
    </text>}
    {art.show_names && pin.name !== "~" && <text fontSize={nameSize} dominantBaseline="central"
      textAnchor={nameInside ? flip ? "end" : "start" : "middle"}
      transform={`translate(${nameInside ? length + Math.max(units(art.name_offset_nm), nameSize * 0.25) : length/2} ${nameInside ? 0 : -side*nameSize*0.65}) rotate(${flip ? 180 : 0})`}>{pinLabel(pin.name)}</text>}
  </g>;
}

export function visible(item: { unit: number; style: number }, unit: number, style: number)
{
  return (!item.unit || item.unit === unit) && (!item.style || item.style === style);
}

export function schematicPins(symbol: SymbolPart, unit: number, style: number)
{
  const pads = symbol.pins.filter(p => visible(p,unit,style) && !(p.hidden && p.electrical === "no_connect"));
  if (symbol.power && pads.length === 1) { return [{ ...pads[0], hidden:false }]; }
  return pads.filter(p => !p.hidden || p.electrical !== "power_in");
}

// Keep legacy pin stacks consistent with tiara-parts' stack_member.
// Passive aliases of a named lead need not have the same electrical role.
const stackRoles = new Set(["passive", "input", "output", "bidirectional",
  "tri_state", "open_collector", "open_emitter", "power_out"]);

function stackMember(pin: Pin, pad: Pin)
{
  if (pin.electrical === "no_connect" || pin.name !== pad.name || pin.angle !== pad.angle) { return false; }
  const named = pin.name.trim() !== "" && pin.name !== "~";
  if (pad.electrical === "passive" && named) { return true; }
  return (named || pin.electrical === "passive") && pin.electrical === pad.electrical &&
    stackRoles.has(pin.electrical) && pin.shape === pad.shape && pin.length_nm === pad.length_nm &&
    !pin.functions?.length && !pad.functions?.length;
}

// Mirror the grid rules in tiara-parts. The backend rechecks every pin on placement and load.
export function pinStacks(pins: Pin[])
{
  const anchors = new Map<string, Pin>();
  const stacks = new Map<Pin, string[]>();
  for (const pin of pins)
  {
    if (pin.hidden) { continue; }
    const key = pin.position_nm.join(",");
    if (anchors.has(key)) { return null; }
    anchors.set(key,pin);
    stacks.set(pin,[pin.number]);
  }
  for (const pad of pins)
  {
    if (!pad.hidden) { continue; }
    const pin = anchors.get(pad.position_nm.join(","));
    if (!pin || !stackMember(pin,pad)) { return null; }
    stacks.get(pin)?.push(pad.number);
  }
  return stacks;
}

export function LibraryDrawing({ pins, artwork }: { pins: Pin[]; artwork: Artwork })
{
  const stacks = pinStacks(pins);
  return <g strokeLinejoin="round" strokeLinecap="round" fill="currentColor">
    {artwork.graphics.map((graphic,i) => <Shape key={i} graphic={graphic} />)}
    {pins.map((pin,i) => stacks && pin.hidden ? null :
      <Terminal key={i} pins={pins} pin={pin} art={artwork} numbers={stacks?.get(pin) ?? [pin.number]} />)}
  </g>;
}

// Include the measured name and number, even for rotated leads and nested markup.
function pinBox(group: SVGGElement, number: string)
{
  const pin = [...group.querySelectorAll<SVGGElement>("[data-library-pin]")].find(p => p.dataset.libraryPin === number);
  const inverse = group.getScreenCTM()?.inverse();
  if (!pin || !inverse) { return undefined; }
  const bounds = pin.getBoundingClientRect();
  const start = new DOMPoint(bounds.left,bounds.top).matrixTransform(inverse);
  const end = new DOMPoint(bounds.right,bounds.bottom).matrixTransform(inverse);
  return new DOMRect(start.x,start.y,end.x-start.x,end.y-start.y);
}

export function SymbolPreview({ symbol, unit, style, focus, reset }: {
  symbol: SymbolPart; unit: number; style: number; focus?: string; reset?: () => void;
})
{
  const group = useRef<SVGGElement>(null);
  const [box,setBox] = useState("0 0 1 1");
  const pins = schematicPins(symbol,unit,style);
  const graphics = symbol.artwork.graphics.filter(g => visible(g,unit,style));
  useLayoutEffect(() =>
  {
    if (!group.current) { return; }
    const target = focus && pinBox(group.current,focus);
    const { x,y,width,height } = target || group.current.getBBox();
    const pad = Math.max(target ? units(3000000) : units(1000000), Math.max(width,height) * 0.05);
    setBox([x-pad,y-pad,width+2*pad,height+2*pad].join(" "));
  }, [symbol,unit,style,focus]);
  if (!pins.length && !graphics.length) { return null; }
  return <figure><svg role="img" aria-label="Symbol preview" viewBox={box}>
    <g ref={group}><LibraryDrawing pins={pins} artwork={{ ...symbol.artwork, graphics }} /></g>
  </svg><figcaption>{focus ? <>Pin {focus}<button type="button" onClick={reset}>Show whole symbol</button></> : "Symbol preview · mm"}</figcaption></figure>;
}
