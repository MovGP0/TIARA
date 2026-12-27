export type FpgaTarget = "ucf" | "xdc" | "qsf";

export interface FpgaProjectInfo
{
  session: string;
  ports: { name: string; input: boolean }[];
  tools: { target: FpgaTarget; name: string; available: boolean }[];
}

export interface FpgaProjectFiles { vhdl: string; constraints: string }

export type FpgaProjectAction =
  | { type: "open" }
  | { type: "save"; session: string; entity: string; locations: string[]; target: FpgaTarget }
  | { type: "cancel"; session: string };
