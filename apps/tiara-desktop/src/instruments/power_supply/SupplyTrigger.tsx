import { useState } from "react";
import { useUnit } from "../DeviceContext";
import { Rsx } from "../Rsx";
import { tickPs, tickReading, type Tick } from "../powerClock";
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
  | { type: "SelectLineCommand"; index: number }
  | { type: "ConnectLineCommand"; index: number; value: string }
  | { type: "EditLineCommand"; line: TriggerLine | null }
  | { type: "ApplyLineCommand" };

function triggerTrace(status?: TriggerStatus) {
  if (!status?.trace.length) { return null; }
  const last = status.trace.at(-1)!;
  const start = tickPs(status.trace[0].atPs);
  const span = Number(tickPs(status.nextPs ?? last.atPs) - start);
  return { last: tickReading(last.atPs), next: status.nextPs === null ? null : tickReading(status.nextPs),
    points: status.trace.map(point => ({ x: 390 * Number(tickPs(point.atPs) - start) / Math.max(1, span), high: point.high })) };
}

export function SupplyTrigger({ settings, status, disabled, update, digital }: {
  settings: SupplySettings; status?: TriggerStatus[]; disabled: boolean; update: (next: SupplySettings) => void; digital: DigitalLeads;
})
{
  const [selected, select] = useState(0);
  const [draft, set] = useState<TriggerLine | null>();
  const applied = settings.triggers?.[selected] ?? null;
  const line = draft === undefined ? applied : draft;
  const active = status?.[selected];
  function dispatch(command: TriggerCommand) {
    switch (command.type) {
      case "SelectLineCommand": select(command.index); return set(undefined);
      case "ConnectLineCommand": return digital.connect(command.index, command.value);
      case "EditLineCommand": return set(command.line);
      case "ApplyLineCommand":
        update({ ...settings, triggers: lines.map(i => i === selected ? line : settings.triggers?.[i] ?? null) });
        return set(undefined);
    }
  }
  return <Rsx view="SupplyTrigger" send={dispatch} snapshot={{
    legacy: digital.legacy, fixed: digital.fixed, options: digital.options, ports: digital.ports,
    selected, disabled, line, edited: draft !== undefined, trace: triggerTrace(active),
    state: !active?.connected ? "Unwired" : !applied ? "Disabled" :
      active.high === null ? "Waiting" : active.high ? "High" : "Low",
  }} />;
}
