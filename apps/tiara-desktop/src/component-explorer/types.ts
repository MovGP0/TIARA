import type { ComponentProperties, Point, Snapshot } from "../types";

export interface ExplorerRow
{
  node: string;
  identity: string;
  parent: string | null;
  label: string;
  owner: string;
  part: number | null;
  propertiesAvailable: boolean;
}
export interface ExplorerInfo
{
  session: string;
  rows: ExplorerRow[];
  selected: string | null;
  query: string;
  searchAvailable: boolean;
}
export interface ExplorerReply
{
  info: ExplorerInfo | null;
  document: Snapshot | null;
  reveal: Point | null;
  properties: ComponentProperties | null;
}
export type ExplorerAction =
  | { type: "open" }
  | { type: "refresh"; session: string }
  | { type: "select" | "properties"; session: string; node: string }
  | { type: "search"; session: string; query: string; next: boolean }
  | { type: "close"; session: string };
