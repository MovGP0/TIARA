import { useState } from "react";
import type { Snapshot } from "../../types";
import { Rsx } from "../Rsx";
import { Dial } from "../controls/Dial";
import { readingText } from "../controls/units";
import type { LogicChannel, LogicSettings, LogicTiming } from "../digitalTypes";
import { conditions, names } from "../serialTypes";
import { ParallelDecoder } from "./ParallelDecoder";
import { SerialDecoder } from "./SerialDecoder";
import { logicMode, useLogicProbes } from "../logicControls";
import { useBench, type Preferences } from "../useBench";
import { Timing } from "./Timing";

const defaults: LogicTiming = {
  falling: false, second: 1, secondFalling: false, comparison: "greater", lowerPs: 100000, upperPs: 500000, count: 2,
};
type Trigger = LogicSettings["trigger"];
type Action =
  | { type: "RunCommand" | "StopCommand" | "ResetCommand" | "SingleCommand" | "RetryCommand" | "CursorsCommand" }
  | { type: "PathCommand"; voltage: boolean }
  | { type: "SelectLaneCommand"; index: number }
  | { type: "EditLaneCommand"; patch: Partial<LogicChannel> }
  | { type: "BankCommand"; lanes: number[]; patch: Partial<LogicChannel> }
  | { type: "ThresholdCommand"; volts: number }
  | { type: "TriggerCommand"; patch: Partial<Trigger> }
  | { type: "TimingCommand"; patch: Partial<LogicTiming> };

