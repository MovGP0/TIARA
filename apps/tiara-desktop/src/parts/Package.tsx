import type { Part } from "../types";
import type { PackageBonds } from "./types";

export function packages(parts: Part[], library: string | undefined, name: string, bonds: PackageBonds)
{
  const result = new Map<number, Map<number, string>>();
  for (const part of parts)
  {
    const item = part.catalogue;
    if (!item || item.category !== library || item.name !== name || item.symbol === "Unresolved" || !("Library" in item.symbol)) { continue; }
    const { drawing, unit } = item.symbol.Library;
    const group = drawing?.package;
    if (!group || JSON.stringify(group.bonds) !== JSON.stringify(bonds)) { continue; }
    const members = result.get(group.instance) ?? new Map<number, string>();
    members.set(unit, part.label);
    result.set(group.instance, members);
  }
  return result;
}

export function PackagePads({ bonds, instance }: { bonds: PackageBonds; instance?: number })
{
  if (!bonds.length)
  {
    return <div className="pad-bonds" role="group" aria-label="Package connections">
      {instance && <strong>Package #{instance}</strong>}
      <strong>Separate pads in one package</strong>
      <small>These units share a footprint. Their pads stay electrically separate.</small>
    </div>;
  }
  return <div className="pad-bonds" role="group" aria-label="Package connections">
    <strong>{instance ? `Package #${instance}` : "Shared package pads"}</strong>
    <ul>{bonds.map(group => <li key={group[0][1]}>{group.map(([u, n]) => `Unit ${u} pad ${n}`).join(" ↔ ")}</li>)}</ul>
    <small>Only placed units of the same package share these connections.</small>
  </div>;
}
