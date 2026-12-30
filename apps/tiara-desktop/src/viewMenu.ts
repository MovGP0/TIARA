import type { MenuItem } from "./MenuBar";

function sections(...groups: MenuItem[][]): MenuItem[]
{
  return groups.filter(group => group.length).flatMap((group, i) =>
    i ? [{ label: "-", separator: true }, ...group] : group);
}

/** Group the already resolved actions so availability, shortcuts and checks stay in sync. */
export function groupViewItems(items: MenuItem[]): MenuItem[]
{
  const remaining = new Set(items.filter(item => !item.separator));
  function take(...ids: string[]): MenuItem[]
  {
    return ids.flatMap(id => {
      const item = items.find(candidate => candidate.id === id);
      if (!item || !remaining.delete(item)) { return []; }
      if (id === "mnComponentBar") { return [{ ...item, label: "Components" }]; }
      if (id === "mnEditorOptions") { return [{ ...item, shortcut: "Ctrl+," }]; }
      return [item];
    });
  }

  const tools = sections(take("mnComponentBar", "view-templates", "view-groups", "view-properties", "view-results"),
    take("mnFaultManager"));
  const appearance = sections(take("mnToolBar", "mnLanguage"),
    take("theme-light", "theme-dark", "theme-contrast"), take("sheet-black", "plot-black"));
  const commands = take("Zoom", "mnRedraw", "view-analysis-results");
  const preferences = take("draft-drawing-preferences", "mnEditorOptions");
  const editor = sections(take("mnNormalView", "mnPageLayoutView"),
    take("mnGrid", "mnPinMarkers", "mnAppendValueToLabel", "mnAppendUnitToLabel",
      "mnAppendToleranceToLabel", "mnShowLabels", "mnShowWireIDs", "mnPackageNumbers", "mnNodeNumbers"),
    take("mnBreadBoardView", "mn3DView", "mn2DView"), [...remaining]);

  return sections([
    { id: "view-tools", label: "Tool Windows", children: tools },
    { id: "view-appearance", label: "Appearance", children: appearance },
    { id: "view-editor", label: "Active Editor", children: editor },
  ], commands, preferences);
}
