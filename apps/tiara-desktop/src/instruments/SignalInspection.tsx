import { Rsx } from "./Rsx";
import { readingText } from "./controls/units";
import type { Signal, SignalBand, SignalInspection, SignalInspect, SignalMask } from "./signalTypes";
import type { ChangeSignal } from "./SignalControls";
import { TimeRecord } from "./SignalPlot";

const hz = (frequency: number) => readingText(frequency, "Hz");
const time = (ps: number) => readingText(ps * 1e-12, "s");
const rms = (v: number) => readingText(v, "V") + " RMS";
const frequency = (band: SignalBand, bin: number) => band.firstHz + bin * band.binHz;

export function Spectrum({ band, data, mask, marker, density }: {
  band: SignalBand; data?: number[]; mask?: SignalMask | null; marker?: number; density?: SignalInspection;
})
{
  return <Rsx view="SignalSpectrum" snapshot={{
    band, data, mask, marker, density: density && [density.floorDbv, density.bucketDb, density.height],
  }} slots={density && data ? { canvas: <DensityMap memory={density} count={data.length} /> } : undefined} />;
}

function DensityMap({ memory, count }: { memory: SignalInspection; count: number })
{
  return <Rsx view="SignalMap" snapshot={{
    type: "Density", width: count, height: memory.height, cells: memory.density,
  }} />;
}

export function HistoryMap({ memory, inspect }: { memory: SignalInspection; inspect: (command: SignalInspect) => void })
{
  const { history, selected, markerTrace, markerBin } = memory;
  return <Rsx view="SignalMap" snapshot={{
    type: "History", width: history[0].rmsVolts.length, height: history.length, samples: history.map(row => row.rmsVolts),
    selected, marker: markerTrace, bin: markerBin,
  }} send={inspect} />;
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
  if (!row || !marker) { return <Rsx view="SignalInspector" snapshot={{type: "Empty"}} />; }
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
