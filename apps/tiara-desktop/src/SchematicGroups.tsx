import { memo } from "react";
import { sheetExtents } from "./geometry.ts";
import { Rsx } from "./instruments/Rsx";
import type { Snapshot, SchematicGroup } from "./types";
import "./schematicGroups.css";

export const GroupFrames = memo(function GroupFrames({ sheet, enabled, select }: {
  sheet: Snapshot; enabled: boolean; select: (group: SchematicGroup, add: boolean) => void;
})
{
  if (!sheet.groups?.length) return null;
  return <Rsx svg view="SheetGroupFrames" snapshot={{
    groups: sheet.groups, active: sheet.activeGroup, selected: sheet.selected, enabled, objects: sheetExtents(sheet),
  }} send={({ id, add }: { id: number; add: boolean }) => {
    const group = sheet.groups?.find(item => item.id === id);
    if (group) select(group, add);
  }} />;
});

export function GroupPorts({ sheet, pending }: { sheet: Snapshot; pending: boolean })
{
  if (!sheet.groups?.length) return null;
  return <Rsx svg view="SheetGroupPorts" snapshot={{
    groups: sheet.groups, active: sheet.activeGroup,
    parts: pending ? sheet.parts.map(({ id, at, rotation, mirrored, pins }) => ({ id, at, rotation, mirrored, pins })) : [],
    wires: pending ? sheet.wires.map(({ id, from, to }) => [id, from, to]) : [],
  }} />;
}
