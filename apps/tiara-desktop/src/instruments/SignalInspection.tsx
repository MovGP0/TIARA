import { useLayoutEffect, useRef } from "react";
import { readingText } from "./controls/units";
import { PanelKey } from "./controls/PanelControls";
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
  return <>
    <div className="receiver-row">
      <b>{density ? "Latest spectrum" : "Spectrum"}</b>
      {data && <span>Peak {hz(frequency(band, peak))} · {rms(data[peak])}</span>}
    </div>
    <div className={"receiver-grid sa-spectrum" + (density ? " sa-tall" : "")}>
      {density && <DensityMap memory={density} count={count} />}
      <svg viewBox="0 0 1000 300" preserveAspectRatio="none" role="img" aria-label="RMS voltage spectrum">
        {data && <polyline points={data.map((v, i) => x(i) + "," + y(v)).join(" ")} />}
        {marker !== undefined && <line x1={x(marker)} y1={0} x2={x(marker)} y2={300} />}
        {mask && (["upper", "lower"] as const).map(key =>
        {
          const points = mask[key];
          if (!points) { return null; }
          const start = x((mask.startHz - band.firstHz) / band.binHz);
          const stop = x((mask.stopHz - band.firstHz) / band.binHz);
          return <line className={"sa-" + key} key={key} x1={start} y1={y(points[0])} x2={Math.max(start + 4, stop)} y2={y(points[1])} />;
        })}
      </svg>
      <small>{floor + range} dBV</small><small>{floor} dBV</small>
    </div>
    <div className="receiver-row">
      <span>{hz(band.firstHz)}</span><strong>{hz(band.rbwHz)} RBW · {hz(band.binHz)}/bin</strong><span>{hz(band.lastHz)}</span>
    </div>
  </>;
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

export function NumberInput({ label, value, min, max, step = 1, commit }: {
  label: string; value: number; min: number; max?: number; step?: number | "any"; commit: (value: number) => void;
})
{
  return <label>{label}<input type="number" key={value} min={min} max={max} step={step} defaultValue={value} required
    onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
    onBlur={({ target }) =>
    {
      if (target.validity.valid && target.valueAsNumber !== value) { commit(target.valueAsNumber); }
      target.value = String(value);
    }} /></label>;
}

export function TraceHistory({ band, memory, inspect }: {
  band: SignalBand; memory: SignalInspection; inspect: (command: SignalInspect) => void;
})
{
  const { history, selected, markerTrace, coupled, markerBin } = memory;
  const row = history[selected - 1];
  const marker = history[markerTrace - 1];
  if (!row || !marker) { return <div className="receiver-screen">Acquire a record to inspect traces.</div>; }
  return <div className="receiver-screen">
    <div className="receiver-row"><b>Trace {selected} of {history.length}</b><span>{time(row.atPs)} · Newest at top</span></div>
    <HistoryMap memory={memory} inspect={inspect} />
    <div className="bench-pair">
      <NumberInput label="Trace number" value={selected} min={1} max={history.length} commit={trace => inspect({ trace })} />
      <NumberInput label="Trace time (s)" value={row.atPs / 1e12} step="any" min={0} max={Number.MAX_SAFE_INTEGER / 1e12}
        commit={seconds => inspect({ timePs: Math.round(seconds * 1e12) })} />
    </div>
    <Spectrum band={band} data={row.rmsVolts} marker={markerBin} />
    <div className="receiver-row"><strong>Z{markerTrace} · {time(marker.atPs)}</strong>
      <span>{hz(frequency(band, markerBin))} · {rms(marker.rmsVolts[markerBin])}</span></div>
    <div className="sa-trace-fields">
      <NumberInput label="Marker bin" value={markerBin} min={0} max={row.rmsVolts.length - 1} commit={bin => inspect({ markerBin: bin })} />
      <NumberInput label="Marker Z" value={markerTrace} min={1} max={history.length} commit={trace => inspect({ markerTrace: trace })} />
      <label className="sa-switch"><input type="checkbox" checked={coupled} onChange={event => inspect({ couple: event.target.checked })} />Couple marker</label>
    </div>
  </div>;
}

export function Density({ panel, change, clear }: { panel: Signal; change: ChangeSignal; clear: () => void })
{
  const memory = panel.inspection;
  const seconds = panel.settings.persistenceSeconds;
  const peak = memory?.density.reduce((max, cell) => Math.max(max, cell.hits), 0);
  return <div className="receiver-screen">
    <div className="receiver-row"><b>Density</b><span>{memory?.density.length ?? 0} cells · Max {peak ?? 0} hits</span></div>
    {panel.band && memory?.history.length ? <Spectrum band={panel.band} density={memory} data={memory.history[0].rmsVolts} /> :
      <p>Acquire a record to build the density map.</p>}
    <div className="sa-legend">Rare<i />Frequent</div>
    <div className="sa-trace-fields">
      <label className="sa-switch"><input type="checkbox" checked={seconds == null}
        onChange={event => change({ persistenceSeconds: event.target.checked ? null : 0.01 })} />Infinite</label>
      {seconds != null && <NumberInput label="Persistence (s)" min={1e-12} step="any" value={seconds}
        commit={persistenceSeconds => change({ persistenceSeconds })} />}
      <PanelKey onPress={clear}>Clear density</PanelKey>
    </div>
    <small>Changing persistence clears previous hits. Stop freezes fading.</small>
  </div>;
}

export function MaskPlot({ panel }: { panel: Signal })
{
  const mask = panel.settings.mask;
  if (!panel.band || !mask) { return null; }
  return <div className="receiver-screen sa-event">
    <div className="receiver-row"><b>Frequency mask</b>
      <span>{panel.capture ? "Matched " + time(panel.capture.triggerPs ?? 0) : panel.mode === "single" ? "Waiting for match" : "Ready for Single"}</span>
    </div>
    <Spectrum band={panel.band} data={panel.capture?.spectrogram[0]?.rmsVolts} mask={mask} />
    <div className="receiver-row">
      {mask.upper && <strong>Upper ≥ {mask.upper.map(rms).join(" → ")}</strong>}
      {mask.lower && <em>Lower ≤ {mask.lower.map(rms).join(" → ")}</em>}
    </div>
    <small>Contact at any bin counts as inside. Either mask can trigger. Single retains the first matching FFT frame.</small>
    {panel.capture && <TimeRecord capture={panel.capture} />}
  </div>;
}
