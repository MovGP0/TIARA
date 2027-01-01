import { useState } from "react";
import type { Snapshot } from "../../types";
import { Rsx } from "../Rsx";
import { useBench, type Preferences } from "../useBench";
import { Dial } from "../controls/Dial";
import { readingText } from "../controls/units";
import { logicMode, useLogicProbes } from "../logicControls";
import { activeOutput, defaultPod, type Lane, type PatternSettings } from "../digitalTypes";

type Command =
  | { type: "RunCommand" | "StopCommand" | "ResetCommand" | "RetryCommand" }
  | { type: "PathCommand"; voltage: boolean }
  | { type: "SelectLaneCommand"; index: number }
  | { type: "ConfigureCommand"; patch: Partial<PatternSettings> }
  | { type: "EditLaneCommand"; patch: Partial<Lane> }
  | { type: "ResizeCommand"; length: number }
  | { type: "TriggerCommand"; source: "manual" | "external"; seconds: number }
  | { type: "OffsetCommand"; offset: number }
  | { type: "CountCommand"; count: number }
  | { type: "WriteWordCommand"; index: number; value: number };

const rate = { lanes: 50e6, rs232: 60e6, spi: 60e6, i2c: 15e6, parallel: 100e6 };

export function PatternGenerator({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"pattern"> }) {
  const [voltage, setVoltage] = useState(false);
  const { channels, input } = useLogicProbes(sheet, voltage, true);
  const { panel, settings, change, send, error, retry, view } = useBench("pattern", sheet, prefs,
    voltage ? { type: "waveform" } : logicMode, channels);
  const [selected, select] = useState(0);
  const protocol = settings.protocol ?? { kind: "lanes" };
  const schedule = settings.schedule ?? { kind: "auto", intervalSeconds: 0 };
  const memory = settings.memory ?? { words: {}, offset: 0, count: 2 };
  const targets = view.state === "live" ? view.editableInputs ?? [] : [];
  const pod = settings.pod ?? defaultPod;
  const serial = protocol.kind === "rs232";
  const enabled = !voltage || (serial || pod.bank === "analog" ? pod.analogOn : pod.digitalOn);
  const connected = enabled && channels.some(c => activeOutput(settings, c.number - 1));
  const output = (i: number) => input(i, voltage ? undefined : targets);

  function dispatch(command: Command) {
    switch (command.type) {
      case "RunCommand": return send("run");
      case "StopCommand": return send("stop");
      case "ResetCommand": return send("reset");
      case "RetryCommand": return retry();
      case "PathCommand": return setVoltage(command.voltage);
      case "SelectLaneCommand": return select(command.index);
      case "ConfigureCommand": return change(command.patch);
      case "EditLaneCommand": return change({ lanes: settings.lanes.map((item, i) => i === selected ? { ...item, ...command.patch } : item) });
      case "ResizeCommand": {
        const { length } = command;
        return change({ length, lanes: settings.lanes.map(lane => ({ ...lane, bits: lane.bits.slice(0, length).padEnd(length, "0") })) });
      }
      case "TriggerCommand": return send({ trigger: { source: command.source, seconds: command.seconds } });
      case "OffsetCommand": return change({ memory: { ...memory, offset: command.offset } });
      case "CountCommand": return change({ memory: { ...memory, count: command.count } });
      case "WriteWordCommand": {
        const words = { ...memory.words };
        if (command.value === 0) { delete words[command.index]; } else { words[command.index] = command.value; }
        return change({ memory: { ...memory, words } });
      }
    }
  }

  return <Rsx view="PatternGenerator" send={dispatch} snapshot={{
    settings: { ...settings, memory, pod, protocol, schedule }, selected,
    connected, voltage, ready: !!panel, running: !!panel?.running, targets: !!targets.length,
    error, retry: view.state === "error", events: panel?.events?.length ?? 0,
    clock: readingText(settings.clockHz, "Hz"), duration: readingText(settings.length / settings.clockHz, "s"),
  }} slots={{
    dial: <Dial label={serial ? "Baud" : "Clock"} unit={serial ? "Bd" : "Hz"}
      min={protocol.kind === "lanes" ? 0.001 : 1} max={rate[protocol.kind]} value={settings.clockHz} disabled={!panel}
      logarithmic coarse={2} fine={1.05} onChange={clockHz => change({ clockHz })} />,
    lane: output(selected),
    tx: serial && output(protocol.tx),
    data: "data" in protocol && output(protocol.data),
    cs: protocol.kind === "spi" && output(protocol.cs),
    clock: "clock" in protocol && output(protocol.kind === "parallel" ? 16 + protocol.clock : protocol.clock),
  }} />;
}
