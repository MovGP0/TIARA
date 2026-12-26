import { useState } from "react";
import type { Snapshot } from "../types";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { Dial } from "./controls/Dial";
import { readingText } from "./controls/units";
import type { LogicChannel } from "./digitalTypes";
import { ParallelDecoder } from "./ParallelDecoder";
import { SerialDecoder } from "./SerialDecoder";
import { LogicBank, LogicTrigger } from "./LogicControlsPanel";
import { logicMode, useLogicProbes } from "./logicControls";
import { useBench, type Preferences } from "./useBench";

import { Timing } from "./LogicDisplay";

export function LogicAnalyzer({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"analyzer"> })
{
  const [voltage, sampleVoltage] = useState(false);
  const { channels, input } = useLogicProbes(sheet, voltage);
  const { panel, settings, change, send, error, retry, view } = useBench("analyzer", sheet, prefs, voltage ? { type: "waveform" } : logicMode, channels);
  const [selected, select] = useState(0);
  const { cursors, secondsPerDiv, positionDiv } = settings;
  const channel = settings.channels[selected];
  const running = !!panel && panel.mode !== "stop";
  const connected = channels.some(c => settings.channels[c.number - 1].enabled);
  function edit(patch: Partial<LogicChannel>)
  {
    void change({ channels: settings.channels.map((item, i) => i === selected ? { ...item, ...patch } : item) });
  }
  const clamp = (div: number) => Math.min(5, Math.max(-5, div));
  return <>
    <div className="logic-actions vi-summary">
      <Indicator state={!connected ? "disconnected" : running ? "live" : "stopped"}
        detail={panel?.mode === "single" ? "Armed" : readingText(secondsPerDiv, "s") + "/div"} />
      <PanelKey disabled={!panel || !connected && !running} onPress={() => send(running ? "stop" : "run")}>
        {running ? "Stop" : "Run"}
      </PanelKey>
      <PanelKey disabled={!panel || !connected} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey pressed={cursors.enabled} disabled={!panel}
        onPress={() => change({ cursors: { ...cursors, enabled: !cursors.enabled } })}>Cursors</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="logic-body">
      <Timing capture={panel?.capture} settings={settings} selected={selected} select={select} />
      <div className="logic-bank">
        <label>Input signals<select value={voltage ? "voltage" : "logic"}
          onChange={event => sampleVoltage(event.target.value === "voltage")}>
          <option value="logic">Digital events</option>
          <option value="voltage">Voltage to ground</option>
        </select></label>
        <div className="logic-pair">
          <label>Lane<select value={selected} onChange={event => select(Number(event.target.value))}>
            {settings.channels.map((c, i) => <option key={i} value={i}>D{i}{c.enabled ? "" : " · Off"}</option>)}
          </select></label>
          {input(selected)}
        </div>
        <fieldset disabled={!panel} className="logic-bank">
          <div className="logic-pair">
            <label>Label<input key={selected + "-" + channel.label} maxLength={32} defaultValue={channel.label}
              onBlur={event => { if (channel.label !== event.target.value) { edit({ label: event.target.value }); } }}
              onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }} /></label>
            <label>Group<select value={channel.group} onChange={event => edit({ group: Number(event.target.value) })}>
              {[0, 1, 2, 3, 4].map(group => <option key={group} value={group}>{group ? "Bus " + group : "None"}</option>)}
            </select></label>
          </div>
          <label>Signal preset<select value="" onChange={event => edit({ label: event.target.value })}>
            <option value="" disabled>Choose a signal</option>
            {["D" + selected, "CLK", "CS", "DATA", "SDA", "SCL", "MOSI", "MISO", "RX", "TX", "RESET"].map(label =>
              <option key={label}>{label}</option>)}
          </select></label>
          <PanelKey pressed={channel.enabled} onPress={() => edit({ enabled: !channel.enabled })}>D{selected} enabled</PanelKey>
          <LogicBank settings={settings} selected={selected} voltage={voltage} change={change} />
          <LogicTrigger settings={settings} connected={channels.map(c => c.number - 1)} change={change} />
          <Dial label="Time/div" unit="s" min={1e-10} max={100} value={secondsPerDiv} disabled={!panel}
            logarithmic coarse={2} fine={1.05} onChange={secondsPerDiv => change({ secondsPerDiv })} />
          <Dial label="Trigger position" unit="s" min={-5 * secondsPerDiv} max={5 * secondsPerDiv}
            value={positionDiv * secondsPerDiv} disabled={!panel} coarse={secondsPerDiv / 2} fine={secondsPerDiv / 20}
            onChange={time => change({ positionDiv: clamp(time / secondsPerDiv) })} />
        </fieldset>
      </div>
    </div>
    <ParallelDecoder capture={panel?.capture} locate={div =>
      change({ cursors: { enabled: true, timeDiv: [div, cursors.timeDiv[1]] } })} />
    <SerialDecoder capture={panel?.capture} disabled={!panel} settings={settings} change={change}
      connected={channels.map(c => c.number - 1)} />
    {cursors.enabled && <div className="logic-fields">
      {["A", "B"].map((letter, i) => <Dial key={i} label={"Cursor " + letter} unit="s" disabled={!panel}
        min={(-5 - positionDiv) * secondsPerDiv} max={(5 - positionDiv) * secondsPerDiv}
        value={(cursors.timeDiv[i] - positionDiv) * secondsPerDiv} coarse={secondsPerDiv / 5} fine={secondsPerDiv / 50}
        onChange={t => change({ cursors: { ...cursors, timeDiv: cursors.timeDiv.map((prior, j) =>
          i === j ? clamp(t / secondsPerDiv + positionDiv) : prior) } })} />)}
      <b>Δt {readingText((cursors.timeDiv[1] - cursors.timeDiv[0]) * secondsPerDiv, "s")}</b>
    </div>}
  </>;
}
