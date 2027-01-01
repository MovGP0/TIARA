import { Rsx } from "../Rsx";
import { useId, useState } from "react";
import {
  defaultSweep, defaultBurst, defaultModulation, fmLimit, pwmLimit, canSum, couplingActive, couplingCarrier, frequencyLimit,
  type GeneratorEvent, type Timing, type Sum, type GeneratorPatch, type Coupling, type GeneratorEntry, type Shape, type Waveform,
} from "../generatorTypes";

type Change = (patch: GeneratorPatch) => void;
type Enter = (value: GeneratorEntry) => void;

export function GeneratorControls({ wave, channel, change, enter, rms, dbm, disabled, hasPendingEdit, timing, enabled, fire, coupling }: {
  timing?: Timing; enabled: boolean; fire: (event: GeneratorEvent) => Promise<void>;
  wave: Waveform; channel: 1 | 2; change: Change; enter: Enter; disabled: boolean;
  rms?: number | null; dbm?: number | null; hasPendingEdit: () => boolean; coupling?: Coupling;
})
{
  const { shape, mode, loadOhms } = wave;
  const point = shape === "arbitrary" && wave.sampleRateHz != null;
  const frequencyHz = point ? wave.sampleRateHz! / wave.samples.length : wave.frequencyHz;
  const coupled = couplingActive(coupling);
  const modulated = mode === "modulation";
  const sum = wave.sum?.enabled ? wave.sum : undefined;
  const maximum = frequencyLimit[shape];
  const minimum = mode === "burst" && (wave.burst?.trigger ?? "internal") === "internal" ?
    wave.burstCycles / (500 - 1e-6) : Math.min(1e-6, frequencyHz);
  const rate = wave.sampleRateHz ?? wave.frequencyHz * wave.samples.length;
  const fieldKey = shape + point;
  const id = useId();
  const [pending, setPending] = useState(false);
  type TimingCommand = { change: GeneratorPatch } | { reapply: GeneratorPatch } | { fire: GeneratorEvent };
  type ControlsCommand = GeneratorPatch | { adjust: GeneratorPatch } | { repeat: GeneratorPatch }
    | { enter: GeneratorEntry } | { reapply: GeneratorEntry } | { timing: TimingCommand } | { sumEdit: Partial<Sum> };
  async function dispatch(command: ControlsCommand) {
    if ("timing" in command) {
      const action = command.timing;
      if ("change" in action) { return change(action.change); }
      if ("reapply" in action) {
        if (hasPendingEdit()) { change(action.reapply); }
        return;
      }
      setPending(true);
      try { await fire(action.fire); }
      finally { setPending(false); }
      return;
    }
    if ("sumEdit" in command) { return change({ sum: command.sumEdit }); }
    if ("adjust" in command) { return change(command.adjust); }
    if ("repeat" in command) {
      if (hasPendingEdit()) { change(command.repeat); }
      return;
    }
    if ("enter" in command) { return enter(command.enter); }
    if ("reapply" in command) {
      if (hasPendingEdit()) { enter(command.reapply); }
      return;
    }
    change(command.sampleRateHz != null ? { ...command, mode: "continuous" } : command);
  }
  return <Rsx view="WaveformControls" snapshot={{
    shape, mode, disabled, coupled, canSum: canSum(wave), point, rate, count: wave.samples.length,
    blocked: coupled ? (Object.keys(frequencyLimit) as Shape[]).filter(shape => !couplingCarrier({ ...wave, shape })) : [],
    id: id + fieldKey, minimum, maximum, frequencyHz, load: loadOhms, rms, dbm,
    offsetVolts: wave.offsetVolts, amplitudeVpp: wave.amplitudeVpp, dutyPercent: wave.dutyPercent,
    riseSeconds: wave.riseSeconds, fallSeconds: wave.fallSeconds, noiseSeed: wave.noiseSeed ?? channel,
    phaseDegrees: wave.phaseDegrees, stopHz: wave.stopHz, sweepSeconds: wave.sweepSeconds, harmonics: wave.harmonics,
    frequencyLinked: coupling?.frequency.enabled,
    amplitudeLinked: coupling?.amplitude.enabled, phaseLinked: coupling?.phase.enabled,
    samples: wave.samples,
    timing: mode === "sweep" || mode === "burst" ? {
      id, channel, enabled, pending, timing, sweep: wave.sweep ?? defaultSweep, burst: wave.burst ?? defaultBurst,
      wave: { mode, shape, frequencyHz, stopHz: wave.stopHz, sweepSeconds: wave.sweepSeconds,
        burstCycles: wave.burstCycles, burstPeriodSeconds: wave.burstPeriodSeconds },
    } : null,
    modulation: modulated ? {
      id, ...(wave.modulation ?? defaultModulation), pulse: shape === "pulse", sine: shape === "sine",
      amplitudeVpp: wave.amplitudeVpp, frequencyHz, phaseDegrees: wave.phaseDegrees,
      maximum, fmLimit: fmLimit(wave), pwmLimit: pwmLimit(wave),
    } : null,
    sum: sum && { id: id + sum.source, ...sum, amplitude: wave.amplitudeVpp, maximum: frequencyLimit[sum.source] },
  }} send={dispatch} />;
}
