import { Rsx } from "./Rsx";
import type { SignalCapture } from "./signalTypes";
import { readingText } from "./controls/units";

const volts = (value: number) => readingText(value, "V");
const time = (ps: number) => readingText(ps * 1e-12, "s");

function spectrogram({ capture, firstHz }: { capture: SignalCapture; firstHz: number })
{
  const rows = capture.spectrogram;
  const count = rows[0].rmsVolts.length;
  const peak = Math.max(...rows.flatMap(row => row.rmsVolts));
  const top = firstHz + capture.binHz * (count - 1);
  function paint(value: number)
  {
    if (!value || !peak) { return "#102330"; }
    const intensity = Math.max(0, 1 + Math.log10(value / peak) / 4);
    return "hsl(" + (205 - intensity * 160) + " 85% " + (12 + 48 * intensity) + "%)";
  }
  return {
    range: readingText(firstHz, "Hz") + " to " + readingText(top, "Hz"), bin: readingText(capture.binHz, "Hz"),
    period: time(rows[0].atPs) + " to " + time(rows.at(-1)!.atPs), peak: volts(peak),
    rows: rows.map(({ atPs, rmsVolts }) => rmsVolts.map((value, j) =>
      [paint(value), time(atPs) + " · " + readingText(firstHz + capture.binHz * j, "Hz") + " · " + volts(value) + " RMS"])),
  };
}

function trace(capture: SignalCapture)
{
  const { startPs, stepPs, volts: samples, minVolts, maxVolts, triggerPs } = capture;
  const span = (samples.length - 1) * stepPs;
  const scale = Math.max(Math.abs(minVolts), Math.abs(maxVolts)) || 1;
  const points = samples.map((v, i) => i * 1000 / (samples.length - 1) + "," + (200 - 180 * (v / scale))).join(" ");
  const triggerX = triggerPs === null ? null : 1000 * (triggerPs - startPs) / span;
  return { min: volts(minVolts), max: volts(maxVolts), mean: volts(capture.meanVolts), points, trigger: triggerX,
    start: time(startPs), end: time(startPs + span), mode: triggerPs === null ? "Auto" : "Trigger " + time(triggerPs) };
}

export function TimeRecord({ capture }: { capture: SignalCapture }) {
  return <Rsx view="SignalCapture" snapshot={{ trace: trace(capture) }} />;
}

export function SignalPlot({ capture, firstHz = 0 }: { capture?: SignalCapture | null; firstHz?: number }) {
  return <Rsx view="SignalCapture" snapshot={{
    trace: capture && trace(capture), spectrogram: capture && spectrogram({ capture, firstHz }),
  }} />;
}
