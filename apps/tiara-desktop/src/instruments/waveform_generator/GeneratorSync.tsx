import { Rsx } from "../Rsx";
import { useId, useState, type ReactNode } from "react";
import { useUnit } from "../DeviceContext";
import {
  defaultSweep, defaultSyncOutput, type Generator, type GeneratorSettings, type SyncOutput, type SyncPatch,
} from "../generatorTypes";
import "./generator-sync.css";

type Channel = 1 | 2;
type SyncCommand = { select: Channel } | { patch: Partial<SyncOutput> } | { reapply: Partial<SyncOutput> };

export function GeneratorSync({ panel, settings, send, leads, hasPendingEdit }: {
  panel?: Generator; settings: GeneratorSettings; leads: (channel: Channel) => ReactNode;
  send: (action: { syncPatch: SyncPatch }) => void; hasPendingEdit: () => boolean;
})
{
  const unit = useUnit();
  const legacy = !!unit && unit.part.pins.length < 10;
  const [selected, select] = useState<Channel>();
  const region = useId();

  const channel = selected ?? 1;
  const index = channel - 1;
  const output = settings.syncOutputs?.[index] ?? defaultSyncOutput;
  const { mode, shape, frequencyHz, samples, sampleRateHz, sweep, burst } = (panel?.settings ?? settings).channels[index];
  function dispatch(command: SyncCommand) {
    if ("select" in command) { return select(command.select === selected ? undefined : command.select); }
    if ("reapply" in command && !hasPendingEdit()) { return; }
    send({ syncPatch: { channel, patch: "patch" in command ? command.patch : command.reapply } });
  }
  return <Rsx view="WaveformSync" send={dispatch} snapshot={{
    region, selected, legacy, output,
    panel: panel && { enabled: panel.enabled, outputs: panel.settings.syncOutputs, counter: panel.counter?.state,
      syncConnected: panel.syncConnected, syncAvailable: panel.syncAvailable, syncDelayAllowed: panel.syncDelayAllowed },
    wave: { mode, shape, frequencyHz, sampleRateHz, samples: samples.length, sweep: sweep ?? defaultSweep, burst: burst?.kind },
  }} slots={{ leads: selected && leads(selected) }} />;
}
