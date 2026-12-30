import connectorStyleNames from "../../src-tauri/src/desktop/parts/iec-connector-styles.txt?raw";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { pinStacks } from "./pinStacks";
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

// Keep raw names and artwork text in the model. Only SVG interprets KiCad markup.
function formattedLabel(name: string): ReactNode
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
      // KiCad stores height before width. Stretch around the text anchor,
      // leaving the surrounding box and its margins in unscaled coordinates.
      const [height, width] = t.size_nm.map(units);
      const dy = height * 1.25;
      const aspect = height > 0 && width > 0 ? width / height : 1;
      const x = left ? l : right ? w-r : (w+l-r)/2;
      const y = top ? u : bottom ? h-b : (h+u-b)/2;
      const weight = units(t.thickness_nm ?? 0);
      return <g transform={`translate(${svg(t.at)}) rotate(${-t.angle/10})`}>
        {t.box_size && <rect {...props} width={w} height={h} />}
        <text transform={`translate(${x} 0) scale(${aspect} 1)`}
          fill={color(t.color)} fontSize={dy} fontWeight={t.bold ? "bold" : undefined}
          stroke={weight > 0 ? color(t.color) : undefined} strokeWidth={weight} strokeLinejoin="round"
          fontStyle={t.italic ? "italic" : undefined} fontFamily={t.face ?? undefined}
          textAnchor={left ? "start" : right ? "end" : "middle"} dominantBaseline={top ? "hanging" : bottom ? "auto" : "central"}>
          {lines.map((line,i) => <tspan key={i} x={0}
            y={y + dy*(i-(top ? 0 : bottom ? lines.length-1 : (lines.length-1)/2))}>{formattedLabel(line)}</tspan>)}
        </text>
      </g>;
    }
  }
}

