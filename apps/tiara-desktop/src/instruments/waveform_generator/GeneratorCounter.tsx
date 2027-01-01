import { useId, type ReactNode } from "react";
import { Rsx } from "../Rsx";
import { useUnit } from "../DeviceContext";
import {
  defaultCounter, type CounterAction, type CounterPanel, type CounterSettings,
} from "../generatorTypes";
import "./generator-counter.css";

type CounterCommand = { counter: CounterAction } | { counterPatch: Partial<CounterSettings> }
  | { reapply: Partial<CounterSettings> };

export function GeneratorCounter({ panel, settings = defaultCounter, applied = defaultCounter, send, hasPendingEdit, children }: {
  panel?: CounterPanel; settings?: CounterSettings; applied?: CounterSettings; children: ReactNode;
  send: (action: { counter: CounterAction } | { counterPatch: Partial<CounterSettings> }) => void;
  hasPendingEdit: () => boolean;
})
{
  const unit = useUnit();
  const legacy = unit && unit.part.pins.length < 6;
  const connected = !legacy && !!panel?.connected;
  const state = connected ? panel.state : "off";
  const active = state !== "off";
  const region = useId();
  function dispatch(command: CounterCommand) {
    if ("reapply" in command) {
      if (hasPendingEdit()) { send({ counterPatch: command.reapply }); }
    } else { send(command); }
  }
  return <Rsx view="WaveformCounter" send={dispatch} snapshot={{
    ...settings, region, active, connected, legacy: !!legacy, disabled: !panel || !!legacy,
    state, applied, panel: connected ? panel : null, gate: panel?.gateSeconds,
  }} slots={{ leads: children }} />;
}
