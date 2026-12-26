import { useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { Field, Orders, Pulse, harmonicLimit, type Change, type Enter } from "./GeneratorFields";
import { ModulationControls, SumControls, usesArbitrary } from "./GeneratorModulation";
import { GeneratorTiming, type TimingProps } from "./GeneratorTiming";
import {
  canSum, couplingActive, couplingCarrier, frequencyLimit,
  type Coupling, type Preview, type Shape, type Waveform,
} from "./generatorTypes";

const shapes: Record<Shape, string> = {
  sine: "Sine", square: "Square", pulse: "Pulse", ramp: "Ramp",
  arbitrary: "Arbitrary", noise: "Noise", harmonic: "Harmonic", dc: "DC",
};

export function GeneratorDisplay({ preview, selected, tracked }: { preview?: Preview; selected: number; tracked?: Preview })
{
  if (!preview) { return null; }
  const { volts, durationSeconds, clipped } = preview;
  const high = Math.max(...volts, ...(tracked?.volts ?? []));
  const low = Math.min(...volts, ...(tracked?.volts ?? []));
  const extent = Math.max(Math.abs(high), Math.abs(low)) || 1;
  function points({ volts, durationSeconds, timesSeconds }: Preview)
  {
    const x = (i: number) => timesSeconds?.length === volts.length && durationSeconds > 0 ?
      timesSeconds[i] / durationSeconds : i / Math.max(1, volts.length - 1);
    return volts.map((v, i) => (400 * x(i)).toFixed(2) + "," + (56 - v / extent * 49).toFixed(2)).join(" ");
  }
  return <div className="gen-preview">
    <div><small>Preview · {readingText(durationSeconds, "s")}</small>
      {(clipped || tracked?.clipped) && <strong role="status">Clipped</strong>}
      <span>{readingText(low, "V")} to {readingText(high, "V")}</span>
    </div>
    <svg viewBox="0 0 400 112" preserveAspectRatio="none" role="img" aria-label={"CH" + (selected + 1) + " waveform preview"}>
      <path d="M0 56h400M200 0v112" stroke="#718491" />
      <polyline className="vi-trace" data-channel={selected ? "ch2" : "ch1"} fill="none" points={points(preview)} />
      {tracked && <polyline className="vi-trace" data-channel="ch2" fill="none" strokeDasharray="5 5" points={points(tracked)} />}
    </svg>
  </div>;
}

function Samples({ wave, change }: { wave: Waveform; change: Change })
{
  const [draft, setDraft] = useState<string>();
  const limit = wave.shape === "arbitrary" && wave.sampleRateHz == null ? 8192 : 16384;
  const text = draft ?? wave.samples.join(", ");
  const samples = draft === undefined ? wave.samples : text.trim().split(/\s*,\s*|\s+/).map(item => item ? Number(item) : NaN);
  const valid = samples.length >= 8 && samples.length <= limit &&
    samples.every(value => Number.isFinite(value) && Math.abs(value) <= 1);
  return <div className="gen-samples">
    <label>Arbitrary samples<textarea rows={2} value={text} spellCheck={false} aria-invalid={!valid}
      onChange={event => setDraft(event.target.value)} /></label>
    <div className="gen-row">
      <small role={valid ? undefined : "alert"}>{samples.length} points · Enter 8–{limit} values from −1 to 1 separated by spaces or commas.</small>
      <PanelKey disabled={!valid || draft === undefined} onPress={() => { change({ samples }); setDraft(undefined); }}>
        Apply samples
      </PanelKey>
    </div>
  </div>;
}

function PointClock({ wave, change, coupled }: { wave: Waveform; change: Change; coupled: boolean })
{
  const point = wave.sampleRateHz != null;
  const rate = wave.sampleRateHz ?? wave.frequencyHz * wave.samples.length;
  return <div className="gen-section">
    <div className="gen-compact gen-two">
      <label>Arbitrary timing<select disabled={coupled} value={point ? "sampleRate" : "frequency"} onChange={event =>
        change(event.target.value === "frequency" ? { sampleRateHz: null } :
          { sampleRateHz: Math.min(rate, 60e6), mode: "continuous" })}>
        <option value="frequency" disabled={wave.samples.length > 8192}>Frequency</option>
        <option value="sampleRate" disabled={coupled}>Sample rate</option>
      </select></label>
      <Field label="Sample rate" unit="Sa/s" min={1e-6} max={60e6} disabled={!point} value={point ? rate : null}
        apply={sampleRateHz => change({ sampleRateHz })} />
    </div>
    <small>{point ? "Hold each sample · " + readingText(wave.samples.length / rate, "s") + " per cycle" :
      "Interpolate between samples over one period."}
      {wave.samples.length > 8192 && " Apply 8192 or fewer points to return to frequency timing."}</small>
  </div>;
}

export function GeneratorControls({ wave, channel, change, enter, rms, dbm, disabled, hasPendingEdit, timing, enabled, fire, coupling }: TimingProps & {
  wave: Waveform; channel: 1 | 2; change: Change; enter: Enter; disabled: boolean;
  rms?: number | null; dbm?: number | null; hasPendingEdit: () => boolean; coupling?: Coupling;
})
{
  const { shape, mode, loadOhms } = wave;
  const dc = shape === "dc";
  const noise = shape === "noise";
  const point = shape === "arbitrary" && wave.sampleRateHz != null;
  const frequencyHz = point ? wave.sampleRateHz! / wave.samples.length : wave.frequencyHz;
  const periodic = !dc && !noise;
  const coupled = couplingActive(coupling);
  const only = coupled || !periodic || shape === "harmonic" || point;
  const modulated = mode === "modulation";
  const summed = !!wave.sum?.enabled;
  const maximum = shape === "harmonic" ? harmonicLimit(wave.harmonics) : frequencyLimit[shape];
  const minimum = mode === "burst" && (wave.burst?.trigger ?? "internal") === "internal" ?
    wave.burstCycles / (500 - 1e-6) : Math.min(1e-6, frequencyHz);
  const ratio = { logarithmic: true, coarse: 2, fine: 1.05, disabled };
  return <fieldset disabled={disabled}>
    <div className="gen-row gen-shapes">
      {(Object.keys(shapes) as Shape[]).map(key =>
        <PanelKey key={key} pressed={shape === key} disabled={coupled && !couplingCarrier({ ...wave, shape: key })}
          onPress={() => change({ shape: key })}>{shapes[key]}</PanelKey>)}
    </div>
    <div className="gen-row gen-modes">
      <PanelKey pressed={mode === "continuous"} onPress={() => change({ mode: "continuous" })}>Continuous</PanelKey>
      <PanelKey pressed={mode === "sweep"} disabled={only || shape === "pulse"}
        onPress={() => change({ mode: "sweep" })}>Sweep</PanelKey>
      <PanelKey pressed={mode === "burst"} disabled={only && !noise}
        onPress={() => change({ mode: "burst" })}>Burst</PanelKey>
      <PanelKey pressed={modulated} disabled={only}
        onPress={() => change({ mode: "modulation" })}>Modulation</PanelKey>
      <PanelKey pressed={summed} disabled={!canSum(wave)}
        onPress={() => change({ sum: { enabled: !summed } })}>Sum</PanelKey>
    </div>
    {(mode === "sweep" || mode === "burst") &&
      <GeneratorTiming wave={wave} channel={channel} timing={timing} enabled={enabled} fire={fire}
        change={change} hasPendingEdit={hasPendingEdit} />}
    {modulated && <ModulationControls wave={wave} change={change} />}
    {wave.sum?.enabled && <SumControls sum={wave.sum} amplitude={wave.amplitudeVpp} change={change} />}
    {shape === "arbitrary" && <PointClock wave={wave} change={change} coupled={coupled} />}
    <div className="gen-fields" key={shape + point}>
      {periodic &&
        <Dial label="Frequency" unit="Hz" min={minimum} max={maximum} {...ratio} disabled={disabled || point}
          linked={coupling?.frequency.enabled} hasPendingEdit={hasPendingEdit}
          value={frequencyHz} onChange={frequencyHz => change({ frequencyHz })} />}
      {!dc &&
        <Dial label="Amplitude (Vpp)" unit="V" min={0} max={20} disabled={disabled}
          linked={coupling?.amplitude.enabled} hasPendingEdit={hasPendingEdit}
          value={wave.amplitudeVpp} coarse={0.1} fine={0.001} onChange={amplitudeVpp => change({ amplitudeVpp })} />}
      <Dial label="Offset" unit="V" min={-10} max={10} disabled={disabled}
        value={wave.offsetVolts} coarse={0.1} fine={0.001} onChange={offsetVolts => change({ offsetVolts })} />
      {periodic && <Dial label="Phase" unit="°" min={-360} max={360} disabled={disabled || (modulated && wave.modulation?.kind === "pm")}
        linked={coupling?.phase.enabled} hasPendingEdit={hasPendingEdit}
        value={wave.phaseDegrees} coarse={15} fine={1} onChange={phaseDegrees => change({ phaseDegrees })} />}
      {(shape === "square" || shape === "ramp") &&
        <Dial label={shape === "ramp" ? "Symmetry" : "Duty"} unit="%" min={shape === "square" ? 0.01 : 0}
          max={shape === "square" ? 99.99 : 100} disabled={disabled}
          value={wave.dutyPercent} coarse={5} fine={0.1} onChange={dutyPercent => change({ dutyPercent })} />}
      {shape === "ramp" && <PanelKey onPress={() => change({ dutyPercent: 50 })}>Triangle · 50%</PanelKey>}
      {mode === "sweep" && <>
        <Dial label="Stop frequency" unit="Hz" min={1e-6} max={maximum} {...ratio}
          value={wave.stopHz} onChange={stopHz => change({ stopHz })} />
        <Dial label="Sweep time" unit="s" min={0.001} max={500} {...ratio}
          value={wave.sweepSeconds} onChange={sweepSeconds => change({ sweepSeconds })} />
      </>}
    </div>
    <div className="gen-compact gen-four" key={"levels-" + shape + point}>
      {!dc && <>
        <Field label="High level" hasPendingEdit={hasPendingEdit} unit="V" min={-20} max={20} value={wave.offsetVolts + wave.amplitudeVpp / 2}
          apply={highVolts => enter({ highVolts })} />
        <Field label="Low level" hasPendingEdit={hasPendingEdit} unit="V" min={-20} max={20} value={wave.offsetVolts - wave.amplitudeVpp / 2}
          apply={lowVolts => enter({ lowVolts })} />
      </>}
      {periodic && <>
        <Field label="RMS voltage" hasPendingEdit={hasPendingEdit} unit="V" min={0} max={20} value={rms}
          apply={rmsVolts => enter({ rmsVolts })} />
        <Field label="Level (dBm)" hasPendingEdit={hasPendingEdit} unit="dBm" min={-300} max={60} value={loadOhms === null ? null : dbm}
          disabled={loadOhms === null} apply={dbm => enter({ dbm })} />
      </>}
      {periodic && <Field label="Period" hasPendingEdit={hasPendingEdit} unit="s" min={1 / maximum} max={1 / minimum} disabled={point}
        value={1 / frequencyHz} apply={periodSeconds => enter({ periodSeconds })} />}
      <label>Output load<select value={loadOhms === null ? "high" : "finite"}
        onChange={event => change({ loadOhms: event.target.value === "high" ? null : 50 })}>
        <option value="high">High Z</option><option value="finite">Resistive</option>
      </select></label>
      {loadOhms !== null && <Field label="Load" unit="Ω" min={1} max={10000}
        value={loadOhms} apply={loadOhms => change({ loadOhms })} />}
      {noise && <Field label="Noise seed" min={0} max={4294967295}
        value={wave.noiseSeed ?? channel} apply={noiseSeed => change({ noiseSeed })} />}
      {periodic && <small className="gen-note">{modulated || summed ? "Carrier RMS and dBm only." :
        loadOhms === null ? "dBm needs a resistive load." : "AC RMS at set load."}</small>}
    </div>
    {noise && <small>Repeatable noise at 50 MSa/s · The Vpp range is centered on the offset.</small>}
    {shape === "pulse" && <Pulse wave={wave} change={change} enter={enter} hasPendingEdit={hasPendingEdit} />}
    {shape === "harmonic" && <Orders wave={wave} change={change} />}
    {usesArbitrary(wave) && <Samples wave={wave} change={change} />}
  </fieldset>;
}
