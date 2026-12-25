import { useState } from "react";
import { fit, palette, sources, type Curve, type Result, type ScopeView } from "./scopeView";
import { PanelKey } from "./controls/PanelControls";

import { binary, logic, operations, type Operation } from "./scopeOperations";
import { filters, windows, type WindowName } from "./scopeSpectrum";

export interface ViewProps
{
  view: ScopeView;
  edit: (changes: Partial<ScopeView>) => void;
}

export function Numeric({ label, value, change, min, max, step = "any" }: {
  label: string; value: number; change: (n: number) => void; min?: number; max?: number; step?: number | string;
})
{
  return <label>{label}<input type="number" key={value} defaultValue={value} step={step} min={min} max={max} required
    onKeyDown={event => {
      if (event.key === "Enter") { event.currentTarget.blur(); }
      if (event.key === "Escape") { event.currentTarget.value = String(value); event.stopPropagation(); }
    }}
    onBlur={({ currentTarget: field }) => {
      if (field.checkValidity()) { change(field.valueAsNumber); }
      else { field.value = String(value); }
    }} /></label>;
}

export function ScopeMath({ view, edit, results }: ViewProps & { results: Result[] })
{
  const [index, select] = useState(0);
  const curve = view.math[index], result = results[index];
  const change = (patch: Partial<Curve>) => edit({
    math: view.math.map((prior, i) => i === index ? { ...prior, ...patch } : prior),
  });
  const sourceOptions = <>
    {sources.slice(0, 8 + index).map((text, i) => <option key={i} value={i}>{text}</option>)}
    {view.references.map((r,i) => <option key={i+12} value={i+12} disabled={!r}>
      Ref{i + 1}{r && " · " + r.label}
    </option>)}
  </>;
  const op = curve.operation;
  const two = binary.some(item => item === op);
  return <>
    <div className="scope-row">{view.math.map((item, i) =>
      <PanelKey key={i} pressed={index === i} onPress={() => select(i)}>
        <span style={{ color: palette[i] }}>{item.enabled ? "● " : ""}M{i + 1}</span>
      </PanelKey>)}</div>
    <div className="scope-pair">
      <PanelKey pressed={curve.enabled} onPress={() => change({ enabled: !curve.enabled })}>Math{index + 1}</PanelKey>
      <PanelKey pressed={curve.invert} onPress={() => change({ invert: !curve.invert })}>Invert</PanelKey>
    </div>
    <label>Trace label<input type="text" maxLength={32} value={curve.label}
      onChange={event => change({ label: event.target.value })} /></label>
    <label>Operation<select value={op} onChange={event => change({ operation: event.target.value as Operation })}>
      {operations.map(item => <option key={item}>{item}</option>)}
    </select></label>
    <label>Input A<select value={curve.source} onChange={event => change({ source: Number(event.target.value) })}>
      {sourceOptions}
    </select></label>
    {two && <label>Input B<select value={curve.other} onChange={event => change({ other: Number(event.target.value) })}>
      {sourceOptions}
    </select></label>}
    {logic.some(item => item === op) && <>
      <div className="scope-pair">
        <Numeric label="Threshold A" value={curve.thresholdA} change={thresholdA => change({ thresholdA })} />
        {two && <Numeric label="Threshold B" value={curve.thresholdB} change={thresholdB => change({ thresholdB })} />}
      </div>
      <small>High only above the threshold.</small>
    </>}
    {op === "AX + B" && <div className="scope-pair">
      <Numeric label="Gain A" value={curve.a} change={a => change({ a })} />
      <Numeric label="Bias B" value={curve.b} change={b => change({ b })} />
    </div>}
    {op === "Integral" && <>
      <Numeric label="Integral offset" value={curve.integralOffset} change={integralOffset => change({ integralOffset })} />
      <small>Trapezoid sum, restarted at each gap.</small>
    </>}
    {op === "Derivative" && <>
      <Numeric label="Smoothing radius (samples)" min={1} step={1} value={curve.smoothing} change={smoothing => change({ smoothing })} />
      <small>Centered difference, clipped to one side at the endpoints.</small>
    </>}
    {filters.some(item => item === op) && <>
      <div className="scope-pair">
        <Numeric label="Cutoff (Hz)" min={0} value={curve.low} change={low => change({ low })} />
        {op.startsWith("Band") && <Numeric label="Upper (Hz)" min={0} value={curve.high} change={high => change({ high })} />}
      </div>
      <small>Ideal zero-phase spectral mask. The record repeats at its boundaries.</small>
    </>}
    {op === "FFT" ? <>
      <label>FFT window<select value={curve.window} onChange={e => change({ window: e.target.value as WindowName })}>
        {windows.map(name => <option key={name}>{name}</option>)}
      </select></label>
      <div className="scope-pair">
        <Numeric label="Start (Hz)" min={0} value={curve.start} change={start => change({ start })} />
        <Numeric label="Stop (Hz, 0 auto)" min={0} value={curve.stop} change={stop => change({ stop })} />
      </div>
      <PanelKey pressed={curve.log} onPress={() => change({ log: !curve.log })}>Log amplitude</PanelKey>
      <div className="scope-pair">
        <Numeric label="Peak count (0 off)" value={curve.peaks.count} min={0} max={50} step={1}
          change={count => change({ peaks: { ...curve.peaks, count } })} />
        <label>Rank by<select value={curve.peaks.order} onChange={e =>
          change({ peaks: { ...curve.peaks, order: e.target.value === "frequency" ? "frequency" : "amplitude" } })}>
          <option value="amplitude">Amplitude</option><option value="frequency">Frequency</option>
        </select></label>
        <Numeric label={"Threshold (" + result.unit + ")"} value={curve.peaks.threshold} min={0}
          change={threshold => change({ peaks: { ...curve.peaks, threshold } })} />
        <Numeric label={"Excursion (" + result.unit + ")"} value={curve.peaks.excursion} min={0}
          change={excursion => change({ peaks: { ...curve.peaks, excursion } })} />
      </div>
      <small>Single-sided peak amplitude corrected by the sum of window weights. dB relative to one input unit.</small>
    </> : <>
    <div className="scope-pair" key={index}>
      <Numeric label={(result.unit || "Units") + "/div"} value={curve.scale} min={Number.MIN_VALUE} change={scale => change({ scale })} />
      <Numeric label="Math offset" value={curve.offset} change={offset => change({ offset })} />
    </div>
    <PanelKey disabled={!result.values} onPress={() => change(fit(result.values!))}>Fit trace</PanelKey>
    </>}
    {result.error && <small role="status">{result.error}</small>}
  </>;
}

export function XYControls({ view: { xy }, edit }: ViewProps)
{
  return <>
    <PanelKey pressed={xy.enabled} onPress={() => edit({ xy: { ...xy, enabled: !xy.enabled } })}>X/Y mode</PanelKey>
    {(["x", "y", "z"] as const).map(axis => <label key={axis}>
      {axis === "z" ? "Z blanking" : axis.toUpperCase() + " source"}
      <select value={xy[axis]} onChange={e => edit({ xy: { ...xy, [axis]: Number(e.target.value) } })}>
        {axis === "z" && <option value={-1}>None</option>}
        {sources.slice(0, 4).map((text, i) => <option key={i} value={i}>{text}</option>)}
      </select>
    </label>)}
    <small>Each axis uses its channel scale and offset. A Z source shows points only above 0 V.</small>
  </>;
}
