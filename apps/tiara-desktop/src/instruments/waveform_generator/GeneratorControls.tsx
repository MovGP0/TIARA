import { Rsx } from "../Rsx";
import { Dial } from "../controls/Dial";
import { readingText } from "../controls/units";
import { Field, Orders, Pulse, harmonicLimit, type Change, type Enter } from "./GeneratorFields";
import { ModulationControls, SumControls, usesArbitrary } from "./GeneratorModulation";
import { GeneratorTiming, type TimingProps } from "./GeneratorTiming";
import {
  canSum, couplingActive, couplingCarrier, frequencyLimit,
  type GeneratorPatch, type Coupling, type Preview, type Shape, type Waveform,
} from "../generatorTypes";

export function previewSnapshot(preview?: Preview, tracked?: Preview)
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
  return { time: readingText(durationSeconds, "s"), range: readingText(low, "V") + " to " + readingText(high, "V"),
    clipped: clipped || !!tracked?.clipped, points: points(preview), tracked: tracked && points(tracked) };
}

export function GeneratorControls({ wave, channel, change, enter, rms, dbm, disabled, hasPendingEdit, timing, enabled, fire, coupling }: TimingProps & {
  wave: Waveform; channel: 1 | 2; change: Change; enter: Enter; disabled: boolean;
  rms?: number | null; dbm?: number | null; hasPendingEdit: () => boolean; coupling?: Coupling;
})
{
  const { shape, mode, loadOhms } = wave;
  const point = shape === "arbitrary" && wave.sampleRateHz != null;
  const frequencyHz = point ? wave.sampleRateHz! / wave.samples.length : wave.frequencyHz;
  const coupled = couplingActive(coupling);
  const modulated = mode === "modulation";
  const summed = !!wave.sum?.enabled;
  const maximum = shape === "harmonic" ? harmonicLimit(wave.harmonics) : frequencyLimit[shape];
  const minimum = mode === "burst" && (wave.burst?.trigger ?? "internal") === "internal" ?
    wave.burstCycles / (500 - 1e-6) : Math.min(1e-6, frequencyHz);
  const ratio = { logarithmic: true, coarse: 2, fine: 1.05, disabled };
  const rate = wave.sampleRateHz ?? wave.frequencyHz * wave.samples.length;
  const fieldKey = shape + point;
  return <Rsx view="WaveformControls" snapshot={{
    shape, mode, disabled, coupled, summed, canSum: canSum(wave), point, rate, count: wave.samples.length,
    blocked: coupled ? (Object.keys(frequencyLimit) as Shape[]).filter(shape => !couplingCarrier({ ...wave, shape })) : [],
    duration: readingText(wave.samples.length / rate, "s"), load: loadOhms !== null,
    samples: usesArbitrary(wave) ? wave.samples.join(", ") : null,
  }} send={(patch: GeneratorPatch) => change(patch.sampleRateHz != null ? { ...patch, mode: "continuous" } : patch)}
  slots={{
    sampleRate: <Field label="Sample rate" unit="Sa/s" min={1e-6} max={60e6} disabled={!point} value={point ? rate : null}
        apply={sampleRateHz => change({ sampleRateHz })} />,
    timing: <GeneratorTiming wave={wave} channel={channel} timing={timing} enabled={enabled} fire={fire}
        change={change} hasPendingEdit={hasPendingEdit} />,
    modulation: <ModulationControls wave={wave} change={change} />,
    sum: wave.sum?.enabled && <SumControls sum={wave.sum} amplitude={wave.amplitudeVpp} change={change} />,
    frequency: <Dial key={fieldKey} label="Frequency" unit="Hz" min={minimum} max={maximum} {...ratio} disabled={disabled || point}
          linked={coupling?.frequency.enabled} hasPendingEdit={hasPendingEdit}
          value={frequencyHz} onChange={frequencyHz => change({ frequencyHz })} />,
    amplitude: <Dial key={fieldKey} label="Amplitude (Vpp)" unit="V" min={0} max={20} disabled={disabled}
          linked={coupling?.amplitude.enabled} hasPendingEdit={hasPendingEdit}
          value={wave.amplitudeVpp} coarse={0.1} fine={0.001} onChange={amplitudeVpp => change({ amplitudeVpp })} />,
    offset: <Dial key={fieldKey} label="Offset" unit="V" min={-10} max={10} disabled={disabled}
        value={wave.offsetVolts} coarse={0.1} fine={0.001} onChange={offsetVolts => change({ offsetVolts })} />,
    phase: <Dial key={fieldKey} label="Phase" unit="°" min={-360} max={360} disabled={disabled || (modulated && wave.modulation?.kind === "pm")}
        linked={coupling?.phase.enabled} hasPendingEdit={hasPendingEdit}
        value={wave.phaseDegrees} coarse={15} fine={1} onChange={phaseDegrees => change({ phaseDegrees })} />,
    duty: <Dial key={fieldKey} label={shape === "ramp" ? "Symmetry" : "Duty"} unit="%" min={shape === "square" ? 0.01 : 0}
          max={shape === "square" ? 99.99 : 100} disabled={disabled}
          value={wave.dutyPercent} coarse={5} fine={0.1} onChange={dutyPercent => change({ dutyPercent })} />,
    stop: <Dial key={fieldKey} label="Stop frequency" unit="Hz" min={1e-6} max={maximum} {...ratio}
          value={wave.stopHz} onChange={stopHz => change({ stopHz })} />,
    sweepTime: <Dial key={fieldKey} label="Sweep time" unit="s" min={0.001} max={500} {...ratio}
          value={wave.sweepSeconds} onChange={sweepSeconds => change({ sweepSeconds })} />,
    high: <Field key={fieldKey} label="High level" hasPendingEdit={hasPendingEdit} unit="V" min={-20} max={20} value={wave.offsetVolts + wave.amplitudeVpp / 2}
          apply={highVolts => enter({ highVolts })} />,
    low: <Field key={fieldKey} label="Low level" hasPendingEdit={hasPendingEdit} unit="V" min={-20} max={20} value={wave.offsetVolts - wave.amplitudeVpp / 2}
          apply={lowVolts => enter({ lowVolts })} />,
    rms: <Field key={fieldKey} label="RMS voltage" hasPendingEdit={hasPendingEdit} unit="V" min={0} max={20} value={rms}
          apply={rmsVolts => enter({ rmsVolts })} />,
    dbm: <Field key={fieldKey} label="Level (dBm)" hasPendingEdit={hasPendingEdit} unit="dBm" min={-300} max={60} value={loadOhms === null ? null : dbm}
          disabled={loadOhms === null} apply={dbm => enter({ dbm })} />,
    period: <Field key={fieldKey} label="Period" hasPendingEdit={hasPendingEdit} unit="s" min={1 / maximum} max={1 / minimum} disabled={point}
        value={1 / frequencyHz} apply={periodSeconds => enter({ periodSeconds })} />,
    load: loadOhms !== null && <Field key={fieldKey} label="Load" unit="Ω" min={1} max={10000}
        value={loadOhms} apply={loadOhms => change({ loadOhms })} />,
    noise: <Field key={fieldKey} label="Noise seed" min={0} max={4294967295}
        value={wave.noiseSeed ?? channel} apply={noiseSeed => change({ noiseSeed })} />,
    pulse: <Pulse wave={wave} change={change} enter={enter} hasPendingEdit={hasPendingEdit} />,
    orders: <Orders wave={wave} change={change} />,
  }} />;
}
