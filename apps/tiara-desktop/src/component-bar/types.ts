import type { LibrarySnapshot, Snapshot } from "../types";

export interface Component
{
  kind: "component";
  name: string;
  code: number;
  handler: string;
  source: string;
  icon: number;
  path: string;
}
export interface Group { kind: "group"; name: string; visible: boolean; icon: string }
export type Item = Group | Component | { kind: "include"; name: string };
export type Row = Item & { id: number };
export interface View
{
  session: string;
  revision: number;
  files: { id: number; name: string; installed: boolean; dirty: boolean; issue: string | null; canDelete: boolean }[];
  active: number | null;
  rows: Row[];
  templates: { label: string; item: Component }[];
  categories: string[];
  dirty: boolean;
  macro?: Component | null;
}
export type Change =
  | { op: "addGroup"; item: Group }
  | { op: "add"; parent: number; item: Component }
  | { op: "replace"; id: number; item: Item }
  | { op: "duplicate"; id: number; name: string }
  | { op: "remove"; id: number }
  | { op: "move"; id: number; up: boolean };

export type Request =
  | { kind: "select"; id: number }
  | { kind: "create"; name: string }
  | { kind: "edit"; change: Change }
  | { kind: "deleteFile" | "reset" | "defaults" | "browse" | "save" | "close" };
export type Action = { kind: "open" } | (Request & { session: string; revision: number });
export interface LibraryReload { library: LibrarySnapshot; document: Snapshot; message: string }
export type Reply = { type: "dialog"; view: View } | { type: "saved"; reload: LibraryReload } | { type: "closed" };
