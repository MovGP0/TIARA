export interface PythonSession { session: string; version: string; path: string; script?: { text: string; font: ScriptFont } }
export type PythonMode = "normal" | "nodalSolver" | "nodalResistance";
export interface ScriptFile { path: string; text: string }
export type FileAction = "new" | "open" | "save" | "saveAs" | "terminal";
export interface ScriptFont { family: string; size: number; bold: boolean; italic: boolean }
export interface RunReport {
  output: string;
  exitCode: number | null;
  timedOut: boolean;
  cancelled: boolean;
  image: number[] | null;
}
