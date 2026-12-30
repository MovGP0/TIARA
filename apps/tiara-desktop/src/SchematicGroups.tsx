import { memo } from "react";
import { GRID, annotationBounds } from "./geometry";
import { worldBounds } from "./symbolGeometry";
import { pinPoint } from "./virtual-connections/terminals";
import type { Snapshot, SchematicGroup, Point, Bounds } from "./types";
import "./schematicGroups.css";

function frame(group: SchematicGroup, bounds: Map<number, Bounds>)
{
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const id of group.members)
  {
    const box = bounds.get(id);
    if (!box) { continue; }
    left = Math.min(left, box.left); top = Math.min(top, box.top);
    right = Math.max(right, box.right); bottom = Math.max(bottom, box.bottom);
  }
  if (!Number.isFinite(left)) { return undefined; }
  return { x: left * GRID - 14, y: top * GRID - 44, width: (right - left) * GRID + 28, height: (bottom - top) * GRID + 58 };
}

function endpoints(from: Point, to = from): Bounds
{
  return { left: Math.min(from.x, to.x), top: Math.min(from.y, to.y),
    right: Math.max(from.x, to.x), bottom: Math.max(from.y, to.y) };
}

export const GroupFrames = memo(function GroupFrames({ sheet, enabled, select }: {
  sheet: Snapshot; enabled: boolean; select: (group: SchematicGroup, add: boolean) => void;
})
{
  const groups = sheet.groups?.filter(group => (group.parent ?? null) === (sheet.activeGroup ?? null));
  if (!groups?.length) { return null; }
  const symbols = new Map(sheet.symbols.map(symbol => [symbol.id, symbol]));
  const bounds = new Map<number, Bounds>();
  for (const part of sheet.parts) { bounds.set(part.id, worldBounds(part, symbols.get(part.id))); }
  for (const wire of sheet.wires) { bounds.set(wire.id, endpoints(wire.from, wire.to)); }
  for (const item of [...sheet.shapes, ...sheet.notes]) { bounds.set(item.id, annotationBounds(item)); }
  for (const item of [...sheet.pictures ?? [], ...sheet.titleBlocks ?? []])
  {
    bounds.set(item.id, endpoints(item, { x: item.x + item.width, y: item.y + item.height }));
  }
  for (const label of sheet.virtualLabels ?? []) { if (label.id != null && label.at) { bounds.set(label.id, endpoints(label.at)); } }
  const selected = new Set(sheet.selected);
  return groups.map(group =>
  {
    const box = frame(group, bounds);
    if (!box) { return null; }
    const pressed = group.members.every(id => selected.has(id));
    const limit = Math.max(4, Math.floor((box.width - 16) / 7));
    return <g key={group.id} data-group-outline={group.id} className="group-outline"
      role="button" aria-label={"Select group " + group.name} aria-pressed={pressed} aria-disabled={!enabled}
      tabIndex={enabled ? 0 : undefined}
      onPointerDown={event => {
        if (!enabled || event.button !== 0 || !event.isPrimary) { return; }
        event.preventDefault(); event.stopPropagation();
        event.currentTarget.ownerSVGElement?.focus();
        select(group, event.shiftKey);
      }}
      onClick={event => { if (enabled && !event.detail) { select(group, event.shiftKey); } }}
      onKeyDown={event => {
        if (!enabled || (event.key !== "Enter" && event.key !== " ")) { return; }
        event.preventDefault(); event.stopPropagation();
        if (!event.repeat) { event.currentTarget.ownerSVGElement?.focus(); select(group, event.shiftKey); }
      }}>
      <title>{group.name} · Select the group, then drag a component or use the arrow keys.</title>
      <rect {...box} rx="6" className="group-frame" />
      <rect {...box} rx="6" className="group-hit" />
      <text x={box.x + 8} y={box.y + 4}>{group.name.length > limit ? group.name.slice(0, limit - 1) + "…" : group.name}</text>
    </g>;
  });
});

export function GroupPorts({ sheet, pending }: { sheet: Snapshot; pending: boolean })
{
  // Follow the physical anchor in the local drag drawing until the router
  // returns the complete, possibly re-segmented set of group contacts.
  const parts = pending && new Map(sheet.parts.map(part => [part.id, part]));
  const wires = pending && new Map(sheet.wires.map(wire => [wire.id, wire]));
  function position(port: SchematicGroup["ports"][number])
  {
    if (!parts || !wires) { return port.at; }
    const [kind, id, index] = port.key.split(":");
    const part = kind === "pin" && parts.get(Number(id));
    if (part && part.pins[Number(index)]) { return pinPoint(part, Number(index)); }
    const wire = kind === "wire" && wires.get(Number(id));
    return wire ? (index === "0" ? wire.from : wire.to) : port.at;
  }
  return sheet.groups?.map(group => (group.parent ?? null) === (sheet.activeGroup ?? null) || group.id === sheet.activeGroup
    ? <g key={group.id} data-group-ports={group.id} pointerEvents="none">
      {group.ports.map(port => {
        const at = position(port);
        return <g key={port.key} data-group-port={port.key} data-bus={port.bus}
          role="img" aria-label={group.name + (port.bus ? " bus port " : " port ") + port.key}
          transform={`translate(${at.x * GRID} ${at.y * GRID})`}>
          {port.bus ? <rect x={-5} y={-5} width={10} height={10} rx={1} /> : <circle r={5} />}
        </g>;
      })}
    </g> : null);
}
