import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { Field, type Change } from "./GeneratorFields";
import {
  defaultBurst, defaultSweep, internalBurstAvailable, minimumBurstPeriod,
  type Burst, type GeneratorEvent, type Sweep, type Timing, type TriggerSource, type Waveform,
} from "./generatorTypes";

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

function Readout({ label, value }: { label: string; value: string })
{
  return <div><small>{label}</small><output aria-label={label} aria-live="off">{value}</output></div>;
}

function TriggerKey({ timing, enabled, fire, channel, trigger }: TimingProps & { channel: 1 | 2; trigger: TriggerSource })
{
  const [pending, setPending] = useState(false);
  const external = trigger === "external";
  if (trigger === "internal") { return null; }
  async function press()
  {
    setPending(true);
    try
    {
      await fire(external ? { external: { channel, high: !timing?.externalHigh } } : { trigger: { channel } });
    }
    finally { setPending(false); }
  }
  return external ?
    <PanelKey pressed={!!timing?.externalHigh} disabled={pending || !enabled || !timing} onPress={press}>
      External TTL<span aria-hidden="true"> · {timing?.externalHigh ? "High" : "Low"}</span>
    </PanelKey> :
    <PanelKey disabled={pending || !enabled || timing?.state !== "waiting"} onPress={press}>Trigger</PanelKey>;
}

function TriggerFields({ wave, change }: Pick<Props, "wave" | "change">)
{
  const burst = wave.mode === "burst" ? (wave.burst ?? defaultBurst) : undefined;
  const { trigger, falling } = burst ?? wave.sweep ?? defaultSweep;
  const gated = burst?.kind === "gated";
  const internal = !burst || (burst.kind === "finite" && (trigger === "internal" || internalBurstAvailable(wave)));
  const edit = (patch: { trigger: TriggerSource } | { falling: boolean }) =>
    change(burst ? { burst: patch } : { sweep: patch });
  return <>
    <label>Trigger source<select value={trigger} disabled={gated}
      onChange={event => edit({ trigger: event.target.value as TriggerSource })}>
      <option value="internal" disabled={!internal}>Internal</option>
      <option value="manual" disabled={gated}>Manual</option>
      <option value="external">External</option>
    </select></label>
    {trigger === "external" && (gated ?
      <label>Gate polarity<select value={falling ? "low" : "high"}
        onChange={event => edit({ falling: event.target.value === "low" })}>
        <option value="high">Active high</option><option value="low">Active low</option>
      </select></label> :
      <label>Trigger edge<select value={falling ? "falling" : "rising"}
        onChange={event => edit({ falling: event.target.value === "falling" })}>
        <option value="rising">Rising</option><option value="falling">Falling</option>
      </select></label>)}
  </>;
}

function SweepFields({ wave, change, hasPendingEdit }: Pick<Props, "wave" | "change" | "hasPendingEdit">)
{
  const sweep = wave.sweep ?? defaultSweep;
  const low = Math.min(wave.frequencyHz, wave.stopHz);
  const high = Math.max(wave.frequencyHz, wave.stopHz);
  const edit = (patch: Partial<Sweep>) => change({ sweep: patch });
  const marked = sweep.markerHz !== null;
  const points = <Field label="Step points" min={2} max={1024} disabled={sweep.kind !== "step"} value={sweep.points}
    apply={points => edit({ points })} />;
  return <>
    <div className="gen-compact gen-three">
      <label>Sweep type<select value={sweep.kind} onChange={event => edit({ kind: event.target.value as Sweep["kind"] })}>
        <option value="linear">Linear</option><option value="log">Log</option><option value="step">Step</option>
      </select></label>
      <TriggerFields wave={wave} change={change} />
      {sweep.trigger !== "external" && points}
      <Field label="Start hold" unit="s" min={0} max={500} value={sweep.startHoldSeconds}
        apply={startHoldSeconds => edit({ startHoldSeconds })} />
      <Field label="Stop hold" unit="s" min={0} max={500} value={sweep.stopHoldSeconds}
        apply={stopHoldSeconds => edit({ stopHoldSeconds })} />
      <Field label="Return time" unit="s" min={0} max={500} value={sweep.returnSeconds}
        apply={returnSeconds => edit({ returnSeconds })} />
      {sweep.trigger === "external" && points}
      <Field label="Marker frequency" unit="Hz" min={low} max={high} value={sweep.markerHz ?? (low + high) / 2}
        key={String(marked)} disabled={!marked} hasPendingEdit={hasPendingEdit} apply={markerHz => edit({ markerHz })} />
      <label className="gen-suppress">
        <input type="checkbox" checked={marked} onChange={event => change({ markerEnabled: event.target.checked })} />
        Marker
      </label>
    </div>
    <small>Sweep from {readingText(wave.frequencyHz, "Hz")} to {readingText(wave.stopHz, "Hz")}.
      {sweep.kind === "step" ? " Sync falls at the closest step." :
        marked ? " Sync falls at the marker." : " Sync falls at the center frequency."}</small>
  </>;
}

