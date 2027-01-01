import { Rsx } from "../instruments/Rsx";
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
  return <Rsx view="PackagePadsView" snapshot={{ bonds, instance }} />;
}
