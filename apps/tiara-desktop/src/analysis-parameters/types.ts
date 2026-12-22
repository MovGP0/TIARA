export interface ParameterRow
{
  slot: number;
  caption: string;
  kind: "real" | "integer" | "boolean" | "choice";
  allPosition: number;
  mainPosition: number | null;
  defaultValue: string;
  value: string;
}

export interface AnalysisParametersInfo
{
  session: string;
  rows: ParameterRow[];
  description: string;
  defaultDescription: string;
}

export type AnalysisParameterAction =
  | { type: "accept"; values: string[]; description: string; restoreDefaults: boolean }
  | { type: "cancel" };
