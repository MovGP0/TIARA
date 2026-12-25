import { memo } from "react";
import { GRID } from "../geometry";
import type { Snapshot } from "../types";
import { anchors, nearestPair } from "./terminals";
import "./virtual-connections.css";

export const VirtualConnections = memo(function VirtualConnections({ sheet }: { sheet: Snapshot })
{
  const { virtualLabels = [], virtualLinks = [] } = sheet;
  if (!virtualLabels.length && !virtualLinks.length) { return null; }
  const parts = new Map(sheet.parts.map(part => [part.id, part]));
  const wires = new Map(sheet.wires.map(wire => [wire.id, wire]));
  const selected = new Set(sheet.selected);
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
    {virtualLabels.map(({ end, label, error }) =>
    {
      const [a, b] = anchors(end, parts, wires);
      if (!a) { return null; }
      const origin = parts.get(end.id)?.at;
      const left = origin && a.x < origin.x;
      // Wire labels stay at the midpoint. Pin labels face away from the body
      // and remain upright when symbols rotate or mirror.
      const x = b ? (a.x + b.x) * GRID / 2 : a.x * GRID;
      const y = b ? (a.y + b.y) * GRID / 2 : a.y * GRID;
      const horizontal = b && b.y === a.y;
      const below = origin && a.x === origin.x && a.y > origin.y;
      return <text key={end.id + "/" + end.pin} className="virtual-label" data-virtual-label-for={end.id}
        data-unresolved={!!error} x={x} y={y} dx={horizontal ? 0 : left ? -7 : 7} dy={below ? 11 : horizontal ? -6 : -4}
        textAnchor={horizontal ? "middle" : left ? "end" : "start"} aria-label={error ? label + " — " + error : label}>
        {error ? "⚠ " : ""}{label}
      </text>;
    })}
  </>;
});
