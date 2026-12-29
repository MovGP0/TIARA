import { useRef, type PointerEvent } from "react";
import { groups, pins, type Item, type Row } from "./review";
import type { Candidate, Point, Scan } from "./types";

interface Props {
  image: Scan;
  circuit: Candidate;
  selected: Row;
  select: (row: Row) => void;
  move: (index: number, point: Point) => void;
  visible: boolean;
  zoom: number;
}

export function Overlay({ image, circuit, selected, select, move, visible, zoom }: Props)
{
  const { width, height, preview } = image;
  const chosen = circuit[selected.section][selected.index];
  const drag = useRef<{ pointer: number; pin: number } | null>(null);
  const size = Math.max(width, height * 1.4) / 140;
  const clamp = (n: number, max: number) => Number.isFinite(n) ? Math.min(max - 1, Math.max(0, Math.round(n))) : 0;
  const bound = (p: Point) => ({ x: clamp(p.x, width), y: clamp(p.y, height) });

  function follow(e: PointerEvent<SVGSVGElement>)
  {
    const matrix = e.currentTarget.getScreenCTM();
    if (!matrix || !chosen || drag.current?.pointer !== e.pointerId) return;
    const { pin } = drag.current;
    const point = bound(new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse()));
    let snapped = point;
    if (!e.altKey) {
      let radius = 10 / matrix.a;
      const other = pins(chosen)[1 - pin];
      if (other) {
        if (Math.abs(other.x - point.x) < radius) point.x = other.x;
        if (Math.abs(other.y - point.y) < radius) point.y = other.y;
      }
      for (const item of [...circuit.parts, ...circuit.wires]) {
        if (item === chosen) continue;
        for (const p of pins(item)) {
          const d = Math.hypot(p.x - point.x, p.y - point.y);
          if (d < radius) { radius = d; snapped = p; }
        }
      }
    }
    move(pin, snapped);
  }

  function mark(item: Item, row: Row)
  {
    const [a, b] = pins(item).map(bound);
    const active = row.section === selected.section && row.index === selected.index;
    const caption = "kind" in item ? [item.label || item.kind, item.value].filter(Boolean).join(" ")
      : "text" in item ? item.text || "?" : "";
    const x = b ? (a.x + b.x) / 2 : a.x;
    const y = b ? (a.y + b.y) / 2 : a.y;
    const length = b ? Math.hypot(b.x - a.x, b.y - a.y) : 0;
    const angle = b ? Math.atan2(b.y - a.y, b.x - a.x) * 180 / Math.PI : 0;
    return <g key={row.section + row.index} data-overlay={row.section} data-active={active}
      className="image-mark" onClick={() => select(row)}>
      <title>{caption || `Wire ${row.index + 1}`}</title>
      {b && row.section === "wires" && <>
        <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} strokeWidth={size * 2.8} stroke="transparent" />
        <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} strokeWidth={size} stroke="currentColor" opacity=".8" />
      </>}
      {"kind" in item && <g transform={`translate(${x} ${y}) rotate(${angle})`} stroke="currentColor"
        strokeWidth={size * .55} fill="currentColor" fillOpacity=".15">
        {item.kind === "V" || !b ? <circle r={Math.max(size * 2, length / 2 + size)} /> :
          <rect x={-length / 2 - size} y={-size * 4} width={length + size * 2} height={size * 8} rx={size} />}
      </g>}
      {pins(item).map(bound).map((point, i) => <circle key={i} cx={point.x} cy={point.y} r={size * .86}
        fill="currentColor" stroke="white" strokeWidth={size * .3} />)}
      {caption && <text x={Math.max(size * 4, Math.min(width - size * 4, x + ("kind" in item && item.kind === "GND" ? size * 6 : 0)))}
        y={Math.max(size * 3, Math.min(height - size, y + (b ? size * .85 : -size * 2.6)))}
        fontSize={size * 2.55} textAnchor="middle" fill="currentColor" stroke="white" strokeWidth={size * 1.1}
        paintOrder="stroke" strokeLinejoin="round" fontWeight="bold">{caption}</text>}
    </g>;
  }

  return <div className="image-viewport">
    <svg aria-label="Schematic preview" role="img" width={zoom + "%"} height={zoom + "%"} viewBox={`0 0 ${width} ${height}`}
      onPointerMove={follow} onLostPointerCapture={() => { drag.current = null; }}>
      <image href={preview} width={width} height={height} />
      {visible && <>
        {groups.map(section => circuit[section].map((item, index) => item !== chosen && mark(item, { section, index })))}
        {chosen && mark(chosen, selected)}
        {chosen && pins(chosen).map(bound).map(({ x, y }, i) => <g key={i} transform={`translate(${x} ${y})`}
          className="image-handle" data-pin={i} onPointerDown={e => {
            if (e.button || !e.isPrimary) return;
            e.preventDefault();
            drag.current = { pointer: e.pointerId, pin: i };
            e.currentTarget.ownerSVGElement!.setPointerCapture(e.pointerId);
          }}>
          <circle r={size * 1.9} fill="#6245ce" stroke="white" strokeWidth={size * .36} />
          <text textAnchor="middle" y={size * .83} fontWeight="bold" fontSize={size * 2.4} fill="white">
            {"kind" in chosen && chosen.kind === "V" ? i ? "−" : "+" : i ? "B" : "A"}
          </text>
        </g>)}
      </>}
    </svg>
  </div>;
}
