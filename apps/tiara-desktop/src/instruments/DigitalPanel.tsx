import { useState } from "react";
import type { Snapshot } from "../types";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { useBench, type Preferences } from "./useBench";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { Dial } from "./controls/Dial";
import { readingText } from "./controls/units";
import { LogicWord, logicMode, useLogicProbes } from "./logicControls";
import { activeOutput, defaultPod, type Lane } from "./digitalTypes";
import { PodControls } from "./PodControls";
import { LogicAnalyzer } from "./LogicAnalyzer";
import { maxima, NumberField, PatternProgram } from "./PatternProgram";
import "./digital-panel.css";

export function DigitalPanel({ sheet, focusRequest, onClose, device }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; device: "pattern" | "analyzer";
})
{
  const prefs = useInstrumentPreferences(device, 1);
  const pattern = device === "pattern";
  const name = pattern ? "Digital signal generator" : "Logic analyzer";
  return <div className="digital-window" data-device={device}>
    <InstrumentPanel name={name} label={"Simulated " + name.toLowerCase()} model="16 CH · Simulated"
      closeLabel={"Close " + name.toLowerCase()} onClose={onClose} dismissOnEscape focusRequest={focusRequest} collapsible>
      {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
        <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
        pattern ? <PatternGenerator sheet={sheet} prefs={prefs as Preferences<"pattern">} /> :
          <LogicAnalyzer sheet={sheet} prefs={prefs as Preferences<"analyzer">} />}
    </InstrumentPanel>
  </div>;
}

