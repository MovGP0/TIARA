import type { ConnectionEnd, Part, Point, Snapshot, Wire } from "../types";
import { orientPoint } from "../symbolGeometry";

export function pinPaths(part: Part, index: number)
{
  const symbol = part.catalogue?.symbol;
  const library = symbol && typeof symbol === "object" && "Library" in symbol ? symbol.Library : undefined;
  const number = library ? library.numbers[index] : String(index + 1);
  const name = library ? library.pin_names[index] : part.pins[index].name;
  return { numbered: part.label + "." + number, named: name && part.label + ":" + name };
}

export function endpointName(sheet: Snapshot, end: ConnectionEnd)
{
  if (end.pin == null) { return "W" + end.id; }
  const part = sheet.parts.find(item => item.id === end.id);
  if (!part?.pins[end.pin - 1]) { return undefined; }
  return pinPaths(part, end.pin - 1).numbered;
}

export function sameEnd(a: ConnectionEnd, b: ConnectionEnd)
{
  return a.id === b.id && a.pin === b.pin;
}

export function pinPoint(part: Part, index: number): Point
{
  const offset = orientPoint(part, part.pins[index].offset);
  return { x: part.at.x + offset.x, y: part.at.y + offset.y };
}

export function anchors(end: ConnectionEnd, parts: Map<number, Part>, wires: Map<number, Wire>): Point[]
{
  if (end.pin == null)
  {
    const wire = wires.get(end.id);
    return wire ? [wire.from, wire.to] : [];
  }
  const part = parts.get(end.id);
  return part?.pins[end.pin - 1] ? [pinPoint(part, end.pin - 1)] : [];
}

// A wire can appear on either side. Use the same endpoint pair regardless of
// which side is selected, including equal-distance ties.
export function nearestPair(from: Point[], to: Point[])
{
  let nearest: { from: Point; to: Point } | undefined;
  let distance = Infinity;
  for (const a of from)
  {
    for (const b of to)
    {
      const d = (b.x - a.x) ** 2 + (b.y - a.y) ** 2;
      if (d < distance) { distance = d; nearest = { from: a, to: b }; }
    }
  }
  return nearest;
}
