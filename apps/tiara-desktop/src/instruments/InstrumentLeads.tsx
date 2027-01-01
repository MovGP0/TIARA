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
  const pin = (index: number) => connected[index] && part.pins[index]
    ? "pin/" + part.id + "/" + part.pins[index].name : "";
  return [leads.map((_, i) => ({ positive: pin(i * 2), reference: pin(i * 2 + 1) })), setLeads];
}

export function connections(sheet: Snapshot)
{
  const nodes = new Map<string, Node>();
  nodes.set("ground", { label: "Ground", terminal: { type: "ground" } });
  for (const part of sheet.parts)
  {
    if (part.hidden) { continue; }
    for (const { name } of part.pins)
    {
      nodes.set("pin/" + part.id + "/" + name, { label: (part.label || part.kind + " #" + part.id) + " · " + name,
        terminal: { type: "pin", value: { part: part.id, name } } });
    }
  }
  for (const wire of sheet.wires)
  {
    if (wire.kind !== "Wire") { continue; }
    const label = sheet.netNames?.find(net => net.wire === wire.id)?.name;
    nodes.set("wire/" + wire.id, { label: (label ? label + " · " : "") + "Wire " + wire.id,
      terminal: { type: "wire", value: wire.id } });
  }
  return nodes;
}

export function voltageChannels(nodes: Map<string, Node>, probes: Leads[]): Channel[]
{
  const channels: Channel[] = [];
  probes.forEach(({ positive, reference }, index) =>
  {
    const a = nodes.get(positive)?.terminal;
    const b = nodes.get(reference)?.terminal;
    if (a && b) { channels.push({ number: index + 1, port: { type: "voltage", leads: [a, b] } }); }
  });
  return channels;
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
