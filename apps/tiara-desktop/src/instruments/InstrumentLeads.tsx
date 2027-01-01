import { instrument_connections, placed_leads, voltage_channels } from "../wasm.ts";
import { Rsx } from "./Rsx";
import type { Snapshot } from "../types";
import type { Channel, Terminal } from "./types";
import { useState } from "react";
import { useUnit } from "./DeviceContext";

export type Leads = { positive: string; reference: string };
type Node = { label: string; terminal: Terminal };

/** Menu instruments have patch leads. A placed device follows its real pins,
 * including the reference terminal, instead of an implicit ground. */
export function useLeads(initial: Leads[] | (() => Leads[])): [Leads[], (next: Leads[]) => void]
{
  const [leads, setLeads] = useState(initial);
  const unit = useUnit();
  if (!unit) { return [leads, setLeads]; }
  const { part, connected } = unit;
  const pins = part.pins.map((pin, index) => connected[index] ? pin.name : null);
  return [JSON.parse(placed_leads(part.id, JSON.stringify(pins), leads.length)), setLeads];
}

export function connections(sheet: Snapshot): Map<string, Node> {
  const snapshot = {
    parts: sheet.parts.map(({ id, kind, label, hidden, pins }) => ({
      id, kind, label, hidden, pins: pins.map(pin => pin.name),
    })),
    wires: sheet.wires.map(({ id, kind }) => [id, kind]),
    names: sheet.netNames?.map(({ wire, name }) => [wire, name]) ?? [],
  };
  return new Map(JSON.parse(instrument_connections(JSON.stringify(snapshot))));
}

export function voltageChannels(nodes: Map<string, Node>, probes: Leads[]): Channel[] {
  const pairs = probes.map(({ positive, reference }) => [
    nodes.get(positive)?.terminal, nodes.get(reference)?.terminal,
  ]);
  return JSON.parse(voltage_channels(JSON.stringify(pairs)));
}

export function InstrumentLeads({ nodes, probes, selected, change, label, reference = "Reference", numbered = probes.length > 1, pair = false }: {
  nodes: Map<string, Node>; probes: Leads[]; selected: number; change: (probes: Leads[]) => void; label: string;
  reference?: string; numbered?: boolean; pair?: boolean;
})
{
  const unit = useUnit();
  type LeadsCommand = { Connect: Leads[] };
  return <Rsx view="InstrumentLeads" snapshot={{ selected, probes, label, reference, numbered, pair,
    pins: unit?.part.pins.map(pin => pin.name), nodes: unit ? [] : [...nodes].map(([id, node]) => [id, node.label]) }}
    send={(c: LeadsCommand) => change(c.Connect)} />;
}
