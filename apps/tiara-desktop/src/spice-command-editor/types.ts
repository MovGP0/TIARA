import type { AnalysisStatus } from "../analysis";
import type { Snapshot } from "../types";

export interface SpiceCommandRow
{
  command: string;
  value: string;
}

export interface SpiceCommandInfo
{
  session: string;
  temporary: boolean;
  nativeAnnotation?: "add" | "update" | null;
  rows: SpiceCommandRow[];
  syntaxHints: [command: string, hint: string][];
}

export type SpiceCommandAction = { type: "accept" | "place" | "check"; rows: SpiceCommandRow[] } | { type: "cancel" };

export type SpiceCommandEditorAction = SpiceCommandAction | { type: "execute"; rows: SpiceCommandRow[] };

export interface SpiceExecutionReport
{
  document: Snapshot | null;
  status: AnalysisStatus | null;
  published: boolean;
  issues: string[];
}
