import type { Snapshot, SchematicGroup } from "./types";

// Each group includes its descendants. Its immediate children partition the
// members that can only be selected and moved as a unit at this level.
export function groupScope(sheet: Snapshot)
{
  const groups = sheet.format === "tsm" ? sheet.groups ?? [] : [];
  const active = groups.find(group => group.id === sheet.activeGroup);
  const children = groups.filter(group => (group.parent ?? null) === (active?.id ?? null));
  const child = new Map<number, SchematicGroup>();
  for (const group of children) { for (const id of group.members) { child.set(id, group); } }
  const inside = active && new Set(active.members);
  if (inside)
  {
    for (const label of sheet.virtualLabels ?? [])
    {
      if (label.id != null && inside.has(label.end.id)) { inside.add(label.id); }
    }
  }
  const outside = (id: number) => inside !== undefined && !inside.has(id);
  const direct = (id: number) => !outside(id) && !child.has(id);
  const selected = new Set(sheet.selected);
  const selectedGroups = children.filter(group => group.members.some(id => selected.has(id)));
  const partial = sheet.selected.some(outside) || selectedGroups.some(group => !group.members.every(id => selected.has(id)));
  const canGroup = sheet.format === "tsm" && sheet.selected.every(direct) &&
    sheet.parts.filter(part => selected.has(part.id)).length >= 2;
  function expand(ids: number[])
  {
    if (!active && !children.length) { return ids; }
    const result = new Set<number>();
    for (const id of ids)
    {
      if (outside(id) || result.has(id)) { continue; }
      const owner = child.get(id);
      if (owner) { for (const member of owner.members) { result.add(member); } }
      else { result.add(id); }
    }
    return [...result].sort((a,b) => a-b);
  }
  return { groups, active, children, child, outside, direct, expand, selectedGroups, partial, canGroup };
}
