import { useState } from "react";
import type { Snapshot } from "../types";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { useBench, type Preferences } from "./useBench";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { Dial } from "./controls/Dial";
import { readingText } from "./controls/units";
import { LogicWord, logicMode, useLogicProbes } from "./logicControls";
import type { Lane } from "./digitalTypes";
import { LogicAnalyzer } from "./LogicAnalyzer";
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
  const { channels, input } = useLogicProbes(sheet);
  const { panel, settings, change, send, error, retry, view } = useBench("pattern", sheet, prefs, logicMode, channels);
  const [selected, select] = useState(0);
  const lane = settings.lanes[selected];
  const targets = view.state === "live" ? view.editableInputs ?? [] : [];
  const connected = channels.some(c => settings.lanes[c.number - 1].enabled);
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
        onPress={() => send(panel?.running ? "stop" : "run")}>{panel?.running ? "Stop" : "Run"}</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="logic-fields">
      <Dial label="Clock" unit="Hz" min={0.001} max={50e6} value={settings.clockHz} disabled={!panel}
        logarithmic coarse={2} fine={1.05} onChange={clockHz => change({ clockHz })} />
      <div className="logic-pair">
        <label>Length<input type="number" min={1} max={4096} step={1} key={settings.length} defaultValue={settings.length}
          disabled={!panel} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
          onBlur={event =>
          {
            const n = event.target.valueAsNumber;
            if (Number.isInteger(n) && n >= 1 && n <= 4096) { resize(n); }
            else { event.target.value = String(settings.length); }
          }} /></label>
        <label>Repeats<input type="number" min={0} max={65535} step={1} key={"r" + settings.repeats}
          defaultValue={settings.repeats} disabled={!panel}
          onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
          onBlur={event =>
          {
            const repeats = event.target.valueAsNumber;
            if (Number.isInteger(repeats) && repeats >= 0 && repeats <= 65535) { void change({ repeats }); }
            else { event.target.value = String(settings.repeats); }
          }} /></label>
      </div>
    </div>
    <small>0 repeats runs continuously. One cycle lasts {readingText(settings.length / settings.clockHz, "s")}.</small>
    <div className="pattern-lanes" aria-label="Digital lanes">
      {settings.lanes.map((item, i) =>
        <PanelKey key={i} pressed={i === selected} onPress={() => select(i)}>
          D{i} <small>{item.enabled ? item.kind : "off"}</small>
          <strong>{item.kind === "data" ? item.bits : item.kind === "counter" ? "Bit " + i : item.kind}</strong>
        </PanelKey>)}
    </div>
    <div className="logic-pair">
      {input(selected, targets)}
      <label>Pattern<select value={lane.kind} disabled={!panel} onChange={e => edit({ kind: e.target.value as Lane["kind"] })}>
        <option value="data">Data</option><option value="clock">Clock</option><option value="counter">Counter</option>
        <option value="low">Low</option><option value="high">High</option>
      </select></label>
    </div>
    {panel && !targets.length && <small>Add a digital pulse source to the circuit to drive a lane.</small>}
    <div className="logic-actions">
      <PanelKey pressed={lane.enabled} disabled={!panel} onPress={() => edit({ enabled: !lane.enabled })}>
        D{selected} enabled
      </PanelKey>
      {lane.kind === "data" && <LogicWord key={selected + "/" + settings.length} label="Lane data"
        bits={lane.bits} length={settings.length} change={bits => edit({ bits })} />}
    </div>
    <small>X is unknown. Z is high impedance.</small>
  </>;
}
