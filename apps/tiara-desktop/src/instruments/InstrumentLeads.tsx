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

export function InstrumentLeads({ nodes, probes, selected, change, label, reference = "Reference", numbered = probes.length > 1 }: {
  nodes: Map<string, Node>; probes: Leads[]; selected: number; change: (probes: Leads[]) => void; label: string;
  reference?: string; numbered?: boolean;
})
{
  const unit = useUnit();
  function lead(field: keyof Leads, caption: string)
  {
    const id = probes[selected][field];
    if (unit)
    {
      const pin = unit.part.pins[2 * selected + (field === "positive" ? 0 : 1)];
      return <span className="vi-port">{caption} · {pin?.name} · {id ? "Connected" : "Open"}</span>;
    }
    return <label>{caption}<select aria-label={numbered ? "CH" + (selected + 1) + " " + caption.toLowerCase() : caption}
      value={id} onChange={event =>
      {
        const value = event.target.value;
        change(probes.map((probe, i) => i === selected ? { ...probe, [field]: value } : probe));
      }}>
      <option value="">Disconnected</option>
      {id && !nodes.has(id) && <option value={id} disabled>Missing terminal</option>}
      {[...nodes].map(([value, node]) => <option key={value} value={value}>{node.label}</option>)}
    </select></label>;
  }
  return <>{lead("positive", label)}{lead("reference", reference)}</>;
}
