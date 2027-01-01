import { Rsx } from "../Rsx";
import { ScopeBus } from "./ScopeBus";
import { rates, lines, type Trigger } from "../scopeTrigger";
import type { Scope, ScopeSettings, ScopeControl } from "../scopeTypes";

export function ScopeTrigger({ settings, scope, change, send }: {
  settings: ScopeSettings; scope?: Scope; change: (settings: ScopeSettings) => void; send: (command: ScopeControl) => void;
})
{
  const { trigger, channels } = settings;
  const c = trigger.condition;
  const update = (trigger: Trigger | null) => trigger ? change({ ...settings, trigger }) : send("force");
  const labels = channels.map((v, i) => "CH" + (i + 1) + (v.label ? " · " + v.label : ""));
  const units = channels.map(v => v.unit ?? "V");
  return <Rsx view="ScopeTrigger" snapshot={{
    trigger, seconds: settings.secondsPerDiv, channels: labels, units, range: scope?.capture?.sourceRanges?.[trigger.source],
    running: !!scope && scope.mode !== "stop", standards: Object.keys(rates), rates, lines,
  }} send={update} slots={{
    bus: c?.kind === "bus" && <ScopeBus channels={labels} units={units} bus={c.bus} on={c.on} scope={scope}
      set={(bus,on) => update({ ...trigger, condition: { kind: "bus", bus, on } })} />,
  }} />;
}
