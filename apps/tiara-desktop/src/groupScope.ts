import { expand_schematic_groups, schematic_group_scope } from "./wasm.ts";
import type { Snapshot } from "./types";

type ScopeResponse = {
  active: number | null; children: number[]; child: [number, number][];
  inside: number[] | null; selectedGroups: number[]; partial: boolean; canGroup: boolean;
};

export function groupScope(sheet: Snapshot) {
  const draft = sheet.format === "tsm";
  const groups = draft ? sheet.groups ?? [] : [];
  const scope: ScopeResponse = JSON.parse(schematic_group_scope(JSON.stringify({
    groups, active: sheet.activeGroup, selected: sheet.selected, draft,
    labels: draft && sheet.activeGroup != null ? sheet.virtualLabels ?? [] : [],
    parts: draft && sheet.selected.length >= 2 ? sheet.parts.map(part => part.id) : [],
  })));
  const active = scope.active == null ? undefined : groups[scope.active];
  const children = scope.children.map(index => groups[index]);
  const child = new Map(scope.child.map(([id, index]) => [id, groups[index]]));
  const inside = scope.inside && new Set(scope.inside);
  const outside = (id: number) => inside !== null && !inside.has(id);
  const direct = (id: number) => !outside(id) && !child.has(id);
  const expand = (ids: number[]): number[] => !active && !children.length ? ids :
    JSON.parse(expand_schematic_groups(JSON.stringify({ ids, children, inside: scope.inside })));
  return { groups, active, children, child, outside, direct, expand,
    selectedGroups: scope.selectedGroups.map(index => groups[index]), partial: scope.partial, canGroup: scope.canGroup };
}
