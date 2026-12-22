import type { Kind, ModelPreview, Tool } from "../types";

export type MatchPosition = "start" | "anywhere" | "end";
export type FinderSelection = { type: "select"; id: number } | { type: "step"; delta: number } | { type: "first" } | { type: "last" } | { type: "page"; offset: number };
export interface FinderInfo
{
  session: string;
  revision: string;
  query: string;
  position: MatchPosition | null;
  history: string[];
  entries: { componentId: number; name: string; category: string }[];
  total: number;
  offset: number;
  limit: number;
  selected: number | null;
  selectedIndex: number | null;
  searched: boolean;
  canInsert: boolean;
  helpAvailable: boolean;
  basicKind: Kind | null;
  preview: ModelPreview | null;
  reason: string | null;
}

export interface FinderChoice { documentId: string; tool: Tool; name: string }
