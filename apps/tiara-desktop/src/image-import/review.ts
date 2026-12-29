import type { Candidate, Kind, NetLabel, Part, Point, Scan, Wire } from "./types";

export const sections = { parts: "Components", wires: "Wires", labels: "Net labels" } as const;
export const kinds = { R: "Resistor", V: "DC voltage source", C: "Capacitor", L: "Inductor", GND: "Ground" } as const;
export const limits = { parts: 128, wires: 512, labels: 128 };
export type Section = keyof Candidate;
export interface Row { section: Section; index: number }
export type Item = Part | Wire | NetLabel;

export const key = (point: Point) => point.x + "," + point.y;
export const pins = (item: Item) => "at" in item ? [item.at] : "kind" in item && item.kind === "GND" ? [item.a] : [item.a, item.b];
export const groups = Object.keys(sections) as Section[];

export function nextReference(circuit: Candidate, kind: Kind)
{
  if (kind === "GND") return "GND";
  const taken = new Set(circuit.parts.map(p => p.label.trim().toUpperCase()));
  let index = 1;
  while (taken.has(kind + index)) index++;
  return kind + index;
}

export function withPin(item: Item, index: number, point: Point): Item
{
  if ("at" in item) return { ...item, at: point };
  if ("kind" in item && item.kind === "GND") return { ...item, a: point, b: point };
  return index === 0 ? { ...item, a: point } : { ...item, b: point };
}

export function inspect({ width, height }: Scan, circuit: Candidate)
{
  const contacts = new Map<string, number>();
  const refs = new Set<string>();
  const paths = new Set<string>();
  const issues: Record<Section, string[]> = { parts: [], labels: [], wires: [] };
  const junctions = new Map<number, Point>();
  let problem: (Row & { message: string }) | undefined;
  const bounded = ({ x, y }: Point) => Number.isInteger(x) && Number.isInteger(y) && x >= 0 && y >= 0 && x < width && y < height;
  const sites = [...circuit.parts.flatMap(pins), ...circuit.wires.flatMap(pins), ...circuit.labels.map(l => l.at)];
  for (const section of groups) {
    const items: Item[] = circuit[section];
    for (const [index, item] of items.entries()) {
      const points = pins(item);
      let message = "";
      if (!points.every(bounded)) message = "Use integer pixel coordinates inside the image.";
      else if ("at" in item) {
        if (!/^[a-zA-Z0-9_]{1,64}$/.test(item.text)) message = "Use up to 64 letters, numbers or underscores for the net name.";
        else if (!contacts.has(key(item.at))) message = "Move the label to a pin or wire endpoint.";
      } else if (points.length === 2) {
        const { a, b } = item;
        if (key(a) === key(b)) message = "The two endpoints must be distinct.";
        else if (a.x !== b.x && a.y !== b.y) message = "Align the two endpoints horizontally or vertically.";
        else if ("kind" in item) {
          const ref = item.label;
          if (ref[0] !== item.kind || !/^\d{1,31}$/.test(ref.slice(1)) || refs.has(ref))
            message = `Enter a unique numbered reference such as ${item.kind}1.`;
          const unit = { V: "V", R: "Ω", C: "F", L: "H", GND: "" }[item.kind];
          const text = item.value.trim();
          const number = text.endsWith(unit) ? text.slice(0, -1).trimEnd() : text;
          const match = /^([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:e[+-]?\d+)?)(?:[fpnuµmkgt]|meg)?$/i.exec(number);
          if (!message && (!match || !Number.isFinite(Number(match[1])) || (item.kind !== "V" && Number(match[1]) <= 0)))
            message = "Enter a numeric component value with an optional engineering suffix.";
          refs.add(ref);
        } else {
          const path = [key(a), key(b)].sort().join("/");
          if (paths.has(path)) message = "Remove the duplicate wire.";
          paths.add(path);
        }
        if (!message) {
          const inside = sites.find(p => a.x === b.x ? p.x === a.x && (a.y - p.y) * (b.y - p.y) < 0
            : p.y === a.y && (a.x - p.x) * (b.x - p.x) < 0);
          if (inside && section === "wires") {
            junctions.set(index, inside);
            message = `Split the wire at (${key(inside)}) or move the endpoint.`;
          } else if (inside) message = `Move the endpoint at (${key(inside)}) outside the component.`;
        }
      }
      if (!message) {
        for (const point of points) contacts.set(key(point), (contacts.get(key(point)) ?? 0) + 1);
      } else {
        issues[section][index] = message;
        problem ??= { section, index, message };
      }
    }
  }
  const open = Array.from(contacts.values()).filter(count => count === 1).length;
  return { issues, problem, open, junctions };
}
