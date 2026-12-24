import { useLayoutEffect, useRef, useState } from "react";
import { quantity } from "../instruments/controls/units";

export const left = 78;
const right = 68, height = 72;

export function usePlotSize()
{
  const panel = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState(816);
  useLayoutEffect(() =>
  {
    const node = panel.current;
    if (!node) { return; }
    const measure = () => setSize(Math.max(340, node.clientWidth));
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, []);
  const width = size - left - right;
  return { panel, width, size };
}

function scale(values: (number | null)[], phase: boolean, unit?: string)
{
  const valid = values.filter(v => v !== null);
  const low = valid.length ? Math.min(...valid) : 0;
  const high = valid.length ? Math.max(...valid) : 0;
  const mid = low / 2 + high / 2;
  const minimum = unit ? Math.abs(mid) * 0.001 || (high === low ? 1 : Number.MIN_VALUE) : (phase ? 0.1 : 0.5);
  const half = Math.max(minimum, (high - low) * 0.6);
  return [mid - half, mid, mid + half];
}

export function Trace({ width, values, cursor, top, label, phase = false, positions, unit, secondary = phase }:
  { width: number; values: (number | null)[]; cursor: number; top: number; label: string; phase?: boolean; positions?: number[]; unit?: string; secondary?: boolean })
{
  const ticks = scale(values, phase, unit);
  const x = (i: number) => left + width * (positions?.[i] ?? i / (values.length - 1));
  const y = (v: number) => top + height * (ticks[2] - v) / (ticks[2] - ticks[0]);
  const path = values.map((v, i) =>
  {
    if (v === null) { return ""; }
    const last = values[i - 1];
    const jump = last == null || (phase && Math.abs(last - v) > 180);
    return (jump ? "M" : "L") + x(i) + " " + y(v);
  }).join(" ");
  const point = values[cursor];
  return <g className={secondary ? "ac-phase" : "ac-level"}>
    <text x={left} y={top - 10} className="ac-label">{label}</text>
    {ticks.map((v, i) => <g key={i}>
      <text x={left - 10} y={y(v) + 4} textAnchor="end">{unit ? quantity(v, unit, 4) : Number(v.toFixed(3))}</text>
      <line x1={left} x2={left + width} y1={y(v)} y2={y(v)} />
    </g>)}
    <path d={path} fill="none" stroke="currentColor" strokeWidth="2.25" />
    {point !== null && <circle cx={x(cursor)} cy={y(point)} r="4" fill="currentColor" />}
  </g>;
}
