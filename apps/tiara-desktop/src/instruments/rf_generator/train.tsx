import { useLayoutEffect, useRef, useState } from "react";
import { Rsx } from "../Rsx";
import { quantity } from "../controls/units";
import { dwellPs, readRFTrain, type RFTrainSettings } from "../rfTrainList";
import "./rf-train.css";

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
  type TrainCommand = { type: "train"; value: boolean } | { type: "view" | "previous" | "next" };
  function dispatch(command: TrainCommand) {
    switch (command.type) {
      case "train": return change({ enabled: command.value, rows });
      case "view": return show(!view);
      case "previous": return turn(page - 1);
      case "next": return turn(page + 1);
    }
  }
  return <Rsx view="RfTrain" send={dispatch} snapshot={{
    enabled: !!train?.enabled, disabled, blocked, problem, offset, count: rows.length, shown: view,
    pulses: rows.reduce((sum, row) => sum + row.repeat, 0),
    duration: quantity(rows.reduce((sum, row) => sum + dwellPs(row), 0) / 1e12, "s"),
    preview: rows.slice(0, 96).map(row => [Math.round(row.onSeconds * 1e12), Math.round(row.offSeconds * 1e12), row.repeat]),
    rows: rows.slice(offset, offset + pageSize).map(row => [quantity(row.onSeconds, "s"), quantity(row.offSeconds, "s"),
      row.repeat, quantity(dwellPs(row) / 1e12, "s")]),
  }} slots={{
    file: <label className="rf-file">Load train<input type="file" accept=".csv,.txt" aria-label="Load train" disabled={blocked}
        onChange={event =>
        {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) { void load(file, event.target); }
        }} /></label>,
  }} />;
}
