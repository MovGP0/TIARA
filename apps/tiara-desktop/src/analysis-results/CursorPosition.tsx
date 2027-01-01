import { useState } from "react";
import type { AnalysisPlot, AnalysisRun } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { amplitudeCaption, curveAxes } from "./amplitude";
import type { Cursor, PlotState } from "./resultPlot";

type Props = {
  kind: "a" | "b"; position: Cursor; plot: AnalysisPlot; state: PlotState;
  table: AnalysisRun["table"]; frequencyColumn: number; disabled: boolean;
  move: (next: Cursor) => void;
};

type PositionCommand = { type: "open" } | { type: "error"; message: string } | { type: "move"; position: Cursor };

export function CursorPosition(props: Props)
{
  const [open, setOpen] = useState(false);
  const title = "Move cursor " + props.kind.toUpperCase();
  return <>
    <Rsx view="CursorMove" snapshot={{ title, disabled: props.disabled }} send={() => setOpen(true)} />
    {open && <PositionDialog {...props} title={title} close={() => setOpen(false)} />}
  </>;
}

function PositionDialog({ position, plot, state, table, frequencyColumn, title, move, close }: Props & { title: string; close: () => void })
{
  const [submit, setSubmit] = useState(0);
  const [error, setError] = useState("");
  const { curve } = position;
  const trace = plot.curves[curve];
  const axes = curveAxes(state, curve);
  function dispatch(command: PositionCommand) {
    if (command.type === "error") { setError(command.message); }
    if (command.type === "move") { move(command.position); close(); }
  }
  return <Dialog title={title} initialFocus="input" className="cursor-position" busy={false} error={error}
    showHelp={false} helpAvailable={false} onSubmit={() => setSubmit(value => value + 1)} onCancel={close}>
    <Rsx view="CursorPosition" send={dispatch} snapshot={{
      position, submit, title: state.styles[curve]?.title ?? trace.name,
      xLabel: plot.xLabel, yLabel: amplitudeCaption(plot, state, curve),
      samples: { points: trace.points, logX: axes.x.scale === "logarithmic", logY: axes.y.scale === "logarithmic" },
      frequencies: frequencyColumn >= 0 ? table.rows.map(row => row[frequencyColumn]) : undefined,
    }} />
  </Dialog>;
}
