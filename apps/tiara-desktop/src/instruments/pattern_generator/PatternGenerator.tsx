import { useId, useState } from "react";
import type { Snapshot } from "../../types";
import { Rsx } from "../Rsx";
import { useBench, type Preferences } from "../useBench";
import { logicMode, useLogicProbes } from "../logicControls";
import type { PatternSettings } from "../digitalTypes";

type Command =
  | { type: "BenchCommand"; control: "run" | "stop" | "reset" | { trigger: { source: "manual" | "external"; seconds: number } } }
  | { type: "RetryCommand" }
  | { type: "PathCommand"; voltage: boolean }
  | { type: "SelectLaneCommand"; index: number }
  | { type: "ConfigureCommand"; patch: Partial<PatternSettings> };

export function PatternGenerator({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"pattern"> }) {
  const id = useId();
  const [voltage, setVoltage] = useState(false);
  const [selected, select] = useState(0);
  const { channels, input } = useLogicProbes(sheet, voltage, true);
  const { panel, settings, change, send, error, retry, view } = useBench("pattern", sheet, prefs,
    voltage ? { type: "waveform" } : logicMode, channels);
  const targets = view.state === "live" ? view.editableInputs ?? [] : [];
  const output = (i: number) => input(i, voltage ? undefined : targets);
  const protocol = settings.protocol;
  function dispatch(command: Command) {
    switch (command.type) {
      case "BenchCommand": return send(command.control);
      case "RetryCommand": return retry();
      case "PathCommand": return setVoltage(command.voltage);
      case "SelectLaneCommand": return select(command.index);
      case "ConfigureCommand": return change(command.patch);
    }
  }
  return <Rsx view="PatternGenerator" send={dispatch} snapshot={{
    id, settings, selected, links: channels.map(c => c.number - 1), voltage,
    ready: !!panel, running: !!panel?.running, targets: !!targets.length,
    error, retry: view.state === "error", events: panel?.events?.length ?? 0,
  }} slots={{
    lane: output(selected),
    tx: protocol?.kind === "rs232" && output(protocol.tx),
    data: protocol && "data" in protocol && output(protocol.data),
    cs: protocol?.kind === "spi" && output(protocol.cs),
    clock: protocol && "clock" in protocol && output(protocol.kind === "parallel" ? 16 + protocol.clock : protocol.clock),
  }} />;
}
