import { useId } from "react";
import { Rsx } from "./Rsx";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { downloadCsv } from "./csv";
import type { BenchKey } from "./benchTypes";
import type { SignalSettings } from "./signalTypes";
import "./controls/controls.css";
import "./receiver.css";
import "./signal.css";

type SignalCommand = "RetryCommand" | { ChangeCommand: Partial<SignalSettings> }
  | { SendCommand: BenchKey } | { ExportCommand: number[][] };

function Analyzer({ sheet, prefs }: PanelProps<"signal">)
{
  const { port, channels } = useVoltagePorts(sheet, 1);
  const { panel, settings, change, send, error, retry, view } = useBench("signal", sheet, prefs, { type: "waveform" }, channels);
  const id = useId();
  return <Rsx view="SignalAnalyzer" snapshot={{ id, panel, settings, error, retry: view.state === "error", channels }}
    send={(command: SignalCommand) => {
      if (command === "RetryCommand") { retry(); }
      else if ("ExportCommand" in command) { downloadCsv("signal.csv", "time_ps,volts", command.ExportCommand); }
      else if ("ChangeCommand" in command) { void change(command.ChangeCommand); }
      else { void send(command.SendCommand); }
    }} slots={{ leads: port(0, "Signal input") }} />;
}

export const SignalPanel = benchPanel("signal", "Signal analyzer", "FFT", Analyzer);
