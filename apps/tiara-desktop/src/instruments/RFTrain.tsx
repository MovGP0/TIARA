import { useLayoutEffect, useRef, useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { quantity } from "./controls/units";
import { dwellPs, readRFTrain, type RFTrainRow, type RFTrainSettings } from "./rfTrainList";
import "./rf-train.css";

function Preview({ rows }: { rows: RFTrainRow[] })
{
  const path = ["M0 39"];
  let count = 0;
  let elapsed = 0;
  let shown = 0;
  let pulses = 0;
  for (const row of rows)
  {
    elapsed += dwellPs(row);
    pulses += row.repeat;
    for (let i = 0; i < row.repeat && count < 96; i++, count++)
    {
      shown += Math.round(row.onSeconds * 1e12);
      path.push("V5 H" + shown);
      shown += Math.round(row.offSeconds * 1e12);
      path.push("V39 H" + shown);
    }
  }
  return <div className="rf-train-preview">
    <div><b>{pulses} {pulses === 1 ? "pulse" : "pulses"} · {quantity(elapsed / 1e12, "s")} per train</b>
      <span>{shown < elapsed ? "First " + count + " pulses" : "One cycle"}</span></div>
    <svg role="img" aria-label="Pulse train timing" viewBox={"0 0 " + shown + " 44"} preserveAspectRatio="none">
      <path d={path.join(" ")} stroke="currentColor" fill="none" strokeWidth="2" vectorEffect="non-scaling-stroke" />
    </svg>
  </div>;
}

export function RFTrain({ train, disabled, change }: {
  train?: RFTrainSettings; disabled: boolean; change: (settings: RFTrainSettings) => void;
})
{
  const [problem, report] = useState("");
  const [loading, pending] = useState(false);
  const [view, show] = useState(!!train?.enabled);
  const [page, turn] = useState(0);
  // A file read may finish after another control has changed the RF settings.
  const commit = useRef(disabled ? null : change);
  useLayoutEffect(() => { commit.current = disabled ? null : change; }, [change, disabled]);
  const rows = train?.rows ?? [];
  const pageSize = 5;
  const offset = page * pageSize;
  const blocked = disabled || loading;
  async function load(file: File, input: HTMLInputElement)
  {
    pending(true);
    try
    {
      if (file.size > 8 * 1024 * 1024) { throw new Error("Use a train file up to 8 MiB."); }
      const rows = readRFTrain(await file.text());
      if (!input.isConnected || !commit.current) { return; }
      report("");
      turn(0);
      show(true);
      commit.current({ enabled: true, rows });
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally { pending(false); }
  }
  return <>
    <div className="bench-keys">
      <label>Pulse mode<select value={train?.enabled ? "train" : "single"} disabled={blocked}
        onChange={event => change({ enabled: event.target.value === "train", rows })}>
        <option value="single">Single</option><option value="train" disabled={!rows.length}>Train</option>
      </select></label>
      <label className="rf-file">Load train<input type="file" accept=".csv,.txt" aria-label="Load train" disabled={blocked}
        onChange={event =>
        {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) { void load(file, event.target); }
        }} /></label>
      <PanelKey pressed={view && !!rows.length} disabled={disabled || !rows.length}
        onPress={() => show(!view)}>View train</PanelKey>
    </div>
    {problem && <span role="alert">{problem}</span>}
    {!disabled && !rows.length && <small>Load a CSV to select Train. Use on time, off time and optional repeat count.
      Bare times are in µs.</small>}
    {view && rows.length > 0 && <>
      <Preview rows={rows} />
      <table aria-label="Pulse train list" className="rf-train-table">
        <thead><tr><th>SN</th><th>On time</th><th>Off time</th><th>Repeat</th><th>Dwell time</th></tr></thead>
        <tbody>{rows.slice(offset, offset + pageSize).map((row, i) =>
          <tr key={offset + i}>
            <td>{offset + i + 1}</td><td>{quantity(row.onSeconds, "s")}</td><td>{quantity(row.offSeconds, "s")}</td>
            <td>{row.repeat}</td><td>{quantity(dwellPs(row) / 1e12, "s")}</td>
          </tr>)}</tbody>
      </table>
      {rows.length > pageSize && <div className="bench-keys">
        <PanelKey disabled={!page} onPress={() => turn(page - 1)}>Previous sets</PanelKey>
        <span>{offset + 1}–{Math.min(rows.length, offset + pageSize)} / {rows.length}</span>
        <PanelKey disabled={offset + pageSize >= rows.length} onPress={() => turn(page + 1)}>Next sets</PanelKey>
      </div>}
    </>}
  </>;
}
