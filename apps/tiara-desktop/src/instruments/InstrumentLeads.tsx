import type { Snapshot } from "../types";
import type { Channel, Terminal } from "./types";

export type Leads = { positive: string; reference: string };
type Node = { label: string; terminal: Terminal };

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

export function InstrumentLeads({ nodes, probes, selected, change, label, reference = "Reference" }: {
  nodes: Map<string, Node>; probes: Leads[]; selected: number; change: (probes: Leads[]) => void; label: string;
  reference?: string;
})
{
  function lead(field: keyof Leads, caption: string)
  {
    const id = probes[selected][field];
    return <label>{caption}<select aria-label={probes.length === 1 ? caption : "CH" + (selected + 1) + " " + caption.toLowerCase()}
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
