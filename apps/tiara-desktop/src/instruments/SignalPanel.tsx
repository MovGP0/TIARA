import { useState } from "react";
import { Dial } from "./controls/Dial";
import { Rsx } from "./Rsx";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { downloadCsv } from "./csv";
import { SignalPlot } from "./SignalPlot";
import { defaultMask } from "./SignalControls";
import { TraceHistory, Density, MaskPlot } from "./SignalInspection";
import { SignalPower } from "./SignalPower";
import type { SignalMask, SignalSettings, SignalWindow } from "./signalTypes";
import "./receiver.css";
import "./signal.css";

type SignalCommand = "Run" | "Single" | "Clear" | "Export" | "Retry" | "FullSpan"
  | { Display: string } | { Trigger: SignalSettings["trigger"] } | { Samples: number } | { Fft: string }
  | { Window: SignalWindow } | { Rbw: string } | { Band: { center: number; span: number } };

function Analyzer({ sheet, prefs }: PanelProps<"signal">)
{
  const { port, channels } = useVoltagePorts(sheet, 1);
  const { panel, settings, change, send, error, retry, view } = useBench("signal", sheet, prefs, { type: "waveform" }, channels);
  const { sampleRateHz, samples, fftSize, trigger, levelVolts, pretriggerPercent } = settings;
  const capture = panel?.capture;
  const running = !!panel && panel.mode !== "stop";
  const ready = !!panel && channels.length > 0;
  const [display, setDisplay] = useState("Time");
  const masked = trigger === "mask";
  const band = panel?.band;
  const active = display === "Mask" && !masked ? "Time" : display;
  function save()
  {
    if (!capture) { return; }
    downloadCsv("signal.csv", "time_ps,volts", capture.volts.map((v, i) => [capture.startPs + i * capture.stepPs, v]));
  }
  const limit = band?.nyquistHz ?? sampleRateHz / 2;
  const mask = settings.mask ?? defaultMask(band);
  function control(command: SignalCommand) {
    switch (command) {
      case "Run": return send(running ? "stop" : "run");
      case "Single": return send("single");
      case "Clear": return send("reset");
      case "Export": return save();
      case "Retry": return retry();
      case "FullSpan": return change({ centerHz: null, spanHz: null });
    }
    if ("Display" in command) { return setDisplay(command.Display); }
    if ("Trigger" in command) {
      const trigger = command.Trigger;
      setDisplay(trigger === "mask" ? "Mask" : "Time");
      return change({ trigger, mask: trigger === "mask" ? defaultMask(band) : null });
    }
    if ("Samples" in command) {
      const samples = command.Samples;
      return change({ samples, fftSize: Math.min(fftSize, 2 ** Math.floor(Math.log2(samples))), rbw: null });
    }
    if ("Fft" in command) { return change({ fftSize: Number(command.Fft) }); }
    if ("Window" in command) {
      return change({ window: command.Window, rbw: command.Window === "rectangular" && settings.rbw ? 1 : settings.rbw });
    }
    if ("Rbw" in command) { return change({ rbw: Number(command.Rbw) || null }); }
    return change({ centerHz: command.Band.center, spanHz: command.Band.span });
  }
  return <Rsx view="SignalAnalyzer" send={control} snapshot={{
    ready, running, connected: !!panel, captured: !!capture, retry: view.state === "error", error: error || null,
    detail: capture ? readingText(capture.rmsVolts, "V") + " RMS" : panel?.mode === "single" ? "Armed" : readingText(sampleRateHz, "Hz"),
    active, trigger, samples, fftSize: settings.rbw && band ? band.fftSize : fftSize,
    window: settings.window ?? "rectangular", rbw: settings.rbw, center: settings.centerHz ?? limit / 2,
    span: settings.spanHz ?? limit, band: band && [band.rbwHz, band.binHz, limit].map(n => readingText(n, "Hz")),
  }} slots={{
    display: active === "History" && band && panel?.inspection
      ? <TraceHistory band={band} memory={panel.inspection} inspect={inspect => send({ inspect })} />
      : active === "Power" && panel ? <SignalPower panel={panel} change={change} inspect={inspect => send({ inspect })} />
      : active === "Density" && panel ? <Density panel={panel} change={change} clear={() => send("clear")} />
      : active === "Mask" && panel ? <MaskPlot panel={panel} />
      : <SignalPlot capture={capture} firstHz={band?.firstHz} />,
    rate: <Dial label="Sample rate" unit="Hz" min={1} max={1e12} coarse={2} fine={1.01}
      logarithmic value={sampleRateHz} onChange={sampleRateHz => change({ sampleRateHz })} />,
    trigger: masked ? <Rsx key={JSON.stringify(mask)} view="FrequencyMask" snapshot={mask}
      send={(mask: SignalMask) => change({ trigger: "mask", mask })} />
    : <><Dial label="Level" unit="V" min={-1e12} max={1e12} coarse={0.1} fine={0.001} disabled={trigger === "auto"}
      value={levelVolts} onChange={levelVolts => change({ levelVolts })} />
    <Dial label="Pretrigger (%)" unit="" min={0} max={100} coarse={5} fine={0.1} disabled={trigger === "auto"}
      value={pretriggerPercent} onChange={pretriggerPercent => change({ pretriggerPercent })} /></>,
    leads: port(0, "Signal input"),
  }} />;
}

export const SignalPanel = benchPanel("signal", "Signal analyzer", "FFT", Analyzer);
