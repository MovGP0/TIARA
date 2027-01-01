import { useId } from "react";
import { Rsx } from "../Rsx";
import { benchPanel, useVoltagePorts, type PanelProps } from "../BenchPanel";
import { useBench } from "../useBench";
import type { BenchKey } from "../benchTypes";
import type { SpectrumSettings } from "../spectrumTypes";
import "../controls/controls.css";
import "../receiver.css";

type SpectrumCommand = "RetryCommand" | { ChangeCommand: Partial<SpectrumSettings> }
  | { SendCommand: BenchKey };

function Analyzer({ sheet, prefs }: PanelProps<"spectrum">)
{
  const { port, channels } = useVoltagePorts(sheet, 2);
  const { panel, settings, change, send, error, retry, view } = useBench("spectrum", sheet, prefs, { type: "waveform" }, channels);
  const id = useId();
  return <Rsx view="SpectrumAnalyzer" snapshot={{ id, panel, settings, error, retry: view.state === "error", channels }}
    send={(command: SpectrumCommand) => {
      if (command === "RetryCommand") { retry(); }
      else if ("ChangeCommand" in command) { void change(command.ChangeCommand); }
      else { void send(command.SendCommand); }
    }} slots={{ input: port(0, "RF input"), output: port(1, "Tracking output") }} />;
}

export const SpectrumPanel = benchPanel("spectrum", "Spectrum analyzer", "1.5 GHz", Analyzer);
