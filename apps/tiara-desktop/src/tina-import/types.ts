export interface TinaInstallation
{
  name: string;
  hint: string;
  available: boolean;
}

export interface TinaImportInfo
{
  session: number;
  installations: TinaInstallation[];
  browsed: TinaInstallation | null;
}

export type TinaImportAction =
  | { type: "open" }
  | { type: "browse"; session: number }
  | { type: "import"; session: number; selection: number; includeExamples: boolean }
  | { type: "close"; session: number; openLog: boolean };

export type TinaImportReply =
  | { type: "dialog"; info: TinaImportInfo; browseSelected: boolean }
  | { type: "nothingToCopy" }
  | { type: "copied"; count: number }
  | { type: "closed" };