function PatternGenerator({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"pattern"> })
{
  const [voltage, setVoltage] = useState(false);
  const { channels, input } = useLogicProbes(sheet, voltage, true);
  const { panel, settings, change, send, error, retry, view } = useBench("pattern", sheet, prefs,
    voltage ? { type: "waveform" } : logicMode, channels);
  const [selected, select] = useState(0);
  const [eventTime, setEventTime] = useState(0);
  const lane = settings.lanes[selected];
  const protocol = settings.protocol ?? { kind: "lanes" };
  const schedule = settings.schedule ?? { kind: "auto", intervalSeconds: 0 };
  const source = schedule.kind === "burst" ? schedule.source : undefined;
  const lanes = protocol.kind === "lanes";
  const targets = view.state === "live" ? view.editableInputs ?? [] : [];
  const pod = settings.pod ?? defaultPod;
  const enabled = !voltage || (protocol.kind === "rs232" || pod.bank === "analog" ? pod.analogOn : pod.digitalOn);
  const connected = enabled && channels.some(c => activeOutput(settings, c.number - 1));
  const output = (i: number) => input(i, voltage ? undefined : targets);
  function edit(patch: Partial<Lane>)
  {
    void change({ lanes: settings.lanes.map((item, i) => i === selected ? { ...item, ...patch } : item) });
  }
  function resize(length: number)
  {
    void change({ length, lanes: settings.lanes.map(lane => ({ ...lane, bits: lane.bits.slice(0, length).padEnd(length, "0") })) });
  }
  return <>
    <div className="logic-actions vi-summary">
      <Indicator state={!connected ? "disconnected" : panel?.running ? "live" : "stopped"}
        detail={readingText(settings.clockHz, "Hz")} />
      <PanelKey disabled={!panel || !connected && !panel.running}
        onPress={() => send(panel?.running ? "stop" : "run")}>{panel?.running ? "Stop" : source ? "Arm" : "Run"}</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <label>Output path<select value={voltage ? "voltage" : "digital"} disabled={!!panel?.running}
      onChange={event => setVoltage(event.target.value === "voltage")}>
      <option value="digital">Digital events</option>
      <option value="voltage">Voltage to ground</option>
    </select></label>
    <fieldset className="pattern-controls" disabled={!panel}>
    <div className="logic-fields">
      <Dial label={protocol.kind === "rs232" ? "Baud" : "Clock"} unit={protocol.kind === "rs232" ? "Bd" : "Hz"}
        min={lanes ? 0.001 : 1} max={maxima[protocol.kind].rate} value={settings.clockHz} disabled={!panel}
        logarithmic coarse={2} fine={1.05} onChange={clockHz => change({ clockHz })} />
      <div className="logic-pair">
        {lanes && <NumberField label="Length" min={1} max={4096} value={settings.length} change={resize} />}
        {schedule.kind === "auto" && <NumberField label="Repeats" max={65535} value={settings.repeats} change={repeats => change({ repeats })} />}
      </div>
    </div>
    <div className="logic-pair">
      <label>Trigger<select value={schedule.kind} onChange={e => change({ schedule: e.target.value === "auto" ?
        { kind: "auto", intervalSeconds: 0 } : { kind: "burst", source: "internal" } })}>
        <option value="auto">Auto</option><option value="burst">Burst</option></select></label>
      {schedule.kind === "auto" ? <NumberField label="Interval (s)" fraction max={30} value={schedule.intervalSeconds}
        change={intervalSeconds => change({ schedule: { kind: "auto", intervalSeconds } })} /> :
        <label>Trigger source<select value={source} onChange={e => change({ schedule: { kind: "burst", source: e.target.value as typeof schedule.source } })}>
          <option value="internal">Internal</option><option value="manual">Manual</option><option value="external">Simulated external</option>
        </select></label>}
      {source && source !== "internal" && <>
        <NumberField label="Event time (s)" fraction max={9007} value={eventTime} change={setEventTime} />
        <PanelKey disabled={!panel?.running} onPress={() => send({ trigger: { source, seconds: eventTime } })}>
          {source === "manual" ? "Trigger once" : "External edge"}
        </PanelKey>
      </>}
    </div>
    <small>{source ? source === "internal" ? "One cycle at time zero per arm." :
      (panel?.events?.length ?? 0) + (panel?.events?.length === 1 ? " event." : " events.") + " Enter increasing simulation times. Overlapping bursts are refused. Edits and Stop clear events." :
      "0 repeats runs continuously. Interval is idle time between cycles."}</small>
    <PodControls voltage={voltage} pod={pod} serial={protocol.kind === "rs232"} change={pod => change({ pod })} />
    <PatternProgram protocol={protocol} settings={settings} input={output} selected={selected} change={change} />
    {(lanes || protocol.kind === "parallel") && <>
    <div className="pattern-lanes" aria-label="Digital lanes">
      {settings.lanes.map((item, i) =>
        <PanelKey key={i} pressed={i === selected} onPress={() => select(i)}>
          D{i} <small>{item.enabled ? lanes ? item.kind : "on" : "off"}</small>
          <strong>{!lanes ? protocol.kind === "parallel" && (protocol.triState & (1 << i)) !== 0 ? "Mask" : "Word" :
            item.kind === "data" ? item.bits : item.kind === "counter" ? "Bit " + i : item.kind}</strong>
        </PanelKey>)}
    </div>
    <div className="logic-pair">
      {output(selected)}
      {lanes && <label>Pattern<select value={lane.kind} disabled={!panel} onChange={e => edit({ kind: e.target.value as Lane["kind"] })}>
        <option value="data">Data</option><option value="clock">Clock</option><option value="counter">Counter</option>
        <option value="low">Low</option><option value="high">High</option>
        <option value="alternating">Alternating 01</option>
        {[8,16,32].map(n => <option key={n} value={"prbs" + n}>PRBS {n}</option>)}
      </select></label>}
    </div>
    <div className="logic-actions">
      <PanelKey pressed={lane.enabled} disabled={!panel} onPress={() => edit({ enabled: !lane.enabled })}>
        D{selected} enabled
      </PanelKey>
      {lanes && lane.kind === "data" && <LogicWord key={selected + "/" + settings.length} label="Lane data"
        bits={lane.bits} length={settings.length} change={bits => edit({ bits })} />}
    </div>
    </>}
    {lanes && <small>One cycle lasts {readingText(settings.length / settings.clockHz, "s")}. X is unknown. Z is high impedance.</small>}
    {panel && !voltage && !targets.length && <small>Add a digital pulse source to the circuit to drive a lane.</small>}
    <small>{voltage ? "Voltage mode allows 65,536 integration steps per batch. Burst times are measured from arming." :
      "Simulation limit per capture is 1,000,000 cycles and 1,000,000 edges."}</small>
    </fieldset>
  </>;
}
