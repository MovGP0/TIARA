export type FpgaTarget = "ucf" | "xdc" | "qsf";
export type FpgaCommand = "mnExportToISE" | "mnExportToVivado" | "mnExportToQuartus";

export interface FpgaProjectInfo
{
  session: string;
  command?: FpgaCommand | null;
  ports: { name: string; input: boolean }[];
  tools: { target: FpgaTarget; name: string; available: boolean }[];
}

export interface FpgaProjectFiles
{
  vhdl?: string | null;
  constraints?: string | null;
  warning?: string | null;
}

export type FpgaProjectAction =
  | { type: "open"; command?: FpgaCommand }
  | { type: "save"; session: string; entity: string; locations: string[]; target: FpgaTarget }
  | { type: "cancel"; session: string };
