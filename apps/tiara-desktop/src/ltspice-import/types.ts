import type { Snapshot } from "../types";

export interface LtspiceImportInfo
{
  session: string;
  fileName: string;
}

export type LtspiceImportAction =
  | { type: "open" }
  | { type: "browse" | "import"; session: string; fileName: string }
  | { type: "cancel"; session: string };

export interface LtspiceImportReply
{
  info: LtspiceImportInfo | null;
  document: Snapshot | null;
}
