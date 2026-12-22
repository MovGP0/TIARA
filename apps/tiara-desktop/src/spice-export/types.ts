export type SpiceTarget = "tina" | "pSpice" | "ltSpice" | "simetrix" | "simplis" | "xyce";
export interface SpiceExportOptions
{
  target: SpiceTarget;
  macroMode: "reference" | "content";
  transient: boolean;
  dcTransfer: boolean;
  acTransfer: boolean;
}

export interface SpiceExportInfo
{
  session: string;
  sourceName: string;
  options: SpiceExportOptions;
  targets: { target: SpiceTarget; label: string; reason: string | null }[];
  blocked: string | null;
}
