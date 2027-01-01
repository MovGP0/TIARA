import { useState } from "react";
import { Rsx } from "../Rsx";
import { SupplyDelay } from "./SupplyDelay";
import { SupplyMonitor } from "./SupplyMonitor";
import { SupplyRecorder } from "./SupplyRecorder";
import { SupplyTrigger, type DigitalLeads } from "./SupplyTrigger";
import { SupplyTimer } from "./SupplyTimer";
import { Dial } from "../controls/Dial";
import { Protection } from "../PowerControls";
import { tickReading } from "../powerClock";
import { follows, type Power, type PowerControl, type SupplySettings, type Tracking, type SupplyChannel } from "../powerTypes";
import "./supply.css";

type Tab = "Setpoints" | "Timer" | "Delayer" | "Monitor" | "Recorder" | "Trigger";
type SetupCommand = { type: "ShowTabCommand"; tab: Tab } | { type: "SetTrackingCommand"; tracking: Tracking };

export function SupplySetup({ selected, settings, panel, send, digital }: {
  digital: DigitalLeads; selected: number; settings: SupplySettings; panel?: Power; send: (action: PowerControl) => Promise<void>;
})
{
  const [tab, show] = useState<Tab>("Setpoints");
  const delay = panel?.delayers?.[selected];
  const anyTimer = !!panel?.timers?.some(t => t.enabled);
  const anyDelay = !!panel?.delayers?.some(t => t.enabled);
  const cursor = panel?.timers?.[selected];
  const next = delay?.enabled ? delay.nextPs : cursor?.enabled ? cursor.nextPs : null;
  const tracking: Tracking = settings.tracking ?? { mode: "independent", channels: [false, false], output: false };
  const linked = selected < 2 && tracking.channels.some(Boolean);
  const follower = follows(tracking, selected);
  const pairedTimer = !!(linked && panel?.timers?.[1 - selected].enabled);
  const update = (settings: SupplySettings) => send({ settings });
  const active = cursor?.enabled || pairedTimer;
  const pairedDelay = !!(linked && panel?.delayers?.[1 - selected].enabled);
  const switchLinked = linked && tracking.output;
  function dispatch(command: SetupCommand) {
    if (command.type === "ShowTabCommand") { show(command.tab); return; }
    const next = command.tracking;
    const source = next.channels[0] === next.channels[1] ? selected : Number(next.channels[1]);
    const volts = settings.channels[source].volts;
    void update({ ...settings, tracking: next, channels: settings.channels.map((c, i) =>
      i === 2 || !next.channels.some(Boolean) ? c : { ...c, volts }) });
  }
  const channel = active && panel?.applied ? panel.applied[selected] : settings.channels[selected];
  const change = (patch: Partial<SupplyChannel>) => update({ ...settings, channels: settings.channels.map((c, i) =>
    i === selected ? { ...c, ...patch } : linked && i < 2 && patch.volts !== undefined ? { ...c, volts: patch.volts } : c) });
  const disabled = !panel || !!cursor?.enabled || !!delay?.enabled;
  const trackLocked = !panel || !!panel.timers?.slice(0, 2).some(t => t.enabled) || !!panel.delayers?.slice(0, 2).some(t => t.enabled);
  const controls = {
    voltage: <Dial label="Voltage" unit="V" min={0} max={selected === 2 ? 5 : 30} value={channel.volts} coarse={0.1} fine={0.01}
      disabled={disabled || follower || pairedTimer || pairedDelay} onChange={volts => change({ volts })} />,
    current: <Dial label="Current limit" unit="A" min={0} max={3} value={channel.currentLimit} coarse={0.1} fine={0.001}
      disabled={disabled} onChange={currentLimit => change({ currentLimit })} />,
    ovp: <Protection label="OVP" unit="V" value={channel.ovpVolts} min={0.01} max={selected === 2 ? 5.5 : 33}
      disabled={disabled} change={ovpVolts => change({ ovpVolts })} />,
    ocp: <Protection label="OCP" unit="A" value={channel.ocpAmperes} min={0.001} max={3.3}
      disabled={disabled} change={ocpAmperes => change({ ocpAmperes })} />,
  };
  return <>
    <Rsx view="SupplySetup" snapshot={{ tab, selected, tracking, disabled, trackLocked,
      next: next == null ? null : tickReading(next), timer: cursor?.enabled ? cursor : null, delay: delay?.enabled ? delay : null }}
      send={dispatch} slots={controls} />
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
