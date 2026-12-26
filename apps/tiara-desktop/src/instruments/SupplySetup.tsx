import { SupplyDelay } from "./SupplyDelay";
import { SupplyMonitor } from "./SupplyMonitor";
import { SupplyRecorder } from "./SupplyRecorder";
import { SupplyTrigger, type DigitalLeads } from "./SupplyTrigger";
import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { SupplyControls } from "./PowerControls";
import { SupplyTimer } from "./SupplyTimer";
import { tickReading } from "./powerClock";
import { follows, type Power, type PowerControl, type SupplySettings, type Tracking } from "./powerTypes";
import "./supply.css";

function Track({ settings, selected, disabled, update }: {
  settings: SupplySettings; selected: number; disabled: boolean; update: (next: SupplySettings) => void;
})
{
  const tracking: Tracking = settings.tracking ?? { mode: "independent", channels: [false, false], output: false };
  const { mode, channels, output } = tracking;
  function set(next: Tracking)
  {
    const source = next.channels[0] === next.channels[1] ? selected : Number(next.channels[1]);
    const volts = settings.channels[source].volts;
    update({ ...settings, tracking: next, channels: settings.channels.map((c, i) =>
      i === 2 || !next.channels.some(Boolean) ? c : { ...c, volts }) });
  }
  function toggle(i: number)
  {
    const pair: [boolean, boolean] = [...channels];
    pair[i] = !pair[i];
    if (mode === "synchronous") { pair[1 - i] = pair[i]; }
    set({ ...tracking, channels: pair });
  }
  const link = channels.every(Boolean) ? "CH1 ↔ CH2" : channels[0] ? "CH1 → CH2" : channels[1] ? "CH2 → CH1" : "Unlinked";
  return <fieldset className="supply-track" disabled={disabled}>
    <div className="power-keys">
      <select aria-label="Tracking mode" value={mode} onChange={event =>
      {
        const mode = event.target.value as Tracking["mode"];
        set({ ...tracking, mode, channels: mode === "synchronous" && channels.some(Boolean) ? [true, true] : channels });
      }}>
        <option value="independent">Independent</option><option value="synchronous">Synchronous</option>
      </select>
      {channels.map((on, i) => <PanelKey key={i} pressed={on} onPress={() => toggle(i)}>Track CH{i + 1}</PanelKey>)}
      <PanelKey pressed={output} onPress={() => set({ ...tracking, output: !output })}>Track on/off</PanelKey>
    </div>
    <small>{link} · {output ? "Voltage and output switching" : "Voltage only"} · Current limits stay separate</small>
  </fieldset>;
}

export function SupplySetup({ selected, settings, panel, send, digital }: {
  digital: DigitalLeads; selected: number; settings: SupplySettings; panel?: Power; send: (action: PowerControl) => Promise<void>;
})
{
  const [tab, show] = useState("Setpoints");
  const delay = panel?.delayers?.[selected];
  const anyTimer = !!panel?.timers?.some(t => t.enabled);
  const anyDelay = !!panel?.delayers?.some(t => t.enabled);
  const channel = settings.channels[selected];
  const cursor = panel?.timers?.[selected];
  const next = delay?.enabled ? delay.nextPs : cursor?.enabled ? cursor.nextPs : null;
  const linked = selected < 2 && settings.tracking?.channels.some(Boolean);
  const follower = follows(settings.tracking, selected);
  const pairedTimer = !!(linked && panel?.timers?.[1 - selected].enabled);
  const update = (settings: SupplySettings) => send({ settings });
  const active = cursor?.enabled || pairedTimer;
  const pairedDelay = !!(linked && panel?.delayers?.[1 - selected].enabled);
  const switchLinked = !!(linked && settings.tracking?.output);
  return <>
    <div className="power-keys">
      {["Setpoints", "Timer", "Delayer", "Monitor", "Recorder", "Trigger"].map(name =>
        <PanelKey key={name} pressed={tab === name} onPress={() => show(name)}>{name}</PanelKey>)}
      {delay?.enabled && <strong className="supply-state">{delay.group === null ? "Delayer armed" :
        "Cycle " + delay.cycle + " · Group " + delay.group}</strong>}
      {cursor?.enabled && <strong className="supply-state">{cursor.group === null ? "Armed · waiting for output" :
        "Cycle " + cursor.cycle + " · Group " + cursor.group}</strong>}
      {next != null && <strong className="supply-state">Next change · {tickReading(next)}</strong>}
    </div>
    {tab === "Setpoints" && <>
      {selected < 2 && <Track settings={settings} selected={selected} disabled={!panel || !!panel.timers?.slice(0, 2).some(t => t.enabled) || !!panel.delayers?.slice(0, 2).some(t => t.enabled)} update={update} />}
      <SupplyControls channel={active && panel?.applied ? panel.applied[selected] : channel} selected={selected}
        disabled={!panel || !!cursor?.enabled || !!delay?.enabled} lockVoltage={follower || pairedTimer || pairedDelay}
        change={patch => update({ ...settings, channels: settings.channels.map((c, i) =>
          i === selected ? { ...c, ...patch } : linked && i < 2 && patch.volts !== undefined ? { ...c, volts: patch.volts } : c) })} />
    </>}
    {tab === "Timer" && <SupplyTimer settings={settings} selected={selected} cursor={cursor} disabled={!panel} blocked={follower || pairedTimer || anyDelay}
      send={send} />}
    {tab === "Delayer" && <SupplyDelay settings={settings} selected={selected} cursor={delay} disabled={!panel}
      blocked={anyTimer || (switchLinked && (follower || pairedDelay))} send={send} />}
    {tab === "Monitor" && <SupplyMonitor settings={settings} selected={selected} disabled={!panel} update={update} />}
    {tab === "Recorder" && <SupplyRecorder recorder={panel?.recorder} send={send} />}
    {tab === "Trigger" && <SupplyTrigger settings={settings} status={panel?.triggers} disabled={!panel}
      update={update} digital={digital} />}
  </>;
}
