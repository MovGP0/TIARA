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

// The session and file handles stay in the workbench. A second window only
// needs the presentation and the same actions the local controls dispatch.
export interface ShellView {
  mode: PythonMode;
  path: string;
  source: string;
  dirty: boolean;
  generation: number;
  font: ScriptFont;
  version: string;
  interpreter: string;
  expanded: boolean;
  height: number;
  history: string;
  input: string;
  image: string;
  error: string;
  pending: "file" | "running" | "stopping" | "placing" | null;
  confirm: boolean;
  oversized: boolean;
  editable: boolean;
  updating: boolean;
}

export type ShellAction =
  | { type: "source" | "input" | "error"; value: string }
  | { type: "height"; value: number }
  | { type: "expanded" | "confirm"; value: boolean }
  | { type: "font"; value: ScriptFont }
  | { type: "file"; action: FileAction; target?: PythonMode; example?: boolean }
  | { type: "run" | "command" | "stop" | "place" | "clear" | "help" };
