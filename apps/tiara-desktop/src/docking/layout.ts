import { dock_geometry, dock_move, dock_reconcile, dock_resize, dock_zone } from "../wasm.ts";

// The layout owns only tab identities. Documents and their undo stacks live in Workspace.
export interface Group { id: string; tabs: string[]; selected: string }
export interface Split { id: string; axis: "x" | "y"; ratio: number; first: Layout; second: Layout }
export type Layout = Group | Split;
export type Zone = "left" | "right" | "top" | "bottom" | "center";
export interface Target { group: string; zone: Zone; before?: string }

export function groups(node: Layout): Group[] {
  return "tabs" in node ? [node] : [...groups(node.first), ...groups(node.second)];
}

// Keep the React state reference on unchanged layouts, including nested splits
// whose Rust ratios may serialize with a trailing decimal.
export function reconcile(node: Layout, ids: string[], active: string): Layout {
  const saved = JSON.stringify(node);
  const next: Layout = JSON.parse(dock_reconcile(saved, ids, active));
  return JSON.stringify(next) === saved ? node : next;
}

export function move(node: Layout, tab: string, target: Target, key: string): Layout {
  const next = dock_move(JSON.stringify(node), tab, JSON.stringify(target), key);
  return next === undefined ? node : JSON.parse(next);
}

export function resize(node: Layout, id: string, ratio: number): Layout {
  return JSON.parse(dock_resize(JSON.stringify(node), id, ratio));
}

export interface Rect { left: number; top: number; width: number; height: number }
export function geometry(root: Layout, width: number, height: number): {
  panes: { group: Group; rect: Rect }[];
  bars: { split: Split; bounds: Rect; rect: Rect }[];
} {
  return JSON.parse(dock_geometry(JSON.stringify(root), width, height));
}

export function zoneAt(x: number, y: number): Zone {
  return JSON.parse(dock_zone(x, y));
}
