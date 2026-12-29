import { useState } from "react";
import type { AnalysisPlot, AnalysisRun } from "../analysis";
import { Dialog } from "../shared/Dialog";
import { amplitudeCaption, curveAxes } from "./amplitude";
import { validPoint } from "./axes";
import type { Cursor, PlotState } from "./resultPlot";

type Props = {
  kind: "a" | "b"; position: Cursor; plot: AnalysisPlot; state: PlotState;
  table: AnalysisRun["table"]; frequencyColumn: number; disabled: boolean;
  move: (next: Cursor) => void;
};

export function CursorPosition(props: Props)
{
  const [open, setOpen] = useState(false);
  const title = "Move cursor " + props.kind.toUpperCase();
  return <>
    <button className="cursor-move" disabled={props.disabled} aria-label={title} onClick={() => setOpen(true)}>Move…</button>
    {open && <PositionDialog {...props} title={title} close={() => setOpen(false)} />}
  </>;
}

function PositionDialog({ position, plot, state, table, frequencyColumn, title, move, close }: Props & { title: string; close: () => void })
{
  const { curve, sample } = position;
  const trace = plot.curves[curve];
  const axes = curveAxes(state, curve);
  const frequency = frequencyColumn >= 0;
  function coordinate(i: number, axis: number)
  {
    const point = trace.points[i];
    if (!validPoint(point, axes)) { return NaN; }
    const value = frequency ? table.rows[i]?.[frequencyColumn] : point[axis];
    return typeof value === "number" ? value : NaN;
  }
  const [axis, setAxis] = useState(0);
  const [entry, setEntry] = useState(() => String(coordinate(sample, 0)));
  const [error, setError] = useState("");
  function submit()
  {
    const target = Number(entry);
    if (!entry.trim() || !Number.isFinite(target)) { setError("Enter a finite number."); return; }
    let best = -1; let distance = Infinity; let min = Infinity; let max = -Infinity;
    for (let i = 0; i < trace.points.length; i++)
    {
      const value = coordinate(i, axis);
      if (!Number.isFinite(value)) { continue; }
      min = Math.min(min, value); max = Math.max(max, value);
      const delta = Math.abs(value - target);
      if (delta < distance || (delta === distance && Math.abs(i - sample) < Math.abs(best - sample)))
      {
        best = i; distance = delta;
      }
    }
    if (best < 0) { setError("No measured samples are available."); return; }
    if (target < min || target > max) { setError(`Enter a value between ${min} and ${max}.`); return; }
    move({ curve, sample: best }); close();
  }
  return <Dialog title={title} initialFocus="input" className="cursor-position" busy={false} error={error}
    showHelp={false} helpAvailable={false} onSubmit={submit} onCancel={close}>
    <strong>{state.styles[curve]?.title ?? trace.name}</strong>
    {!frequency && <label>Coordinate<select value={axis} onChange={event => {
      const next = Number(event.currentTarget.value);
      setAxis(next); setEntry(String(coordinate(sample, next))); setError("");
    }}>
      <option value="0">X · {plot.xLabel}</option>
      <option value="1">Y · {amplitudeCaption(plot, state, curve)}</option>
    </select></label>}
    <label>{frequency ? "Frequency [Hz]" : "Value"}<input type="number" step="any" value={entry}
      onFocus={event => event.currentTarget.select()} onChange={event => { setEntry(event.currentTarget.value); setError(""); }} /></label>
    <small>Snaps to the nearest measured sample on this curve. Ties favor the current sample or the one closest to it.</small>
  </Dialog>;
}
