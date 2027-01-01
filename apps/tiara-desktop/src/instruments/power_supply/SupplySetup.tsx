import { useId } from "react";
import { Rsx } from "../Rsx";
import { SupplyDelay } from "./SupplyDelay";
import { SupplyMonitor } from "./SupplyMonitor";
import { SupplyRecorder } from "./SupplyRecorder";
import { SupplyTrigger, type DigitalLeads } from "./SupplyTrigger";
import { SupplyTimer } from "./SupplyTimer";
import type { Power, PowerControl, SupplySettings, Tracking, SupplyChannel } from "../powerTypes";
import "../controls/controls.css";
import "./supply.css";

type SetupCommand =
  | { type: "SetChannelsCommand"; channels: SupplyChannel[] }
  | { type: "SetTrackingCommand"; tracking: Tracking; channels: SupplyChannel[] };

export function SupplySetup({ selected, settings, panel, send, digital }: {
  digital: DigitalLeads; selected: number; settings: SupplySettings; panel?: Power; send: (action: PowerControl) => Promise<void>;
})
{
  const id = useId();
  const update = (settings: SupplySettings) => send({ settings });
  function dispatch({ type: _, ...patch }: SetupCommand) {
    return update({ ...settings, ...patch });
  }
  const schedule = { selected, settings, send, disabled: !panel, timers: panel?.timers, delayers: panel?.delayers };
  return <Rsx view="SupplySetup" snapshot={{
    id, selected, tracking: settings.tracking, channels: settings.channels, applied: panel?.applied,
    offline: !panel, timers: panel?.timers, delayers: panel?.delayers,
  }} send={dispatch} slots={{
    Timer: <SupplyTimer {...schedule} />,
    Delayer: <SupplyDelay {...schedule} />,
    Monitor: <SupplyMonitor settings={settings} selected={selected} disabled={!panel} update={update} />,
    Recorder: <SupplyRecorder recorder={panel?.recorder} send={send} />,
    Trigger: <SupplyTrigger settings={settings} status={panel?.triggers} disabled={!panel}
      update={update} digital={digital} />,
  }} />;
}
