import { Rsx } from "../instruments/Rsx";
import type { AnalysisRun } from "../analysis";
import type { Cursor } from "./resultPlot";

type ReadoutCommand = { type: "format"; polar: boolean } | { type: "pick"; key: "a" | "b" };

export function SmithReadout({ run, a, b, polar, change, tool, pick, disabled, move }: {
  move: (key: "a" | "b") => React.ReactNode;
  run: AnalysisRun; a?: Cursor | null; b?: Cursor | null; polar: boolean;
  change: (value: boolean) => void; tool: string; pick: (key: "a" | "b") => void; disabled: boolean;
})
{
  const sample = (cursor?: Cursor | null) => cursor && ({
    name: run.plots?.[0]?.curves[cursor.curve]?.name, row: run.table.rows[cursor.sample],
  });
  return <Rsx view="SmithReadout" snapshot={{ a: sample(a), b: sample(b), polar, tool, disabled }}
    send={(command: ReadoutCommand) => command.type === "format" ? change(command.polar) : pick(command.key)}
    slots={{ a: move("a"), b: move("b") }} />;
}
