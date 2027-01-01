import { useId, useState } from "react";
import type { Snapshot } from "../../types";
import { Rsx } from "../Rsx";
import { downloadCsv } from "../csv";
import type { LogicSettings } from "../digitalTypes";
import { logicMode, useLogicProbes } from "../logicControls";
import { useBench, type Preferences } from "../useBench";
import "../logic-display.css";

type Command =
  | { type: "BenchCommand"; control: "run" | "stop" | "reset" | "single" }
  | { type: "RetryCommand" | "DisableSerialCommand" }
  | { type: "PathCommand"; voltage: boolean }
  | { type: "SelectLaneCommand"; index: number }
  | { type: "ConfigureCommand"; patch: Partial<LogicSettings> }
  | { type: "ExportCommand"; header: string; rows: (number | string)[][] };

export function LogicAnalyzer({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"analyzer"> }) {
  const id = useId();
  const [voltage, sampleVoltage] = useState(false);
  const [selected, select] = useState(0);
  const { channels, input } = useLogicProbes(sheet, voltage);
  const { panel, settings, change, send, error, retry, view } = useBench("analyzer", sheet, prefs,
    voltage ? { type: "waveform" } : logicMode, channels);
  function dispatch(command: Command) {
    switch (command.type) {
      case "BenchCommand": return send(command.control);
      case "RetryCommand": return retry();
      case "PathCommand": return sampleVoltage(command.voltage);
      case "SelectLaneCommand": return select(command.index);
      case "ConfigureCommand": return change(command.patch);
      case "DisableSerialCommand": return change({ serial: undefined });
      case "ExportCommand": return downloadCsv("parallel.csv", command.header, command.rows);
    }
  }
  return <Rsx view="LogicAnalyzer" send={dispatch} snapshot={{
    ...settings, id, selected, voltage, links: channels.map(c => c.number - 1),
    mode: panel?.mode, capture: panel?.capture, retry: view.state === "error", error,
  }} slots={{ probe: input(selected) }} />;
}
