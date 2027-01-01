import { RouteProjection, SheetRouteSession, sheet_route_policy } from "./wasm.ts";
import DockCommand from "./docking/commands.json";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { native, readAutoWire } from "./bridge";
import type { Edit, Point, Snapshot, Wire } from "./types";

type RouteEdit = Extract<Edit, { type: "wire" | "bus" | "drag" }>;
interface Route { wires: Wire[]; moved: { id: number; at: Point }[]; groups?: Snapshot["groups"] }

export function useSchematicRoute(sheet: Snapshot, edit: RouteEdit | undefined, preference?: boolean | null)
{
  const { documentId: id, interactiveOwner: owner } = sheet;
  const [dockSetting, setDockSetting] = useState<boolean>();
  const [reply, setReply] = useState<{ sheet: Snapshot; edit: RouteEdit; route?: Route; warning?: string }>();
  const [session] = useState(() => new SheetRouteSession());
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
  const drag = edit?.type === "drag" ? edit : undefined;
  const setting = preference === undefined ? dockSetting : preference;
  const [autoWire, previewEnabled] = sheet_route_policy(JSON.stringify({
    preference: setting == null ? setting : Boolean(setting),
    drag: drag?.id, selected: drag?.selected, groups: drag && sheet.groups?.map(group => group.members),
  }));
  useEffect(() =>
  {
    if (!native || !id || !owner || !previewEnabled || !edit) { setReply(undefined); return; }
    let active = true;
    // Send at most one snapped point per frame. A slow request cannot queue
    // every intermediate point or paint over a newer gesture.
    const request = () =>
    {
      if (!session.reserve()) { frame = requestAnimationFrame(request); return; }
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
      }).finally(() => { session.complete(); });
    };
    let frame = requestAnimationFrame(request);
    return () => { active = false; cancelAnimationFrame(frame); };
  }, [id, owner, sheet, edit, previewEnabled, session]);
  const current = previewEnabled && reply?.sheet === sheet && reply.edit === edit ? reply : undefined;
  return { autoWire: !!autoWire, route: current?.route, warning: current?.warning };
}

// A drag returns the entire wire layer. Drawing a new wire returns just its
// dashed path, with any displaced components projected onto the existing sheet.
export function projectRoute(local: Snapshot, route: Route, dragging: boolean): Snapshot
{
  const projection = new RouteProjection();
  try
  {
    route.moved.forEach(({ id, at }, index) => projection.record(id, at.x, at.y, index));
    const parts = local.parts.map(part =>
    {
      const index = projection.part(part.id, part.at.x, part.at.y);
      return index == null ? part : { ...part, at: route.moved[index].at };
    });
    const wires = dragging ? route.wires : local.wires;
    if (dragging)
    {
      for (const { id, from, to } of wires) { projection.wire(id, from.x, from.y, to.x, to.y); }
      for (const { id, from } of local.wires) { projection.start(id, from.x, from.y); }
    }
    const virtualLabels = local.virtualLabels?.map(label =>
    {
      const at = label.at && projection.label(label.end.id, label.at.x, label.at.y);
      return at ? { ...label, at: { x: at[0], y: at[1] } } : label;
    });
    const netNames = local.netNames?.map(net =>
    {
      const at = net.wire == null ? undefined : projection.midpoint(net.wire);
      return at ? { ...net, at: { x: at[0], y: at[1] } } : net;
    });
    return { ...local, parts, wires, virtualLabels, netNames, groups: route.groups ?? local.groups };
  }
  finally { projection.free(); }
}
