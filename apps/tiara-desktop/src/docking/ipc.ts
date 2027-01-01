import DockCommand from "./commands.json";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { pythonDockId } from "../python-shell/dockId";
import type { Edit, Snapshot } from "../types";

export const desktop = isTauri() && !/Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
export const dockOpen = (id: string, panel?: { panelDockId: string; panelSession: string }) =>
  invoke<void>(DockCommand.DockOpen, { id, ...panel, pythonDockId: id === "python" ? pythonDockId : undefined });
export const dockDone = (id: string, panelDockId?: string, ready?: boolean) =>
  invoke<void>(DockCommand.DockDone, { id, panelDockId, ready });
export const dockSnapshot = (id: string) => invoke<Snapshot>(DockCommand.DockSnapshot, { id });
export const dockEdit = (id: string, edit: Edit, owner?: string) => invoke<Snapshot>(DockCommand.DockEdit, { id, edit, owner });
export const dockSave = (id: string, owner?: string, saveAs = false) => invoke<Snapshot>(DockCommand.DockSave, { id, owner, saveAs });

export function watchDock(event: "return" | "refresh", notify: (id: string) => void, error: (message: string) => void) {
  if (!desktop) { return; }
  let alive = true;
  const subscription = listen<string>("tiara:dock-" + event, ({ payload }) => { if (alive) { notify(payload); } });
  void subscription.catch(reason => error(String(reason)));
  return () => { alive = false; void subscription.then(stop => stop()).catch(() => {}); };
}