export function LogicAnalyzer({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"analyzer"> }) {
  const [voltage, sampleVoltage] = useState(false);
  const { channels, input } = useLogicProbes(sheet, voltage);
  const { panel, settings, change, send, error, retry, view } = useBench("analyzer", sheet, prefs, voltage ? { type: "waveform" } : logicMode, channels);
  const [selected, select] = useState(0);
  const { cursors, secondsPerDiv, positionDiv, trigger, serial } = settings;
  const { kind, timing = defaults } = trigger;
  const links = channels.map(c => c.number - 1);
  const check = kind === "setup" || kind === "hold" || kind === "setupHold";
  const range = timing.comparison === "inside" || timing.comparison === "outside";
  const bounded = range && (kind === "pulse" || kind === "duration" || kind === "delay");
  const clamp = (div: number) => Math.min(5, Math.max(-5, div));
  const edit = (patch: Partial<LogicChannel>, indices = [selected]) =>
    change({ channels: settings.channels.map((item, i) => indices.includes(i) ? { ...item, ...patch } : item) });

  function configure(patch: Partial<Trigger>) {
    const next = { ...trigger, ...patch };
    if ((next.kind === "pattern" || next.kind === "duration") && /^-+$/.test(next.pattern)) {
      const bit = links.find(i => settings.channels[i].enabled) ?? next.source;
      next.pattern = "-".repeat(bit) + "1" + "-".repeat(15 - bit);
    }
    const limits = { ...(next.timing ?? defaults) };
    if (limits.second === next.source) { limits.second = next.source === 0 ? 1 : 0; }
    if (["pulse", "duration", "delay"].includes(next.kind) && ["inside", "outside"].includes(limits.comparison)
      && limits.lowerPs >= limits.upperPs) { limits.upperPs = limits.lowerPs + 1; }
    return change({ trigger: { ...next, timing: limits } });
  }

  function dispatch(action: Action) {
    switch (action.type) {
      case "RunCommand": return send("run");
      case "StopCommand": return send("stop");
      case "ResetCommand": return send("reset");
      case "SingleCommand": return send("single");
      case "RetryCommand": return retry();
      case "CursorsCommand": return change({ cursors: { ...cursors, enabled: !cursors.enabled } });
      case "PathCommand": return sampleVoltage(action.voltage);
      case "SelectLaneCommand": return select(action.index);
      case "EditLaneCommand": return edit(action.patch);
      case "BankCommand": return edit(action.patch, action.lanes);
      case "ThresholdCommand": return change({ channels: settings.channels.map((lane, i) =>
        (selected < 8) === (i < 8) ? { ...lane, thresholdVolts: action.volts } : lane) });
      case "TriggerCommand": return configure(action.patch);
      case "TimingCommand": return configure({ timing: { ...timing, ...action.patch } });
    }
  }

  function limit(label: string, key: "lowerPs" | "upperPs") {
    return <Dial key={key} label={label} unit="s" min={bounded && key === "upperPs" ?
      (timing.lowerPs + 1) / 1e12 : 1e-12} max={bounded && key === "lowerPs" ? (timing.upperPs - 1) / 1e12 : 1000}
      value={timing[key] / 1e12} logarithmic coarse={2} fine={1.05}
      onChange={seconds => configure({ timing: { ...timing, [key]: Math.round(seconds * 1e12) } })} />;
  }

  return <Rsx view="LogicAnalyzer" send={dispatch} snapshot={{
    channels: settings.channels, selected, voltage, ready: !!panel, running: !!panel && panel.mode !== "stop",
    connected: links.some(i => settings.channels[i].enabled), retry: view.state === "error", error,
    info: panel?.mode === "single" ? "Armed" : readingText(secondsPerDiv, "s") + "/div",
    trigger: { ...trigger, timing }, cursors: cursors.enabled,
    delta: readingText((cursors.timeDiv[1] - cursors.timeDiv[0]) * secondsPerDiv, "s"),
    serial: serial && serial.on !== "observe" ? names[serial.bus.protocol] + " · " + conditions[serial.on] : undefined,
  }} slots={{
    timing: <Timing capture={panel?.capture} settings={settings} selected={selected} select={select} />,
    probe: input(selected),
    threshold: <Dial key={selected} label="Threshold" unit="V" min={-10} max={10}
      value={settings.channels[selected].thresholdVolts} coarse={0.1} fine={0.01} onChange={thresholdVolts => edit({ thresholdVolts })} />,
    lower: limit(check ? "Setup time" : kind === "nthEdge" ? "Idle time" :
      kind === "timeout" ? "Timeout" : range ? "Lower limit" : "Time limit", "lowerPs"),
    upper: limit(check ? "Hold time" : "Upper limit", "upperPs"),
    time: <Dial label="Time/div" unit="s" min={1e-10} max={100} value={secondsPerDiv} disabled={!panel}
      logarithmic coarse={2} fine={1.05} onChange={secondsPerDiv => change({ secondsPerDiv })} />,
    position: <Dial label="Trigger position" unit="s" min={-5 * secondsPerDiv} max={5 * secondsPerDiv}
      value={positionDiv * secondsPerDiv} disabled={!panel} coarse={secondsPerDiv / 2} fine={secondsPerDiv / 20}
      onChange={time => change({ positionDiv: clamp(time / secondsPerDiv) })} />,
    parallel: <ParallelDecoder capture={panel?.capture} locate={div =>
      change({ cursors: { enabled: true, timeDiv: [div, cursors.timeDiv[1]] } })} />,
    serial: <SerialDecoder capture={panel?.capture} disabled={!panel} settings={settings} change={change} connected={links} />,
    cursors: ["A", "B"].map((letter, i) => <Dial key={i} label={"Cursor " + letter} unit="s" disabled={!panel}
      min={(-5 - positionDiv) * secondsPerDiv} max={(5 - positionDiv) * secondsPerDiv}
      value={(cursors.timeDiv[i] - positionDiv) * secondsPerDiv} coarse={secondsPerDiv / 5} fine={secondsPerDiv / 50}
      onChange={t => change({ cursors: { ...cursors, timeDiv: cursors.timeDiv.map((prior, j) =>
        i === j ? clamp(t / secondsPerDiv + positionDiv) : prior) } })} />),
  }} />;
}
