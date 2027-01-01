import { Rsx } from "../instruments/Rsx";
import { ModelPicker, type Preview } from "./ModelPicker";
import type { Report } from "./Proteus";

interface ModelUnit
{
  device: number;
  primitive: string;
  package: string;
  declaredOrder: boolean;
  pins: { role: string; contact: number | null; shared: boolean }[];
}

export type ModelGroup = { name: string; units: ModelUnit[] } &
  ({ source: "spice"; library: string } | { source: "proteus"; kind: string });

export function modelFields(groups: ModelGroup[])
{
  const fields = new Map<number, string[]>();
  for (const group of groups)
  {
    const origin = group.source === "spice" ? group.library : group.kind;
    for (const unit of group.units)
    {
      fields.set(unit.device, [group.name, origin, unit.package, unit.primitive, ...unit.pins.map(pin => pin.role)]);
    }
  }
  return fields;
}

interface Props
{
  report: Report;
  selections: Record<number, Preview | undefined>;
  onSelect: (index: number, candidate?: Preview) => void;
  net: number | null;
  trace: (net: number) => void;
}

export function ModelRequirements({ report, net, trace, selections, onSelect }: Props)
{
  const groups = report.requirements;
  if (!groups?.length) { return null; }
  const slots = Object.fromEntries(groups.map((group, index) => [String(index),
    <ModelPicker session={report.session} group={group} index={index} selected={selections[index]}
      onSelect={candidate => onSelect(index, candidate)} />]));
  return <Rsx<{ net: number }> view="ProteusModelRequirements"
    snapshot={{ groups, devices: report.devices, nets: report.nets, net, selections }}
    send={command => trace(command.net)} slots={slots} />;
}
