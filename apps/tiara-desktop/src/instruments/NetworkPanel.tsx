import { useState } from "react";
import { Dial } from "./controls/Dial";
import { Rsx } from "./Rsx";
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
  const props = { panel, settings, send, change };
  const ready = !!panel && channels.length === 2;
  async function sweep()
  {
    setBusy(true);
    try { await send("sweep"); }
    finally { setBusy(false); }
  }
  type NetworkCommand = "Sweep" | "Normalize" | "Reset" | "Retry" | { Tab: string }
    | { Parameter: NetworkSettings["parameter"] } | { Format: NetworkSettings["format"] }
    | { Aperture: number } | { Points: number } | { Log: boolean };
  function dispatch(command: NetworkCommand) {
    switch (command) {
      case "Sweep": return sweep();
      case "Normalize": return send("calibrate");
      case "Reset": return send("reset");
      case "Retry": return retry();
    }
    if ("Parameter" in command) {
      const parameter = command.Parameter;
      return change({ parameter, fixture: parameter === "transfer" ? false : settings.fixture,
        format: format === "swr" && parameter !== "s11" && parameter !== "s22" ? "magnitude" : format });
    }
    if ("Format" in command) return change({ format: command.Format });
    if ("Tab" in command) return select(command.Tab);
    if ("Log" in command) return change({ logarithmic: command.Log });
    if ("Points" in command) return change({ points: command.Points });
    return change({ aperture: command.Aperture });
  }
  return <Rsx view="NetworkPanel" send={dispatch} snapshot={{
    state: !ready ? "disconnected" : busy ? "live" : "stopped",
    detail: parameter.toUpperCase() + (trace ? " · " + trace.points.length + " points" : ""),
    normalize: !busy && !!trace && !trace.calibrated && (!panel?.processing || panel.processing.math === "off"),
    disabled: !panel || busy, error: error || null, retry: view.state === "error",
    tab, parameter, format, aperture: settings.aperture, points, logarithmic, segmented: !!settings.segments?.length,
  }} slots={{
    plot: <NetworkPlot panel={panel} settings={settings} memoryView={memory} />,
    controls: tab === "Bands" ? <SegmentTable {...props} /> :
          tab === "Calibration" ? <CalibrationControls {...props} /> :
          tab === "Trace" ? <TraceControls {...props} view={memory} setView={setMemory} /> :
          tab === "Limits" ? <NetworkLimits {...props} /> :
          tab === "Markers" ? <MarkerControls {...props} /> : null,
    span: <>
          <Dial label="Start" unit="Hz" min={1e-12} max={4.5e9} coarse={2} fine={1.01}
            logarithmic value={startHz} onChange={startHz => change({ startHz })} />
          <Dial label="Stop frequency" unit="Hz" min={1e-12} max={4.5e9} logarithmic coarse={2} fine={1.01}
            value={stopHz} onChange={stopHz => change({ stopHz })} />
          </>,
    reference: <Dial label="Reference" unit="Ω" min={1} max={1e6} coarse={5} fine={1}
            value={settings.referenceOhms} onChange={referenceOhms => change({ referenceOhms })} />,
    ports: <>{port(0, "Port 1")}{port(1, "Port 2")}</>,
  }} />;
}

export const NetworkPanel = benchPanel("network", "Network analyzer", "2 ports", Analyzer);
