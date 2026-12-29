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

/** Repeated stepping and restart need only random access to the nets on screen. */
export function indexChanges(changes: DebugTrace["changes"])
{
  const history = new Map<number, number[]>();
  changes.forEach(({ net }, index) => {
    const previous = history.get(net);
    if (previous) previous.push(index);
    else history.set(net, [index]);
  });
  return (net: number, cursor: number) => {
    const indices = history.get(net);
    if (!indices) return "X";
    let start = 0, end = indices.length;
    while (start < end) {
      const mid = Math.floor((start + end) / 2);
      if (indices[mid] < cursor) start = mid + 1;
      else end = mid;
    }
    return start ? changes[indices[start - 1]].value : "X";
  };
}

export function formatTime(ps: number)
{
  if (ps >= 1e12) return `${ps / 1e12} s`;
  if (ps >= 1e9) return `${ps / 1e9} ms`;
  if (ps >= 1e6) return `${ps / 1e6} µs`;
  if (ps >= 1000) return `${ps / 1000} ns`;
  return `${ps} ps`;
}
