import { useState } from "react";
import type { FileCommand } from "../controls/file";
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
  const rows = train?.rows ?? [];
  const pageSize = 5;
  const offset = page * pageSize;
  const blocked = disabled || loading;
  function load(command: FileCommand)
  {
    pending(command.type === "reading");
    if (command.type === "failed") { return report(command.value); }
    if (command.type !== "loaded" || disabled) { return; }
    try
    {
      const rows = readRFTrain(command.value);
      report("");
      turn(0);
      show(true);
      change({ enabled: true, rows });
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
  }
  type TrainCommand = { type: "file"; value: FileCommand } | { type: "train"; value: boolean } | { type: "view" | "previous" | "next" };
  function dispatch(command: TrainCommand) {
    switch (command.type) {
      case "file": return load(command.value);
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
  }} />;
}
