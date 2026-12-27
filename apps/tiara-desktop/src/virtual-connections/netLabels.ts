import type { ConnectionEnd, Edit, Point, Snapshot, VirtualLabel } from "../types";
import { pinPoint, sameEnd } from "./terminals";

export interface LabelTarget
{
  end: ConnectionEnd;
  offset: Point;
  existing?: VirtualLabel;
}

/** Place new labels above a pin or the clicked point on a wire. Keep previous labels in place. */
export function newLabel(sheet: Snapshot, end: ConnectionEnd, at?: Point): LabelTarget
{
  const wire = end.pin == null ? sheet.wires.find(item => item.id === end.id) : undefined;
  const part = end.pin == null ? undefined : sheet.parts.find(item => item.id === end.id);
  const pin = part && end.pin != null ? pinPoint(part, end.pin - 1) : undefined;
  const vertical = wire && wire.from.x === wire.to.x;
  const offset = wire ? {
    x: (at?.x ?? Math.round((wire.from.x + wire.to.x) / 2)) - wire.from.x + (vertical ? 1 : 0),
    y: (at?.y ?? Math.round((wire.from.y + wire.to.y) / 2)) - wire.from.y - (vertical ? 0 : 1),
  } : { x: pin && part && pin.x > part.at.x ? 1 : -1, y: pin && part && pin.y > part.at.y ? 1 : -1 };
  const occupied = new Set((sheet.virtualLabels ?? []).filter(item =>
    sameEnd(item.end, end) && item.offset?.x === offset.x).map(item => item.offset?.y));
  const spacing = part && offset.y > 0 ? 2 : -2;
  while (occupied.has(offset.y)) { offset.y += spacing; }
  return { end, offset };
}

export function editLabel(existing: VirtualLabel): LabelTarget
{
  return { end: existing.end, offset: existing.offset ?? { x: 0, y: 0 }, existing };
}

export function labelEdit(owner: string, { existing, end, offset }: LabelTarget, label: string): Edit
{
  if (existing && existing.id == null) { return { type: "virtualLabel", owner, end, label }; }
  return { type: "netLabel", owner, id: existing?.id, end, offset, label };
}

export function labelTarget(sheet: Snapshot, target: Element, at: Point): LabelTarget | undefined
{
  const labelId = target.closest("[data-net-label-id]")?.getAttribute("data-net-label-id");
  if (labelId)
  {
    const binding = sheet.virtualLabels?.find(item => item.id === Number(labelId));
    if (binding) { return editLabel(binding); }
  }
  const wireId = target.closest("[data-wire-id]")?.getAttribute("data-wire-id");
  const wire = sheet.wires.find(item => item.id === Number(wireId));
  if (wire && wire.kind !== "Bus") { return newLabel(sheet, { id: wire.id }, at); }
  const partId = target.closest("[data-part-id]")?.getAttribute("data-part-id");
  const part = sheet.parts.find(item => item.id === Number(partId));
  if (!part || part.hidden || part.locked) { return undefined; }
  const index = part.pins.findIndex((_, i) =>
  {
    const pin = pinPoint(part, i);
    return pin.x === at.x && pin.y === at.y;
  });
  return index < 0 ? undefined : newLabel(sheet, { id: part.id, pin: index + 1 });
}