// A multiline pad list extends above a horizontal pin or left of a vertical
// one. Keep the full list in the tooltip if that would cover the next lead.
function numberRows(pin: Pin, numbers: string[], pins: Pin[], size: number)
{
  if (numbers.length < 2) { return numbers; }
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

const markerRadius = 6.35; // 25 mil in drawing units

function Lead({ shape, length, side }: { shape: string; length: number; side: number }) {
  const radius = Math.min(length / 2, markerRadius);
  const inverted = shape === "inverted" || shape === "inverted_clock";
  const high = shape === "edge_clock_high";
  const clock = shape === "clock" || shape === "clock_low" || shape === "inverted_clock" || high;
  const low = shape === "input_low" || shape === "clock_low";
  // A low input has a perpendicular outer edge. A low output uses the
  // symbol border for that edge. Both point up or left in sheet coordinates.
  const span = 2 * radius;
  return <g fill="none" stroke="currentColor" strokeWidth={1.524} data-lead-shape={shape}>
    <line x2={inverted || high ? length - span : length} />
    {inverted && <circle cx={length-radius} r={radius} />}
    {clock && <path transform={`translate(${length} 0)`} d={`M 0 ${-radius} L ${high ? -span : span} 0 L 0 ${radius}`} />}
    {low && <path d={`M ${length-span} 0 v ${side*span} L ${length} 0`} />}
    {shape === "output_low" && <path d={`M ${length} ${side*span} L ${length-span} 0`} />}
    {shape === "non_logic" && <path transform={`translate(${length} 0)`} d="M -6.35 -6.35 L 6.35 6.35 M -6.35 6.35 L 6.35 -6.35" />}
  </g>;
}

function Terminal({ pin, art, group, pins }: { pin: Pin; art: Artwork; group: Pin[]; pins: Pin[] })
{
  const length = units(pin.length_nm);
  const flip = pin.angle === 180 || pin.angle === 270;
  const nameInside = art.name_offset_nm > 0;
  // An unsupported group is drawn as individual pins so its mismatched
  // hidden members remain identifiable in the library preview.
  const numbered = group.filter(p => p.number_size_nm > 0 && (p === pin || !p.hidden || pin.show_stack_numbers));
  const numberSize = units(numbered[0]?.number_size_nm ?? 0) * 1.2;
  const rows = numberRows(pin,numbered.map(p => p.number),pins,numberSize);
  const fit = rows.length === 1 && rows[0] !== pin.number && rows[0].length*numberSize*0.6 > length && length > 0;
  const nameSize = units(group.find(p => !p.hidden && p.name_size_nm > 0)?.name_size_nm ?? pin.name_size_nm) * 1.2;
  const low = ["input_low","clock_low","output_low"].includes(pin.shape);
  const numberOffset = low ? Math.min(length, 2 * markerRadius) + 2.5 : 2.5;
  const side = flip ? 1 : -1;
  return <g data-library-pin={pin.number} transform={`translate(${svg(pin.position_nm)}) rotate(${-pin.angle})`} opacity={pin.hidden ? 0.4 : 1}>
    <title>{group.map(p => p.number).join(", ")} {pin.name}</title>
    <Lead shape={pin.shape} length={length} side={side} />
    {pin.electrical === "no_connect"
      ? <path data-library-no-connect="" d="M -4 -4 L 4 4 M -4 4 L 4 -4" stroke="currentColor" strokeWidth={1.524} fill="none" />
      : <circle r={1.8} />}
    {art.show_numbers && rows.length > 0 && pin.number !== "~" && <text textAnchor="middle" fontSize={numberSize * (fit ? 0.85 : 1)}
      textLength={fit ? length : undefined} lengthAdjust="spacingAndGlyphs"
      transform={`translate(${length/2} ${side*numberOffset}) rotate(${flip ? 180 : 0})`}>
      {rows.length > 1 ? rows.map((number,i) => <tspan key={i} x={0}
        y={(i+1-rows.length)*numberSize*1.1}>{number}</tspan>) : rows[0]}
    </text>}
    {art.show_names && nameSize > 0 && pin.name !== "~" && <text fontSize={nameSize} dominantBaseline="central"
      textAnchor={nameInside ? flip ? "end" : "start" : "middle"}
      transform={`translate(${nameInside ? length + Math.max(units(art.name_offset_nm), nameSize * 0.25) : length/2} ${nameInside ? 0 : -side*nameSize*0.65}) rotate(${flip ? 180 : 0})`}>{formattedLabel(pin.name)}</text>}
  </g>;
}

export function visible(item: { unit: number; style: number }, unit: number, style: number)
{
  return (!item.unit || item.unit === unit) && (!item.style || item.style === style);
}

export function schematicPins(symbol: SymbolPart, unit: number, style: number)
{
  const pads = symbol.pins.filter(p => visible(p,unit,style)
    && !(p.hidden && (p.electrical === "no_connect" || (p.electrical === "free" && !p.functions?.length))));
  if (symbol.power && pads.length === 1) { return [{ ...pads[0], hidden:false }]; }
  return pads.filter(p => !p.hidden || p.electrical !== "power_in");
}

export function LibraryDrawing({ pins, artwork }: { pins: Pin[]; artwork: Artwork })
{
  const { stacks } = pinStacks(pins);
  // KiCad may serialize the body after the segments or labels it surrounds.
  // Preserve the order within each layer and leave the source drawing untouched.
  const backgrounds: ReactNode[] = [], details: ReactNode[] = [];
  artwork.graphics.forEach((graphic, i) =>
  {
    const layer = graphic.fill.kind === "background" ? backgrounds : details;
    layer.push(<Shape key={i} graphic={graphic} />);
  });
  return <g strokeLinejoin="round" strokeLinecap="round" fill="currentColor">
    {backgrounds}
    {details}
    {pins.map((pin,i) => stacks && !stacks.has(pin) ? null :
      <Terminal key={i} pins={pins} pin={pin} art={artwork} group={stacks?.get(pin) ?? [pin]} />)}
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

const connectorStyles = new Set(connectorStyleNames.trim().split(/\r?\n/));

function previewReference(symbol: SymbolPart, style: number, iecReference?: string)
{
  const raw = symbol.fields.find(f => f.name === "Reference")?.value.trim();
  if (!raw || raw.startsWith("#") || raw === "~" || symbol.power) { return ""; }
  if (!/^[a-zA-Z]+\??$/.test(raw)) { return raw; }
  const name = symbol.body_styles[style-1];
  const iec = name === "IEC 60617" || ((raw === "J" || raw === "J?") && connectorStyles.has(name));
  const prefix = iec && iecReference ? iecReference : raw;
  return prefix.replace(/\?$/, "") + "?";
}

export function SymbolPreview({ symbol, unit, style, iecReference, focus, reset }: {
  symbol: SymbolPart; unit: number; style: number; iecReference?: string; focus?: string; reset?: () => void;
})
{
  const group = useRef<SVGGElement>(null);
  const [box,setBox] = useState("0 0 1 1");
  const [label,setLabel] = useState<{ x: number; y: number; size: number }>();
  const reference = previewReference(symbol, style, iecReference);
  const pins = schematicPins(symbol,unit,style);
  const graphics = symbol.artwork.graphics.filter(g => visible(g,unit,style));
  useLayoutEffect(() =>
  {
    if (!group.current) { return; }
    const anchor = focus && [...(pinStacks(pins).stacks ?? [])].find(([,pads]) => pads.some(p => p.number === focus))?.[0];
    const target = focus && pinBox(group.current,anchor ? anchor.number : focus);
    const { x,y,width,height } = target || group.current.getBBox();
    const pad = Math.max(target ? units(3000000) : units(1000000), Math.max(width,height) * 0.05);
    const size = reference && !target ? Math.max(units(1800000), Math.max(width,height) * 0.075) : 0;
    const span = Math.max(width, size * reference.length);
    const top = size * 1.2;
    setLabel(size ? { x: x+width/2, y: y-pad, size } : undefined);
    setBox([x+(width-span)/2-pad,y-pad-top,span+2*pad,height+2*pad+top].join(" "));
  }, [symbol,unit,style,focus,reference]);
  if (!pins.length && !graphics.length) { return null; }
  return <figure><svg role="img" aria-label="Symbol preview" viewBox={box}>
    <g ref={group}><LibraryDrawing pins={pins} artwork={{ ...symbol.artwork, graphics }} /></g>
    {label && <text x={label.x} y={label.y} fontSize={label.size} textAnchor="middle" fill="currentColor" stroke="none">{reference}</text>}
  </svg><figcaption>{focus ? <>Pin {focus}<button type="button" onClick={reset}>Show whole symbol</button></> : "Symbol preview · mm"}</figcaption></figure>;
}
