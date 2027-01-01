import { useMemo } from "react";
import { groupScope } from "../groupScope";
import { paths } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import type { Edit, Snapshot } from "../types";
import { ToolPanel, type ToolDock } from "./ToolWindows";
import "./groups.css";

type Props = { dock: ToolDock; sheet: Snapshot; editable: boolean; edit: (action: Edit) => Promise<void> };
const icons = { chevron: paths.chevron, circuit: paths.circuit, groups: paths.groups };

export function Groups({ dock, sheet, editable, edit }: Props) {
  const snapshot = useMemo(() => {
    if (!dock.visible || sheet.format !== "tsm") return null;
    const { groups, active, canGroup } = groupScope(sheet);
    return {
      icons, editable, active: active?.id, owner: sheet.interactiveOwner, groups, canGroup, selected: sheet.selected,
      parts: sheet.parts.map(({ id, label, kind }) => ({ id, label, kind })), wires: sheet.wires.length,
    };
  }, [sheet, dock.visible, editable]);
  return <ToolPanel dock={dock}>
    {dock.visible && (snapshot
      ? <Rsx view="SchematicGroupTree" key={sheet.interactiveOwner ?? sheet.documentId} snapshot={snapshot}
          send={async (commands: Edit[]) => { for (const command of commands) await edit(command); }} />
      : <p className="groups-help">Open a TIARA draft to manage groups.</p>)}
  </ToolPanel>;
}
