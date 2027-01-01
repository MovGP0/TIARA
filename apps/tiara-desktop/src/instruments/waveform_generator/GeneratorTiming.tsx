import { useState } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { Field, type Change } from "./GeneratorFields";
import { sweepSyncHint } from "./GeneratorSync";
import {
  defaultBurst, defaultSweep, internalBurstAvailable, minimumBurstPeriod,
  type Burst, type GeneratorEvent, type Sweep, type Timing, type TriggerSource, type Waveform,
} from "../generatorTypes";

export interface TimingProps
{
  enabled: boolean;
  timing?: Timing;
  fire: (event: GeneratorEvent) => Promise<void>;
}
interface Props extends TimingProps
{
  wave: Waveform;
  channel: 1 | 2;
  change: Change;
  hasPendingEdit: () => boolean;
}

const states: Record<Timing["state"], string> = {
  off: "Off", waiting: "Waiting", delay: "Delay", running: "Running", finishing: "Finishing",
};

type TimingCommand = { type: "fire" } | { type: "trigger"; value: TriggerSource }
  | { type: "edge"; value: "rising" | "falling" } | { type: "gate"; value: "high" | "low" }
  | { type: "sweep"; value: Sweep["kind"] } | { type: "mark"; value: boolean }
  | { type: "burst"; value: Burst["kind"] } | { type: "idle"; value: Burst["idle"] };

export function GeneratorTiming({ wave, change, hasPendingEdit, timing, enabled, fire, channel }: Props) {
  const [pending, setPending] = useState(false);
  const state = timing?.state ?? "off";
  const sweep = wave.sweep ?? defaultSweep;
  const burst = wave.burst ?? defaultBurst;
  const sweeping = wave.mode === "sweep";
  const { trigger, falling } = sweeping ? sweep : burst;
  const available = internalBurstAvailable(wave);
  const internal = sweeping || (burst.kind === "finite" && (trigger === "internal" || available));
  const maxCycles = trigger === "internal" ? Math.min(500000, Math.floor((500 - 1e-6) * wave.frequencyHz)) : 1000000;
  const low = Math.min(wave.frequencyHz, wave.stopHz);
  const high = Math.max(wave.frequencyHz, wave.stopHz);
  const marked = sweep.markerHz !== null;
  const edit = (patch: { trigger: TriggerSource } | { falling: boolean }) =>
    change(sweeping ? { sweep: patch } : { burst: patch });
  const editSweep = (patch: Partial<Sweep>) => change({ sweep: patch });
  const editBurst = (patch: Partial<Burst>) => change({ burst: patch });
  async function dispatch(command: TimingCommand) {
    switch (command.type) {
      case "trigger": return edit({ trigger: command.value });
      case "edge": return edit({ falling: command.value === "falling" });
      case "gate": return edit({ falling: command.value === "low" });
      case "sweep": return editSweep({ kind: command.value });
      case "mark": return change({ markerEnabled: command.value });
      case "burst": return editBurst({ kind: command.value });
      case "idle": return editBurst({ idle: command.value });
      case "fire":
        setPending(true);
        try {
          await fire(trigger === "external" ? { external: { channel, high: !timing?.externalHigh } } : { trigger: { channel } });
        } finally { setPending(false); }
    }
  }
  return <Rsx view="WaveformTiming" send={dispatch} snapshot={{
    state, label: !timing && enabled ? "Timing unavailable" : states[state],
    frequency: timing?.frequencyHz == null ? null : readingText(timing.frequencyHz, "Hz"),
    high: !!timing?.externalHigh, blocked: pending || !enabled || !timing, trigger, internal, falling,
    burst: sweeping ? null : { kind: burst.kind, idle: burst.idle, available, noise: wave.shape === "noise" },
    sweep: sweeping ? { kind: sweep.kind, marked, start: readingText(wave.frequencyHz, "Hz"),
      stop: readingText(wave.stopHz, "Hz"), hint: sweepSyncHint(sweep), times: [
        ["Cycle time", readingText(sweep.startHoldSeconds + wave.sweepSeconds + sweep.stopHoldSeconds + sweep.returnSeconds, "s")],
        ...(sweep.kind === "step" ? [["Step time", readingText(wave.sweepSeconds / sweep.points, "s")]] : []),
        ["Marker time", timing?.markerSeconds == null ? "—" : readingText(timing.markerSeconds, "s")],
        ["Marker output", !timing ? "—" : timing.markerHigh ? "High" : "Low"],
      ] } : null,
  }} slots={{
    points: <Field label="Step points" min={2} max={1024} disabled={sweep.kind !== "step"} value={sweep.points}
    apply={points => editSweep({ points })} />,
    start: <Field label="Start hold" unit="s" min={0} max={500} value={sweep.startHoldSeconds}
        apply={startHoldSeconds => editSweep({ startHoldSeconds })} />,
    stop: <Field label="Stop hold" unit="s" min={0} max={500} value={sweep.stopHoldSeconds}
        apply={stopHoldSeconds => editSweep({ stopHoldSeconds })} />,
    return: <Field label="Return time" unit="s" min={0} max={500} value={sweep.returnSeconds}
        apply={returnSeconds => editSweep({ returnSeconds })} />,
    marker: <Field label="Marker frequency" unit="Hz" min={low} max={high} value={sweep.markerHz ?? (low + high) / 2}
        key={String(marked)} disabled={!marked} hasPendingEdit={hasPendingEdit} apply={markerHz => editSweep({ markerHz })} />,
    cycles: <Field label="Burst cycles" min={1} max={maxCycles} value={wave.burstCycles}
        apply={burstCycles => change({ burstCycles })} />,
    period: <Field label="Burst period" unit="s" min={minimumBurstPeriod(wave)} max={500}
        value={wave.burstPeriodSeconds} hasPendingEdit={hasPendingEdit} apply={burstPeriodSeconds => change({ burstPeriodSeconds })} />,
    delay: <Field label="Burst delay" unit="s" min={0} max={100} value={burst.delaySeconds}
        apply={delaySeconds => editBurst({ delaySeconds })} />,
    idle: <Field label="Idle point" min={0} max={16383}
        value={burst.idlePoint} apply={idlePoint => editBurst({ idlePoint })} />,
  }} />;
}
