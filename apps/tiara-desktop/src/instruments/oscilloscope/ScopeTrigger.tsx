import { Rsx } from "../Rsx";
import { ScopeBus } from "./ScopeBus";
import { rates, lines, newCondition, type Trigger, type Condition, type Timing, type PatternBit } from "../scopeTrigger";
import type { Scope, ScopeSettings, ScopeControl } from "../scopeTypes";

type Command =
  | { type: "KindCommand"; kind: Condition["kind"] }
  | { type: "ForceCommand" | "BandCommand" | "MidpointCommand" }
  | { type: "EditCommand"; patch: Partial<Trigger> }
  | { type: "ConditionCommand"; patch: Partial<Condition> }
  | { type: "SourceCommand"; source: number }
  | { type: "BitCommand"; index: number; state: PatternBit }
  | { type: "ThresholdCommand"; index: number; value: number }
  | { type: "QualifyCommand"; enabled: boolean }
  | { type: "ViolationCommand"; violation: "hold" | "setup" | "both" }
  | { type: "DurationCommand"; test: Timing["test"] }
  | { type: "LimitCommand"; lower: boolean; value: number }
  | { type: "StandardCommand"; standard: keyof typeof rates };

export function ScopeTrigger({ settings, scope, change, send }: {
  settings: ScopeSettings; scope?: Scope; change: (settings: ScopeSettings) => void; send: (command: ScopeControl) => void;
})
{
  const trigger = settings.trigger;
  const c: Condition = trigger.condition ?? { kind: "edge" };
  const time = Math.min(5, Math.max(1e-9, settings.secondsPerDiv));
  const edit = (values: Partial<Trigger>) => change({ ...settings, trigger: { ...trigger, ...values } });
  const put = (condition: Condition) => edit({ condition });
  const ch = trigger.source;
  const range = scope?.capture?.sourceRanges?.[ch];
  const channels = settings.channels.map((v, i) => "CH" + (i + 1) + (v.label ? " · " + v.label : ""));
  const units = settings.channels.map(v => v.unit ?? "V");

  function dispatch(command: Command) {
    switch (command.type) {
      case "KindCommand": return edit({ condition: newCondition(command.kind, ch, time), slope: command.kind === "video" ? "falling" : "rising" });
      case "ForceCommand": return send("force");
      case "EditCommand": return edit(command.patch);
      case "ConditionCommand": return put({ ...c, ...command.patch } as Condition);
      case "SourceCommand": {
        const { source } = command;
        if (c.kind === "delay" && source === c.other) { return edit({ source, condition: { ...c, other: ch } }); }
        if (c.kind === "setupHold" && source === c.data) { return edit({ source, condition: { ...c, data: ch } }); }
        return edit({ source });
      }
      case "BandCommand": return range && "low" in c && put({ ...c, low: 0.9*range[0]+0.1*range[1], high: 0.1*range[0]+0.9*range[1] });
      case "MidpointCommand": return range && edit({ levelVolts: range[0]/2+range[1]/2 });
      case "BitCommand": return c.kind === "pattern" && put({ ...c, bits: c.bits.map((b,i) => i === command.index ? command.state : b) });
      case "ThresholdCommand": return c.kind === "pattern" && put({ ...c, levels: c.levels.map((v,i) => i === command.index ? command.value : v) });
      case "QualifyCommand": return (c.kind === "pattern" || c.kind === "runt") &&
        put({ ...c, timing: command.enabled ? { test: "less", upper: time } : null });
      case "ViolationCommand": return c.kind === "setupHold" && put({ ...c,
        setup: command.violation === "hold" ? null : c.setup ?? time, hold: command.violation === "setup" ? null : c.hold ?? time });
      case "DurationCommand": {
        if (!("timing" in c && c.timing)) { return; }
        const { test } = command;
        const { lower, upper } = c.timing;
        return put({ ...c, timing: { test, ...(test !== "greater" && { upper: upper ?? time*2 }),
          ...(test !== "less" && { lower: lower ?? Math.min(time, (upper ?? time)/2) }) } });
      }
      case "LimitCommand": return "timing" in c && c.timing &&
        put({ ...c, timing: { ...c.timing, [command.lower ? "lower" : "upper"]: command.value } });
      case "StandardCommand": return c.kind === "video" &&
        put({ ...c, standard: command.standard, rate: rates[command.standard][0], line: 1, sync: "all" });
    }
  }

  return <Rsx view="ScopeTrigger" snapshot={{
    trigger, condition: c, channels, units, range, running: !!scope && scope.mode !== "stop",
    standards: Object.keys(rates), rates: c.kind === "video" ? rates[c.standard] : [], lines: c.kind === "video" ? lines[c.standard] : 0,
  }} send={dispatch} slots={{
    bus: c.kind === "bus" && <ScopeBus settings={settings} bus={c.bus} on={c.on} scope={scope}
      set={(bus,on) => put({ kind: "bus", bus, on })} />,
  }} />;
}