function BurstFields({ wave, change, hasPendingEdit }: Pick<Props, "wave" | "change" | "hasPendingEdit">)
{
  const burst = wave.burst ?? defaultBurst;
  const noise = wave.shape === "noise";
  const finite = burst.kind === "finite";
  const internal = burst.trigger === "internal";
  const edit = (patch: Partial<Burst>) => change({ burst: patch });
  const maxCycles = internal ? Math.min(500000, Math.floor((500 - 1e-6) * wave.frequencyHz)) : 1000000;
  return <>
    <div className="gen-compact gen-three">
      <label>Burst type<select value={burst.kind} disabled={noise}
        onChange={event => edit({ kind: event.target.value as Burst["kind"] })}>
        <option value="finite" disabled={noise}>N cycles</option>
        <option value="infinite" disabled={noise}>Infinite</option><option value="gated">Gated</option>
      </select></label>
      <TriggerFields wave={wave} change={change} />
      {finite && <Field label="Burst cycles" min={1} max={maxCycles} value={wave.burstCycles}
        apply={burstCycles => change({ burstCycles })} />}
      {finite && internal && <Field label="Burst period" unit="s" min={minimumBurstPeriod(wave)} max={500}
        value={wave.burstPeriodSeconds} hasPendingEdit={hasPendingEdit} apply={burstPeriodSeconds => change({ burstPeriodSeconds })} />}
      {burst.kind !== "gated" && <Field label="Burst delay" unit="s" min={0} max={100} value={burst.delaySeconds}
        apply={delaySeconds => edit({ delaySeconds })} />}
      <label>Idle level<select value={burst.idle} onChange={event => edit({ idle: event.target.value as Burst["idle"] })}>
        <option value="center">Center</option><option value="first">First point</option><option value="top">Top</option>
        <option value="bottom">Bottom</option><option value="point">Point</option>
      </select></label>
      {burst.idle === "point" && <Field label="Idle point" min={0} max={16383}
        value={burst.idlePoint} apply={idlePoint => edit({ idlePoint })} />}
    </div>
    {burst.kind === "gated" ? <small>{noise ? "Noise stops as soon as the gate closes." :
      "When the gate closes, the current cycle finishes before idle."}</small> :
      finite && !internalBurstAvailable(wave) && <small>Internal triggering needs at most 500,000 cycles within 500 s.</small>}
  </>;
}

export function GeneratorTiming({ wave, change, hasPendingEdit, timing, enabled, fire, channel }: Props)
{
  const sweep = wave.mode === "sweep" ? (wave.sweep ?? defaultSweep) : undefined;
  const trigger = sweep?.trigger ?? wave.burst?.trigger ?? "internal";
  const state = timing?.state ?? "off";
  return <section className="gen-section gen-source gen-timing" aria-label="Generator timing">
    <div className="gen-clock">
      <strong data-state={state}>{!timing && enabled ? "Timing unavailable" : states[state]}</strong>
      {timing?.frequencyHz != null && <Readout label="Frequency now" value={readingText(timing.frequencyHz, "Hz")} />}
      <TriggerKey channel={channel} timing={timing} fire={fire} enabled={enabled} trigger={trigger} />
    </div>
    {sweep ? <>
      <SweepFields wave={wave} change={change} hasPendingEdit={hasPendingEdit} />
      <div className="gen-times">
        <Readout label="Cycle time" value={readingText(sweep.startHoldSeconds + wave.sweepSeconds + sweep.stopHoldSeconds + sweep.returnSeconds, "s")} />
        {sweep.kind === "step" && <Readout label="Step time" value={readingText(wave.sweepSeconds / sweep.points, "s")} />}
        <Readout label="Marker time" value={timing?.markerSeconds == null ? "—" : readingText(timing.markerSeconds, "s")} />
        <Readout label="Marker output" value={!timing ? "—" : timing.markerHigh ? "High" : "Low"} />
      </div>
    </> : <BurstFields wave={wave} change={change} hasPendingEdit={hasPendingEdit} />}
  </section>;
}
