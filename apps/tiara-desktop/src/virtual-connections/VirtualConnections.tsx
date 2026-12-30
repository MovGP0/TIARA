import { memo } from "react";
import { GRID } from "../geometry";
import type { Point, Snapshot } from "../types";
import { anchors, nearestPair } from "./terminals";
import "./virtual-connections.css";

function attach(at: Point, a: Point, b?: Point)
{
  if (!b) { return a; }
  const dx = b.x - a.x, dy = b.y - a.y;
  const t = Math.max(0, Math.min(1, ((at.x - a.x) * dx + (at.y - a.y) * dy) / (dx * dx + dy * dy || 1)));
  return { x: a.x + t * dx, y: a.y + t * dy };
}

export const VirtualConnections = memo(function VirtualConnections({ sheet, outside }: {
  outside?: (id: number) => boolean;
  sheet: Pick<Snapshot, "parts" | "wires" | "selected" | "virtualLabels" | "virtualLinks">;
})
{
  const { virtualLabels = [], virtualLinks = [] } = sheet;
  if (!virtualLabels.length && !virtualLinks.length) { return null; }
  const parts = new Map(sheet.parts.map(part => [part.id, part]));
  const wires = new Map(sheet.wires.map(wire => [wire.id, wire]));
  const selected = new Set(sheet.selected);
  for (const binding of virtualLabels)
  {
    if (binding.id != null && selected.has(binding.id)) { selected.add(binding.end.id); }
  }
  return <>
    {!!selected.size && virtualLinks.map(({ from, to }) =>
    {
      if (!selected.has(from.id) && !selected.has(to.id)) { return null; }
      const pair = nearestPair(anchors(from, parts, wires), anchors(to, parts, wires));
      if (!pair) { return null; }
      const key = [from.id, from.pin, to.id, to.pin].join("/");
      return <line key={key} className="virtual-guide" aria-hidden="true"
        x1={pair.from.x * GRID} y1={pair.from.y * GRID} x2={pair.to.x * GRID} y2={pair.to.y * GRID} />;
    })}
    {virtualLabels.map(({ id, end, label, error, at, offset }) =>
    {
      const [attached, b] = anchors(end, parts, wires);
      // A standalone clipboard label retains its original anchor, but not the part or wire.
      const a = attached ?? (at && offset && { x: at.x - offset.x, y: at.y - offset.y });
      if (!a) { return null; }
      const origin = parts.get(end.id)?.at;
      const left = origin && a.x < origin.x;
      if (id != null && at)
      {
        const anchor = attach(at, a, b);
        const reverse = at.x < anchor.x || (at.x === anchor.x && left);
        return <g key={id} className="net-label" data-net-label-id={id} data-selected={selected.has(id)} data-label-owner={end.id}
          data-outside-group={outside?.(id) || undefined}>
          {!attached && <circle cx={anchor.x * GRID} cy={anchor.y * GRID} r="3" />}
          <line x1={anchor.x * GRID} y1={anchor.y * GRID} x2={at.x * GRID} y2={at.y * GRID} />
          <circle cx={at.x * GRID} cy={at.y * GRID} r="2" />
          <text className="virtual-label" data-virtual-label-for={end.id} data-unresolved={!!error}
            x={at.x * GRID} y={at.y * GRID} dx={reverse ? -5 : 5} dy={3}
            textAnchor={reverse ? "end" : "start"} aria-label={error ? label + " — " + error : label}>
            {error ? "⚠ " : ""}{label}
          </text>
        </g>;
      }
      // Wire labels stay at the midpoint. Pin labels face away from the body
      // and remain upright when symbols rotate or mirror.
      const x = b ? (a.x + b.x) * GRID / 2 : a.x * GRID;
      const y = b ? (a.y + b.y) * GRID / 2 : a.y * GRID;
      const horizontal = b && b.y === a.y;
      const below = origin && a.x === origin.x && a.y > origin.y;
      return <text key={end.id + "/" + end.pin} className="virtual-label" data-virtual-label-for={end.id}
        data-outside-group={outside?.(end.id) || undefined}
        data-unresolved={!!error} x={x} y={y} dx={horizontal ? 0 : left ? -7 : 7} dy={below ? 11 : horizontal ? -6 : -4}
        textAnchor={horizontal ? "middle" : left ? "end" : "start"} aria-label={error ? label + " — " + error : label}>
        {error ? "⚠ " : ""}{label}
      </text>;
    })}
  </>;
});
