import { useState } from "react";
import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { NetworkPlot } from "./NetworkPlot";
import type { NetworkSettings } from "./networkTypes";
import "./receiver.css";

function Analyzer({ sheet, prefs }: PanelProps<"network">)
{
  const { port, channels } = useVoltagePorts(sheet, 2);
  const { panel, settings, change, send, error, retry, view } = useBench("network", sheet, prefs, { type: "waveform" }, channels);
  const [markers, select] = useState(false);
  const [busy, setBusy] = useState(false);
  const { parameter, format, startHz, stopHz, logarithmic, points, markersHz } = settings;
  const trace = panel?.trace;
  const ready = !!panel && channels.length === 2;
  async function sweep()
  {
    setBusy(true);
    try { await send("sweep"); }
    finally { setBusy(false); }
  }
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!ready ? "disconnected" : busy ? "live" : "stopped"}
        detail={parameter.toUpperCase() + (trace ? " · " + trace.points.length + " points" : "")} />
      <PanelKey disabled={!ready || busy} onPress={sweep}>{busy ? "Sweeping" : "Sweep"}</PanelKey>
      <PanelKey disabled={busy || !trace || trace.calibrated} onPress={() => send("calibrate")}>Normalize</PanelKey>
      <PanelKey disabled={!panel || busy} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="receiver">
      <NetworkPlot trace={trace} settings={settings} />
      <fieldset className="receiver-bank" disabled={!panel || busy}>
        <div className="bench-pair">
          <label>Parameter<select value={parameter}
            onChange={event => change({ parameter: event.target.value as NetworkSettings["parameter"] })}>
            <option value="s11">S11</option><option value="s21">S21</option>
            <option value="s12">S12</option><option value="s22">S22</option><option value="transfer">Transfer</option>
          </select></label>
          <label>Display<select value={format}
            onChange={event => change({ format: event.target.value as NetworkSettings["format"] })}>
            <option value="magnitude">Magnitude</option><option value="phase">Phase</option>
            <option value="smith">Smith</option><option value="bode">Bode</option>
          </select></label>
        </div>
        <div className="bench-pair">
          <PanelKey pressed={!markers} onPress={() => select(false)}>Stimulus</PanelKey>
          <PanelKey pressed={markers} onPress={() => select(true)}>Markers</PanelKey>
        </div>
        {!markers ? <>
          <Dial label="Start" unit="Hz" min={1e-12} max={4.5e9} coarse={2} fine={1.01}
            logarithmic value={startHz} onChange={startHz => change({ startHz })} />
          <Dial label="Stop frequency" unit="Hz" min={1e-12} max={4.5e9} logarithmic coarse={2} fine={1.01}
            value={stopHz} onChange={stopHz => change({ stopHz })} />
          <div className="bench-pair">
            <label>Spacing<select value={logarithmic ? "log" : "linear"}
              onChange={event => change({ logarithmic: event.target.value === "log" })}>
              <option value="log">Log</option><option value="linear">Linear</option>
            </select></label>
            <label>Points<input type="number" key={points} defaultValue={points} min={2} max={1601}
              onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
              onBlur={event =>
              {
                const n = event.target.valueAsNumber;
                if (event.target.validity.valid && Number.isInteger(n)) { void change({ points: n }); }
                else { event.target.value = String(points); }
              }} /></label>
          </div>
          <Dial label="Reference" unit="Ω" min={1} max={1e6} coarse={5} fine={1}
            value={settings.referenceOhms} onChange={referenceOhms => change({ referenceOhms })} />
        </> : markersHz.map((value, i) =>
          <Dial label={"Marker " + (i + 1)} key={i} unit="Hz" min={0} max={4.5e9}
            coarse={(stopHz - startHz) / 10} fine={(stopHz - startHz) / points} value={value}
            onChange={hz => change({ markersHz: i === 0 ? [hz, markersHz[1]] : [markersHz[0], hz] })} />)}
      </fieldset>
    </div>
    <div className="bench-fields">
      {port(0, "Port 1")}
      {port(1, "Port 2")}
    </div>
    <small>Use an unpowered passive circuit. Normalize divides the response by the current complex trace. Reset clears calibration.</small>
  </>;
}

export const NetworkPanel = benchPanel("network", "Network analyzer", "2 ports", Analyzer);
