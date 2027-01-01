import { useState } from "react";
import { useUnit } from "../DeviceContext";
import { Rsx } from "../Rsx";
import type { Tick } from "../powerClock";
import type { SupplySettings } from "../powerTypes";
import { connections, type Leads } from "../InstrumentLeads";

type Input = { direction: "input"; channels: boolean[]; edge: "rising" | "falling" | "high" | "low"; response: "on" | "off" | "toggle" };
type Measured = { kind: "measured"; quantity: "voltage" | "current" | "power"; comparison: "below" | "equal" | "above"; value: number };
type Output = { direction: "output"; channel: number; condition: { kind: "on" | "off" | "auto" } | Measured;
  negative: boolean; square: null | { seconds: number; duty: number } };
export type TriggerLine = Input | Output;
export interface TriggerStatus
{
  connected: boolean; high: boolean | null; nextPs: Tick | null;
  trace: { atPs: Tick; high: boolean }[];
}

const lines = [0, 1, 2, 3];

export function useDigitalLeads(nodes: ReturnType<typeof connections>)
{
  const [ports, set] = useState(["", "", "", "", "ground"]);
  const unit = useUnit();
  const pin = (index: number) => !unit ? ports[index] : unit.connected[6 + index] && unit.part.pins[6 + index]
    ? "pin/" + unit.part.id + "/" + unit.part.pins[6 + index].name : "";
  const leads: Leads[] = lines.map(i => ({ positive: pin(i), reference: pin(4) }));
  return {
    leads, ports: [...lines, 4].map(pin), fixed: !!unit, legacy: !!unit && unit.part.pins.length === 6,
    options: unit ? [] : [...nodes].map(([id,node]) => ({ id, label: node.label })),
    connect: (index: number, value: string) => set(prev => prev.map((p, i) => i === index ? value : p)),
  };
}

export type DigitalLeads = ReturnType<typeof useDigitalLeads>;

type TriggerCommand =
  | { type: "ConnectLineCommand"; index: number; value: string }
  | { type: "ApplyLinesCommand"; lines: (TriggerLine | null)[] };

export function SupplyTrigger({ settings, status, disabled, update, digital }: {
  settings: SupplySettings; status?: TriggerStatus[]; disabled: boolean; update: (next: SupplySettings) => void; digital: DigitalLeads;
})
{
  function dispatch(command: TriggerCommand) {
    switch (command.type) {
      case "ConnectLineCommand": return digital.connect(command.index, command.value);
      case "ApplyLinesCommand": return update({ ...settings, triggers: command.lines });
    }
  }
  return <Rsx view="SupplyTrigger" send={dispatch} snapshot={{
    legacy: digital.legacy, fixed: digital.fixed, options: digital.options, ports: digital.ports,
    disabled, lines: settings.triggers, status,
  }} />;
}
