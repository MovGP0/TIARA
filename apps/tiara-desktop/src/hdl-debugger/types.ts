export interface DebugModule {
  path: string;
  name: string;
  language: "vhdl" | "verilog";
  source: string;
  signals: { name: string; net: number; kind: "input" | "output" | "signal" }[];
  statements: { line: number; column: number; net: number }[];
}

export interface DebugTrace {
  endPs: number;
  ideal: boolean;
  modules: DebugModule[];
  /** The cursor counts changes visible just before the statement executes. */
  events: { timePs: number; delta: number; module: number; statement: number; value: string; duePs: number | null; cursor: number }[];
  changes: { net: number; value: string }[];
}
