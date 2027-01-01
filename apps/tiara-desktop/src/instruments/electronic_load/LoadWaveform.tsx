import { Rsx } from "../Rsx";
import { downloadCsv } from "../csv";
import type { LoadSettings } from "../powerTypes";
import type { Tick } from "../powerClock";
import "./load-waveform.css";

type Sample = { atPs: Tick; volts: number; amperes: number; gap: boolean };
type Data = "current" | "voltage" | "power" | "resistance";
type View = { mode: "roll" | "fast"; seconds: number; quantity: Data };
export type WaveformPanel = View & { enabled: boolean; paused: boolean; samples: Sample[] };
export type WaveformControl = { enabled: boolean } | { paused: boolean } | { view: View };

type WaveCommand = WaveformControl | { rows: (number | string)[][] };

export function LoadWaveform({ waveform, settings, display }: {
  waveform?: WaveformPanel; settings: LoadSettings; display: (control: WaveformControl) => void;
})
{
  function send(command: WaveCommand)
  {
    if ("rows" in command) {
      downloadCsv("load-waveform.csv", "time_ps,time_s,volts,amperes,watts,ohms,gap", command.rows);
    } else {
      display(command);
    }
  }
  return <Rsx view="LoadWaveform" snapshot={{ dynamic: settings.dynamic, kind: settings.program?.kind, wave: waveform }} send={send} />;
}
