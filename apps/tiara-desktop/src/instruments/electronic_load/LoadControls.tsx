import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { Protection } from "../PowerControls";
import { LoadField, rangeFor } from "../LoadField";
import { continuous, initialList, ListEditor } from "./LoadProgram";
import { diagnostic, DiagnosticStatus, LoadDiagnostics } from "./LoadDiagnostics";
import type { LoadProgram, LoadTest, TriggerSource } from "../loadTypes";
import type { LoadSettings, Power } from "../powerTypes";
import "./load.css";

type Props = {
  settings: LoadSettings; panel?: Power; connected: boolean; trigger: (source: TriggerSource) => void;
  change: (patch: Partial<LoadSettings>) => void;
};
type SetupCommand =
  | { type: "ModeCommand"; value: LoadSettings["mode"] }
  | { type: "RangeCommand"; value: LoadSettings["range"] }
  | { type: "SourceTestCommand"; value: LoadTest["kind"] | "" }
  | { type: "TransientCommand"; value: LoadProgram["kind"] }
  | { type: "TriggerSourceCommand"; value: TriggerSource }
  | { type: "StaticSlewCommand" | "SeparateFallCommand" | "LatchCommand"; enabled: boolean }
  | { type: "DynamicCommand" | "ListCommand" | "TriggerCommand" };

function StaticLevel({ settings: s, disabled, change }: Pick<Props, "settings" | "change"> & { disabled: boolean }) {
  const { unit, min, max } = rangeFor(s);
  const props = { unit, min, max, disabled, fine: 0.01, coarse: 1 };
  switch (s.mode) {
    case "cc": return <Dial {...props} label="Current" value={s.amperes} coarse={0.1} fine={0.001} onChange={amperes => change({ amperes })} />;
    case "cv": return <Dial {...props} label="Voltage" value={s.volts} onChange={volts => change({ volts })} />;
    case "cp": return <Dial {...props} label="Power" value={s.watts} onChange={watts => change({ watts })} />;
    case "cr": return <Dial {...props} label="Resistance" value={s.ohms} logarithmic coarse={2} fine={1.05} onChange={ohms => change({ ohms })} />;
  }
}

export function LoadControls({ settings: s, panel, connected, change, trigger }: Props) {
  const { mode, dynamic, test } = s;
  const enabled = !!panel?.enabled[0];
  const program = s.program ?? continuous;
  const list = program.list;
  const { min, max, unit, labels } = rangeFor(s);
  const setpoint = { cc: s.amperes, cv: s.volts, cr: s.ohms, cp: s.watts }[mode];
  const restoreAuto = (test || list) && (setpoint < min || setpoint > max);
  const exitRange = restoreAuto ? { range: "auto" as const } : {};
  const activeMode = test?.kind === "charger" && panel?.test?.phase === "cv" ? "cv" : mode;
  const locked = !panel || !!panel.short || (enabled && !!(dynamic || list || test));
  const status = panel?.program;
  function dispatch(command: SetupCommand) {
    switch (command.type) {
      case "ModeCommand": return change({ mode: command.value });
      case "RangeCommand": return change({ range: command.value });
      case "SourceTestCommand": return change(command.value
        ? { mode: command.value === "opp" ? "cp" : "cc", test: diagnostic(command.value) } : { test: null, ...exitRange });
      case "TransientCommand": return change({ program: { ...program, kind: command.value } });
      case "TriggerSourceCommand": return change({ program: { ...program, trigger: command.value } });
      case "StaticSlewCommand": return change({ staticSlew: command.enabled ? s.slewAmperesPerSecond : null });
      case "SeparateFallCommand": return change({ program: { ...program, fallAmperesPerSecond: command.enabled ? s.slewAmperesPerSecond : null } });
      case "LatchCommand": return change({ vonLatch: command.enabled });
      case "DynamicCommand": return change({ dynamic: !dynamic, program });
      case "ListCommand": return change({ program: { ...program, list: list ? null : initialList(s) }, ...exitRange });
      case "TriggerCommand": return trigger(program.trigger);
    }
  }
  return <Rsx view="LoadSetup" send={dispatch} snapshot={{
    mode, activeMode, labels, range: s.range ?? "auto", enabled, ready: !!panel, short: !!panel?.short, locked,
    dynamic, list: !!list, test: test?.kind, kind: program.kind, trigger: program.trigger,
    staticSlew: s.staticSlew != null, separateFall: program.fallAmperesPerSecond != null,
    latch: s.vonLatch ?? false, hasStart: !!s.vonVolts, armed: panel?.readings[0]?.state === "armed",
    restore: restoreAuto ? readingText(setpoint, unit) : null,
    canStart: connected && !panel?.readings[0]?.trip, status: status && { ...status, value: status.value == null ? null : readingText(status.value, unit) },
  }} slots={{
    status: test && <DiagnosticStatus test={test} status={panel?.test} />,
    diagnostics: test && <LoadDiagnostics key={test.kind} test={test} max={max}
      change={test => change(test.kind === "factory" ? { test, mode: test.mode } : { test })} />,
    list: list && <ListEditor settings={s} list={list} change={list => change({ program: { ...program, list } })} />,
    level: <StaticLevel key={mode} settings={s} disabled={!panel || !!panel.short} change={change} />,
    staticSlew: s.staticSlew != null && <LoadField compact label="Static slew rate" unit="A/s" min={1000} max={2500000}
      value={s.staticSlew} change={staticSlew => change({ staticSlew })} />,
    low: <LoadField label="Low current" unit="A" min={0} max={s.highAmperes} value={s.amperes} change={amperes => change({ amperes })} />,
    high: <LoadField label="High current" unit="A" min={s.amperes} max={max} value={s.highAmperes} change={highAmperes => change({ highAmperes })} />,
    lowTime: <LoadField label="Low time" unit="s" min={1e-6} max={500} value={s.lowSeconds} change={lowSeconds => change({ lowSeconds })} />,
    highTime: <LoadField label={program.kind === "pulsed" ? "Pulse width" : "High time"} unit="s"
      min={1e-6} max={500} value={s.highSeconds} change={highSeconds => change({ highSeconds })} />,
    slew: <LoadField label="Slew rate" unit="A/s" min={1000} max={2500000} value={s.slewAmperesPerSecond}
      change={slewAmperesPerSecond => change({ slewAmperesPerSecond })} />,
    fall: program.fallAmperesPerSecond != null && <LoadField compact label="Falling slew rate" unit="A/s" min={1000} max={2500000}
      value={program.fallAmperesPerSecond} change={fallAmperesPerSecond => change({ program: { ...program, fallAmperesPerSecond } })} />,
    start: <LoadField label="Start voltage (Von)" unit="V" min={0} max={150} value={s.vonVolts ?? 0} change={vonVolts => change({ vonVolts })} />,
    ovp: <Protection label="OVP" unit="V" value={s.ovpVolts} min={1e-6} max={150} disabled={locked} change={ovpVolts => change({ ovpVolts })} />,
    ocp: <Protection label="OCP" unit="A" value={s.ocpAmperes} min={1e-6} max={40} disabled={locked} change={ocpAmperes => change({ ocpAmperes })} />,
    opp: <Protection label="OPP" unit="W" value={s.oppWatts} min={1e-6} max={200} disabled={locked} change={oppWatts => change({ oppWatts })} />,
  }} />;
}
