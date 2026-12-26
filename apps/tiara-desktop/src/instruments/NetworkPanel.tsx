import { useState } from "react";
import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { NetworkPlot } from "./NetworkPlot";
import type { NetworkSettings } from "./networkTypes";
import { NetworkLimits } from "./NetworkLimits";
import { SegmentTable, MarkerControls, CalibrationControls, TraceControls, type MemoryView } from "./NetworkControls";
import "./receiver.css";
import "./network.css";

function Analyzer({ sheet, prefs }: PanelProps<"network">)
{
  const { port, channels } = useVoltagePorts(sheet, 2);
  const { panel, settings, change, send, error, retry, view } = useBench("network", sheet, prefs, { type: "waveform" }, channels);
  const [tab, select] = useState("Stimulus");
  const [memory, setMemory] = useState<MemoryView>("data");
  const [busy, setBusy] = useState(false);
  const { parameter, format, startHz, stopHz, logarithmic, points } = settings;
  const trace = panel?.trace;
  const reflection = parameter === "s11" || parameter === "s22";
  const props = { panel, settings, send, change };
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
      <PanelKey disabled={busy || !trace || trace.calibrated || (panel?.processing && panel.processing.math !== "off")} onPress={() => send("calibrate")}>Normalize</PanelKey>
      <PanelKey disabled={!panel || busy} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="receiver">
      <NetworkPlot panel={panel} settings={settings} memoryView={memory} />
      <fieldset className="receiver-bank" disabled={!panel || busy}>
        <div className="bench-pair">
          <label>Parameter<select value={parameter}
            onChange={event =>
            {
              const parameter = event.target.value as NetworkSettings["parameter"];
              void change({ parameter, fixture: parameter === "transfer" ? false : settings.fixture,
                format: format === "swr" && parameter !== "s11" && parameter !== "s22" ? "magnitude" : format });
            }}>
            <option value="s11">S11</option><option value="s21">S21</option>
            <option value="s12">S12</option><option value="s22">S22</option><option value="transfer">Transfer</option>
          </select></label>
          <label>Display<select value={format}
            onChange={event => change({ format: event.target.value as NetworkSettings["format"] })}>
            <option value="magnitude">Magnitude</option><option value="phase">Phase</option>
            <option value="unwrapped">Unwrapped</option><option value="delay">Group delay</option>
            <option value="swr" disabled={!reflection}>SWR</option><option value="polar">Polar</option>
            <option value="smith">Smith</option><option value="bode">Bode</option>
          </select></label>
        </div>
        {format === "delay" && <label>Aperture (points)
          <input type="number" key={settings.aperture} defaultValue={settings.aperture ?? 11} min={2} max={1601}
            onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
            onBlur={event =>
            {
              const aperture = event.target.valueAsNumber;
              if (Number.isInteger(aperture) && event.target.validity.valid) { void change({ aperture }); }
              else { event.target.value = String(settings.aperture ?? 11); }
            }} /></label>}
        <div className="bench-pair">
          {["Stimulus", "Bands", "Markers", "Calibration", "Trace", "Limits"].map(label =>
            <PanelKey key={label} pressed={tab === label} onPress={() => select(label)}>{label}</PanelKey>)}
        </div>
        {tab === "Bands" ? <SegmentTable {...props} /> :
          tab === "Calibration" ? <CalibrationControls {...props} /> :
          tab === "Trace" ? <TraceControls {...props} view={memory} setView={setMemory} /> :
          tab === "Limits" ? <NetworkLimits {...props} /> :
          tab === "Markers" ? <MarkerControls {...props} /> : <>
          {!settings.segments?.length ? <>
          <Dial label="Start" unit="Hz" min={1e-12} max={4.5e9} coarse={2} fine={1.01}
            logarithmic value={startHz} onChange={startHz => change({ startHz })} />
          <Dial label="Stop frequency" unit="Hz" min={1e-12} max={4.5e9} logarithmic coarse={2} fine={1.01}
            value={stopHz} onChange={stopHz => change({ stopHz })} />
          </> : <small>Segmented sweep. Edit ranges and points in Bands.</small>}
          <div className="bench-pair">
            <label>Spacing<select value={logarithmic ? "log" : "linear"}
              onChange={event => change({ logarithmic: event.target.value === "log" })}>
              <option value="log">Log</option><option value="linear">Linear</option>
            </select></label>
            <label>Points<input type="number" disabled={!!settings.segments?.length} key={points} defaultValue={points} min={2} max={1601}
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
        </>}
      </fieldset>
    </div>
    <div className="bench-fields">
      {port(0, "Port 1")}
      {port(1, "Port 2")}
    </div>
    <small>Use an unpowered passive circuit. Normalize divides the response by the current complex trace. Reset clears the sweep, markers and standards.</small>
  </>;
}

export const NetworkPanel = benchPanel("network", "Network analyzer", "2 ports", Analyzer);
