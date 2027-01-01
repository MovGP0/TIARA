import { Rsx } from "./Rsx";
import { useLayoutEffect, useRef } from "react";
import { readingText } from "./controls/units";
import type { Signal, SignalBand, SignalInspection, SignalInspect, SignalMask } from "./signalTypes";
import type { ChangeSignal } from "./SignalControls";
import { TimeRecord } from "./SignalPlot";

const hz = (frequency: number) => readingText(frequency, "Hz");
const time = (ps: number) => readingText(ps * 1e-12, "s");
const rms = (v: number) => readingText(v, "V") + " RMS";
const normalized = (value: number, floor: number, range: number) =>
  Math.max(0, Math.min(1, (20 * Math.log10(value) - floor) / range));
const frequency = (band: SignalBand, bin: number) => band.firstHz + bin * band.binHz;

export function Spectrum({ band, data, mask, marker, density }: {
  band: SignalBand; data?: number[]; mask?: SignalMask | null; marker?: number; density?: SignalInspection;
})
{
  const count = data?.length ?? Math.round((band.lastHz - band.firstHz) / band.binHz) + 1;
  const x = (bin: number) => (bin + 0.5) / count * 1000;
  const range = density ? density.bucketDb * density.height : 100;
  const maximum = Math.max(...(data ?? []), ...(mask?.upper ?? []), ...(mask?.lower ?? []), 1e-6);
  const ceiling = Math.ceil(20 * Math.log10(maximum) / 10) * 10 + 10;
  const floor = density?.floorDbv ?? ceiling - range;
  const y = (v: number) => 300 * (1 - normalized(v, floor, range));
  const peak = data ? data.indexOf(Math.max(...data)) : -1;
  const limits = (["upper", "lower"] as const).flatMap(name => {
    const points = mask?.[name];
    if (!mask || !points) { return []; }
    const start = x((mask.startHz - band.firstHz) / band.binHz);
    const stop = x((mask.stopHz - band.firstHz) / band.binHz);
    return [[name, start, y(points[0]), Math.max(start + 4, stop), y(points[1])]];
  });
  return <Rsx view="SignalSpectrum" snapshot={{
    density: !!density, peak: data && hz(frequency(band, peak)) + " · " + rms(data[peak]),
    points: data?.map((v, i) => x(i) + "," + y(v)).join(" "), marker: marker === undefined ? null : x(marker),
    limits, top: floor + range, bottom: floor,
    labels: [hz(band.firstHz), hz(band.rbwHz) + " RBW · " + hz(band.binHz) + "/bin", hz(band.lastHz)],
  }} slots={density && { canvas: <DensityMap memory={density} count={count} /> }} />;
}

function DensityMap({ memory, count }: { memory: SignalInspection; count: number })
{
  const canvas = useRef<HTMLCanvasElement>(null);
  useLayoutEffect(() =>
  {
    const context = canvas.current?.getContext("2d");
    if (!context) { return; }
    context.clearRect(0, 0, count, memory.height);
    const maximum = memory.density.reduce((max, cell) => Math.max(max, cell.hits), 1);
    for (const cell of memory.density)
    {
      context.fillStyle = "hsla(" + (205 - 198 * Math.sqrt(cell.hits / maximum)) + ",95%,57%," + cell.opacity + ")";
      context.fillRect(cell.bin, memory.height - 1 - cell.bucket, 1, 1);
    }
  }, [memory, count]);
  return <canvas aria-label="Density by frequency and amplitude" role="img" ref={canvas} width={count} height={memory.height} />;
}

