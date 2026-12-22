import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { downloadCsv } from "./csv";
import { SignalPlot } from "./SignalPlot";
import type { SignalSettings } from "./signalTypes";
import "./receiver.css";

const sizes = [16, 32, 64, 128, 256, 512, 1024];

function Analyzer({ sheet, prefs }: PanelProps<"signal">)
{
  const { port, channels } = useVoltagePorts(sheet, 1);
  const { panel, settings, change, send, error, retry, view } = useBench("signal", sheet, prefs, { type: "waveform" }, channels);
  const { sampleRateHz, samples, fftSize, trigger, levelVolts, pretriggerPercent } = settings;
  const capture = panel?.capture;
  const running = !!panel && panel.mode !== "stop";
  const ready = !!panel && channels.length > 0;
  function save()
  {
    if (!capture) { return; }
    downloadCsv("signal.csv", "time_ps,volts", capture.volts.map((v, i) => [capture.startPs + i * capture.stepPs, v]));
  }
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!ready ? "disconnected" : running ? "live" : "stopped"} detail={capture ?
        readingText(capture.rmsVolts, "V") + " RMS" : panel?.mode === "single" ? "Armed" : readingText(sampleRateHz, "Hz")} />
      <PanelKey disabled={!ready && !running} onPress={() => send(running ? "stop" : "run")}>{running ? "Stop" : "Run"}</PanelKey>
      <PanelKey disabled={!ready} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey disabled={!capture} onPress={save}>Export CSV</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="receiver">
      <SignalPlot capture={capture} />
      <fieldset className="receiver-bank" disabled={!panel}>
        <Dial label="Sample rate" unit="Hz" min={1} max={1e12} coarse={2} fine={1.01}
          logarithmic value={sampleRateHz} onChange={sampleRateHz => change({ sampleRateHz })} />
        <div className="bench-pair">
          <label>Samples<input type="number" key={samples} defaultValue={samples} min={32} max={1024}
            onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
            onBlur={event =>
            {
              const n = event.target.valueAsNumber;
              if (event.target.validity.valid && Number.isInteger(n))
              {
                void change({ samples: n, fftSize: Math.min(fftSize, 2 ** Math.floor(Math.log2(n))) });
              }
              else { event.target.value = String(samples); }
            }} /></label>
          <label>FFT size<select value={fftSize} onChange={event => change({ fftSize: Number(event.target.value) })}>
            {sizes.filter(n => n <= samples).map(n => <option key={n}>{n}</option>)}
          </select></label>
        </div>
        <label>Trigger<select value={trigger}
          onChange={event => change({ trigger: event.target.value as SignalSettings["trigger"] })}>
          <option value="auto">Auto</option><option value="rising">Rising</option><option value="falling">Falling</option>
        </select></label>
        <Dial label="Level" unit="V" min={-1e12} max={1e12} coarse={0.1} fine={0.001} disabled={trigger === "auto"}
          value={levelVolts} onChange={levelVolts => change({ levelVolts })} />
        <Dial label="Pretrigger (%)" unit="" min={0} max={100} coarse={5} fine={0.1} disabled={trigger === "auto"}
          value={pretriggerPercent} onChange={pretriggerPercent => change({ pretriggerPercent })} />
        {port(0, "Signal input")}
      </fieldset>
    </div>
  </>;
}

export const SignalPanel = benchPanel("signal", "Signal analyzer", "FFT", Analyzer);
