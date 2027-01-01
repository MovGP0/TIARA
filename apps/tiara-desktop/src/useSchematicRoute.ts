import DockCommand from "./docking/commands.json";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { native, readAutoWire } from "./bridge";
import type { Edit, Point, Snapshot, Wire } from "./types";

type RouteEdit = Extract<Edit, { type: "wire" | "bus" | "drag" }>;
interface Route { wires: Wire[]; moved: { id: number; at: Point }[]; groups?: Snapshot["groups"] }

export function useSchematicRoute(sheet: Snapshot, edit: RouteEdit | undefined, preference?: boolean | null)
{
  const { documentId: id, interactiveOwner: owner } = sheet;
  const [dockSetting, setDockSetting] = useState<boolean>();
  const [reply, setReply] = useState<{ sheet: Snapshot; edit: RouteEdit; route?: Route; warning?: string }>();
  const running = useRef(0);
  // Secondary panes do not own the Auto Wire menu. Read its current setting
  // once per gesture, including changes made in another window.
  const docked = preference === undefined && native && !!id && !!owner && !!edit;
  useEffect(() =>
  {
    if (!docked) { setDockSetting(undefined); return; }
    let active = true;
    void readAutoWire().then(value => { if (active) { setDockSetting(value !== false); } },
      () => { if (active) { setDockSetting(true); } });
    return () => { active = false; };
  }, [docked, id, owner]);
  const groupDrag = edit?.type === "drag" && sheet.groups?.some(group =>
    group.members.includes(edit.id) || (edit.selected.includes(edit.id) && edit.selected.some(id => group.members.includes(id))));
  const autoWire = groupDrag || (preference === undefined ? dockSetting : preference);
  const previewEnabled = autoWire || edit?.type === "drag";
  useEffect(() =>
  {
    if (!native || !id || !owner || !previewEnabled || !edit) { setReply(undefined); return; }
    let active = true;
    // Send at most one snapped point per frame. A slow request cannot queue
    // every intermediate point or paint over a newer gesture.
    const request = () =>
    {
      if (running.current >= 2) { frame = requestAnimationFrame(request); return; }
      running.current++;
      void invoke<Route>(DockCommand.PreviewSchematicRoute, { id, owner, edit }).then(route =>
      {
        if (active && Array.isArray(route?.wires) && Array.isArray(route.moved)) { setReply({ sheet, edit, route }); }
      }).catch(why =>
      {
        // An older host can lack the preview command. Actual routing refusals
        // should be visible before the user releases the mouse.
        if (active && typeof why === "string" && !why.includes(DockCommand.PreviewSchematicRoute))
        {
          setReply({ sheet, edit, warning: why });
        }
      }).finally(() => { running.current--; });
    };
    let frame = requestAnimationFrame(request);
    return () => { active = false; cancelAnimationFrame(frame); };
  }, [id, owner, sheet, edit, previewEnabled]);
  const current = previewEnabled && reply?.sheet === sheet && reply.edit === edit ? reply : undefined;
  return { autoWire: autoWire ?? true, route: current?.route, warning: current?.warning };
}

// A drag returns the entire wire layer. Drawing a new wire returns just its
// dashed path, with any displaced components projected onto the existing sheet.
export function projectRoute(local: Snapshot, route: Route, dragging: boolean): Snapshot
{
  const positions = new Map(route.moved.map(({ id, at }) => [id, at]));
  const shifts = new Map<number, Point>();
  const parts = local.parts.map(part =>
  {
    const at = positions.get(part.id);
    if (!at || (at.x === part.at.x && at.y === part.at.y)) { return part; }
    shifts.set(part.id, { x: at.x - part.at.x, y: at.y - part.at.y });
    return { ...part, at };
  });
  const wires = dragging ? route.wires : local.wires;
  const routed = new Map(dragging ? wires.map(wire => [wire.id, wire] as const) : []);
  if (dragging)
  {
    for (const { id, from } of local.wires)
    {
      const start = routed.get(id)?.from;
      if (start) { shifts.set(id, { x: start.x - from.x, y: start.y - from.y }); }
    }
  }
  const virtualLabels = local.virtualLabels?.map(label =>
  {
    const shift = shifts.get(label.end.id);
    return shift && label.at ? { ...label, at: { x: label.at.x + shift.x, y: label.at.y + shift.y } } : label;
  });
  const netNames = local.netNames?.map(net =>
  {
    const wire = net.wire == null ? undefined : routed.get(net.wire);
    return wire ? { ...net, at: { x: Math.trunc((wire.from.x + wire.to.x) / 2),
      y: Math.trunc((wire.from.y + wire.to.y) / 2) } } : net;
  });
  return { ...local, parts, wires, virtualLabels, netNames, groups: route.groups ?? local.groups };
}