export function HistoryMap({ memory, inspect }: { memory: SignalInspection; inspect: (command: SignalInspect) => void })
{
  const canvas = useRef<HTMLCanvasElement>(null);
  const { history, selected, markerTrace, markerBin } = memory;
  const count = history[0].rmsVolts.length;
  useLayoutEffect(() =>
  {
    const context = canvas.current?.getContext("2d");
    if (!context) { return; }
    const peak = Math.max(...history.map(row => Math.max(...row.rmsVolts))) || 1;
    history.forEach(({ rmsVolts }, i) => rmsVolts.forEach((v, j) =>
    {
      const intensity = normalized(v / peak, -80, 80);
      context.fillStyle = "hsl(" + (210 - intensity * 166) + " 85% " + (13 + 47 * intensity) + "%)";
      context.fillRect(j, i, 1, 1);
    }));
  }, [history]);
  return <div className="sa-history">
    <canvas ref={canvas} width={count} height={history.length} role="img" aria-label="Spectrogram history, newest at top"
      onClick={event =>
      {
        const bounds = event.currentTarget.getBoundingClientRect();
        inspect({ trace: Math.min(history.length, 1 + Math.floor(history.length * (event.clientY - bounds.top) / bounds.height)) });
      }} />
    <div style={{ top: (selected - 0.5) / history.length * 100 + "%" }} />
    <i style={{ top: (markerTrace - 0.5) / history.length * 100 + "%", left: (markerBin + 0.5) / count * 100 + "%" }} />
  </div>;
}

export type TraceCommand = { Trace: number } | { Seconds: number };
export function moveTrace(command: TraceCommand): SignalInspect {
  return "Trace" in command ? { trace: command.Trace } : { timePs: Math.round(command.Seconds * 1e12) };
}

export function TraceHistory({ band, memory, inspect }: {
  band: SignalBand; memory: SignalInspection; inspect: (command: SignalInspect) => void;
})
{
  const { history, selected, markerTrace, coupled, markerBin } = memory;
  const row = history[selected - 1];
  const marker = history[markerTrace - 1];
  if (!row || !marker) { return <div className="receiver-screen">Acquire a record to inspect traces.</div>; }
  type Command = TraceCommand | { Marker: number } | { Bin: number } | { Couple: boolean };
  return <Rsx view="SignalInspector" snapshot={{
    type: "History", trace: { index: selected, count: history.length, seconds: row.atPs / 1e12 },
    time: time(row.atPs), marker: markerTrace, bin: markerBin, bins: row.rmsVolts.length,
    coupled, at: time(marker.atPs), value: hz(frequency(band, markerBin)) + " · " + rms(marker.rmsVolts[markerBin]),
  }} send={(command: Command) => inspect("Marker" in command ? { markerTrace: command.Marker }
    : "Bin" in command ? { markerBin: command.Bin } : "Couple" in command ? { couple: command.Couple } : moveTrace(command))}
    slots={{ history: <HistoryMap memory={memory} inspect={inspect} />,
      spectrum: <Spectrum band={band} data={row.rmsVolts} marker={markerBin} /> }} />;
}

export function Density({ panel, change, clear }: { panel: Signal; change: ChangeSignal; clear: () => void })
{
  const memory = panel.inspection;
  const seconds = panel.settings.persistenceSeconds;
  const peak = memory?.density.reduce((max, cell) => Math.max(max, cell.hits), 0);
  const active = !!panel.band && !!memory?.history.length;
  return <Rsx view="SignalInspector" snapshot={{
    type: "Density", cells: memory?.density.length ?? 0, peak: peak ?? 0, active, seconds,
  }} send={(command: "Clear" | { Persistence: number | null }) => command === "Clear" ? clear() :
    change({ persistenceSeconds: command.Persistence })}
    slots={{ spectrum: active && <Spectrum band={panel.band!} density={memory} data={memory!.history[0].rmsVolts} /> }} />;
}

export function MaskPlot({ panel }: { panel: Signal })
{
  const mask = panel.settings.mask;
  if (!panel.band || !mask) { return null; }
  return <Rsx view="SignalInspector" snapshot={{
    type: "Mask", hint: panel.capture ? "Matched " + time(panel.capture.triggerPs ?? 0)
      : panel.mode === "single" ? "Waiting for match" : "Ready for Single",
    upper: mask.upper?.map(rms).join(" → "), lower: mask.lower?.map(rms).join(" → "),
  }} slots={{
    spectrum: <Spectrum band={panel.band} data={panel.capture?.spectrogram[0]?.rmsVolts} mask={mask} />,
    time: panel.capture && <TimeRecord capture={panel.capture} />,
  }} />;
}
