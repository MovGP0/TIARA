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
  const count = groups.reduce((sum, group) => sum + group.units.length, 0);
  return <section className="proteus-logic proteus-models" aria-label="External models">
    <strong>External models · {groups.length}</strong>
    <p>{count === 1 ? "One device needs" : count + " devices need"} a model before conversion. Expand a model to trace its pins.
      Selections last until you close this dialog. Simulation of these models is unavailable.</p>
    {groups.map((group, i) => <details key={i}>
      <summary>
        <span>{group.name}</span>
        <span>{group.source === "spice" ? "SPICE library · " + group.library : "Proteus type · " + group.kind}</span>
        <span>{group.units.map(unit => report.devices[unit.device].reference || "—").join(", ")}</span>
      </summary>
      <ModelPicker session={report.session} group={group} index={i} selected={selections[i]}
        onSelect={candidate => onSelect(i, candidate)} />
      {group.units.map(unit =>
      {
        const part = report.devices[unit.device];
        return <div key={unit.device} className="proteus-model-unit">
          <div><strong>{part.reference || "—"} · {part.device}</strong> · {unit.package} · {unit.primitive}
            <span>{unit.declaredOrder ? "SPICE pin order" : "Symbol pins · model order unknown"}</span>
          </div>
          <div className="proteus-drive">
            {unit.pins.map(({ role, contact, shared }, index) =>
            {
              const pin = contact === null ? undefined : part.pins[contact];
              const label = (role || "Unknown") + (pin?.number ? " (" + pin.number + ")" : "");
              const target = pin?.net;
              if (target == null) { return <span key={index} className="proteus-gap">{label} · {pin ? "Unconnected" : "Unresolved"}</span>; }
              const name = "#" + (target + 1) + (report.nets[target] ? " " + report.nets[target] : "");
              return <button key={index} type="button" onClick={() => trace(target)} aria-pressed={net === target}
                aria-label={part.reference + " " + label + " on " + name + (shared ? " shared" : "")}>
                {label} → {name}{shared && <small>Shared</small>}
              </button>;
            })}
          </div>
        </div>;
      })}
    </details>)}
  </section>;
}
