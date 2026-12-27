import { useId, useState, type ReactNode } from "react";
import { quantity } from "./controls/units";
import { useUnit } from "./DeviceContext";
import { Field } from "./GeneratorFields";
import {
  defaultSweep, defaultSyncOutput, type Generator, type GeneratorSettings, type SyncOutput, type SyncPatch, type Waveform,
} from "./generatorTypes";
import "./generator-sync.css";

type Channel = 1 | 2;
const channels = [1, 2] as const;

function unavailableReason(wave: Waveform, counter: boolean)
{
  if (counter) { return "Turn the counter off to use CH2 sync. Stop keeps the counter enabled."; }
  if (wave.shape === "dc" || wave.shape === "noise") { return "DC and noise have no sync signal."; }
  if (wave.mode === "modulation") { return "External modulation uses the sync connector as an input."; }
  if (wave.mode === "burst" && wave.burst?.kind === "gated") { return "Gated burst uses the sync connector as an input."; }
  return "External triggering uses the sync connector as an input.";
}

export function sweepSyncHint(sweep = defaultSweep)
{
  if (sweep.trigger === "external") { return "External triggering uses the sync connector as an input."; }
  if (sweep.markerHz == null) { return "Sync switches halfway through the full sweep, including holds and return."; }
  return sweep.kind === "step" ? "Sync switches at the step closest to the marker." : "Sync switches at the sweep marker.";
}

function timing(wave: Waveform, output: SyncOutput)
{
  if (wave.mode === "modulation") { return "Sync follows the internal modulation rate."; }
  if (wave.mode === "sweep")
  {
    return sweepSyncHint(wave.sweep) + (output.inverted ? " Rising edge." : " Falling edge.");
  }
  if (wave.mode === "burst" && wave.burst?.kind !== "infinite") { return "Sync marks the active burst."; }
  if ((wave.shape === "square" || wave.shape === "pulse") && wave.frequencyHz > 100e3 && !output.delaySeconds)
  { return "Sync follows the carrier duty cycle."; }
  return "Sync has a 50% duty cycle.";
}

function syncState(panel: Generator | undefined, index: number, legacy: boolean)
{
  if (!panel || legacy) { return "Disconnected"; }
  if (!panel.syncAvailable?.[index]) { return "Unavailable"; }
  if (!panel.syncConnected?.[index]) { return "Disconnected"; }
  if (!panel.enabled[index]) { return "Output off"; }
  return (panel.settings.syncOutputs?.[index] ?? defaultSyncOutput).enabled ? "Driving" : "Logic low";
}

export function GeneratorSync({ panel, settings, send, leads, hasPendingEdit }: {
  panel?: Generator; settings: GeneratorSettings; leads: (channel: Channel) => ReactNode;
  send: (action: { syncPatch: SyncPatch }) => void; hasPendingEdit: () => boolean;
})
{
  const unit = useUnit();
  const legacy = !!unit && unit.part.pins.length < 10;
  const [selected, select] = useState<Channel>();
  const region = useId();

  function controls(channel: Channel)
  {
    const index = channel - 1;
    const label = "CH" + channel + " sync";
    const output = settings.syncOutputs?.[index] ?? defaultSyncOutput;
    const edit = (patch: Partial<SyncOutput>) => send({ syncPatch: { channel, patch } });
    // The device owns eligibility, including the shared counter connector.
    const available = !legacy && !!panel?.syncAvailable?.[index];
    const delay = available && !!panel?.syncDelayAllowed?.[index];
    const counter = channel === 2 && !!panel?.counter && panel.counter.state !== "off";
    const wave = (panel?.settings ?? settings).channels[index];
    const period = wave.shape === "arbitrary" && wave.sampleRateHz != null ?
      wave.samples.length / wave.sampleRateHz : 1 / wave.frequencyHz;
    const status = syncState(panel, index, legacy);
    return <div key={channel} className="gen-sync-body">
      {legacy ? <small>This generator has no sync terminals. Place a new generator for SY1 and SY2.</small> :
        <div className="gen-two">{leads(channel)}</div>}
      <fieldset className="gen-sync-fields gen-compact" disabled={!available}>
        <label><input type="checkbox" checked={output.enabled}
          onChange={event => edit({ enabled: event.target.checked })} />Enable {label}</label>
        <label>{label} polarity<select value={output.inverted ? "invert" : "normal"}
          onChange={event => edit({ inverted: event.target.value === "invert" })}>
          <option value="normal">Normal</option><option value="invert">Invert</option>
        </select></label>
        <Field key={delay ? period : "disabled"} label={label + " delay"} value={output.delaySeconds}
          unit="s" min={0} max={period} disabled={!delay} apply={delaySeconds => edit({ delaySeconds })} hasPendingEdit={hasPendingEdit} />
      </fieldset>
      {!legacy && panel && <small>
        {status === "Disconnected" && "Connect both SY" + channel + " terminals to distinct nodes. "}
        {status === "Output off" && "Turn on Output " + channel + " to drive this pair. "}
        {available ? <>
          {output.enabled ? timing(wave, output) : "Disabled sync holds the line low when the output is on."}
          {delay ? " Maximum delay " + quantity(period, "s", 8) + "." : " Delay requires Continuous mode."}
        </> : unavailableReason(wave, counter)}
      </small>}
    </div>;
  }

  return <section className="gen-sync" aria-label="Sync outputs">
    <div className="gen-sync-head">
      {channels.map(channel =>
      {
        const label = "CH" + channel + " sync";
        const state = syncState(panel, channel - 1, legacy);
        const open = selected === channel;
        return <div key={channel}>
          <button type="button" className="vi-key" data-channel={channel === 1 ? "ch1" : "ch2"}
            aria-expanded={open} aria-controls={region} aria-describedby={region + channel}
            onClick={() => select(open ? undefined : channel)}>
            <span aria-hidden="true">{open ? "▾" : "▸"}</span> {label}
          </button>
          <output id={region + channel} aria-label={label + " state"} data-active={state === "Driving"}>{state}</output>
        </div>;
      })}
    </div>
    <div id={region} hidden={!selected}>{selected && controls(selected)}</div>
  </section>;
}
