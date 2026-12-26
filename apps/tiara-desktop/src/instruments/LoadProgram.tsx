import { useState } from "react";
import { LoadField, rangeFor } from "./LoadField";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { LoadProgram, ProgramStatus, Step, StepList, TriggerSource } from "./loadTypes";
import type { LoadSettings } from "./powerTypes";

export const continuous: LoadProgram = { kind: "continuous", trigger: "manual", fallAmperesPerSecond: null, list: null };

export function initialList(s: LoadSettings): StepList
{
  const value = { cc: s.amperes, cv: s.volts, cr: s.ohms, cp: s.watts }[s.mode];
  const step = { value, dwellSeconds: 1, slewAmperesPerSecond: s.mode === "cc" ? s.slewAmperesPerSecond : null };
  return { cycles: 1, end: "off", steps: [step, { ...step }] };
}

const triggerNames = { manual: "Trigger", bus: "Send bus trigger", digital: "Pulse digital input" };

export function ProgramReadout({ settings, status, enabled, canStart, trigger }: {
  settings: LoadSettings; status?: ProgramStatus; enabled: boolean; canStart: boolean;
  trigger: (source: TriggerSource) => void;
})
{
  const program = settings.program ?? continuous;
  const event = !!program.list || program.kind !== "continuous";
  const ready = enabled ? status?.state === "armed" || (program.list && status?.state === "holding") : !!program.list && canStart;
  return <div className="load-status">
    <b role="status">{status?.state.toUpperCase() ?? "IDLE"}</b>
    {status?.step != null && <span>Step {status.step}{status.cycle != null && " · Cycle " + status.cycle}</span>}
    {status?.level && <span>Level {status.level.toUpperCase()}</span>}
    {status?.value != null && <span>{readingText(status.value, rangeFor(settings).unit)}</span>}
    {event && <PanelKey disabled={!ready} onPress={() => trigger(program.trigger)}>
      {program.list && !enabled ? "Start list · " : ""}{triggerNames[program.trigger]}
    </PanelKey>}
  </div>;
}

export function TriggerMenu({ program, change }: { program: LoadProgram; change: (next: LoadProgram) => void })
{
  return <label>Trigger source<select value={program.trigger}
    onChange={event => change({ ...program, trigger: event.target.value as TriggerSource })}>
    <option value="manual">Manual</option>
    <option value="bus">Bus</option>
    <option value="digital">Simulated digital</option>
  </select></label>;
}

export function ListEditor({ settings, list, change }: {
  settings: LoadSettings; list: StepList; change: (next: StepList) => void;
})
{
  const { unit, min, max } = rangeFor(settings);
  const cc = settings.mode === "cc";
  const [offset, setOffset] = useState(0);
  const { steps } = list;
  const resize = (count: number) =>
  {
    const next = steps.slice(0, count);
    while (next.length < count) { next.push({ ...steps.at(-1)! }); }
    setOffset(0);
    change({ ...list, steps: next });
  };
  const pageSize = 4;
  const start = Math.min(offset, Math.floor((steps.length - 1) / pageSize) * pageSize);
  return <>
    <div className="load-grid">
      <LoadField label="Steps" min={2} max={512} value={steps.length} change={resize} />
      <label>After list<select value={list.end} disabled={list.cycles === null}
        onChange={event => change({ ...list, end: event.target.value as StepList["end"] })}>
        <option value="off">Input off</option><option value="hold">Hold last</option>
      </select></label>
      <label className="load-check"><input type="checkbox" checked={list.cycles === null}
        onChange={event => change({ ...list, cycles: event.target.checked ? null : 1 })} />Continuous</label>
      {list.cycles != null && <LoadField label="Cycles" min={1} max={99999} value={list.cycles}
        change={cycles => change({ ...list, cycles })} />}
    </div>
    <div className="load-steps" data-cc={cc}>
      <span>#</span><span>Value ({unit})</span><span>Dwell (s)</span>{cc && <span>Slew (A/s)</span>}
      {steps.slice(start, start + pageSize).map((step, i) =>
      {
        const index = start + i;
        const edit = (patch: Partial<Step>) =>
          change({ ...list, steps: steps.map((row, n) => n === index ? { ...row, ...patch } : row) });
        const name = "Step " + (index + 1);
        return <div key={index}>
          <b>{index + 1}</b>
          <LoadField compact label={name + " value"} min={min} max={max} unit={unit} value={step.value}
            change={value => edit({ value })} />
          <LoadField compact label={name + " dwell"} min={50e-6} max={3600} unit="s" value={step.dwellSeconds}
            change={dwellSeconds => edit({ dwellSeconds })} />
          {cc && <LoadField compact label={name + " slew"} min={1000} max={2500000} unit="A/s"
            value={step.slewAmperesPerSecond ?? settings.slewAmperesPerSecond}
            change={slewAmperesPerSecond => edit({ slewAmperesPerSecond })} />}
        </div>;
      })}
    </div>
    {steps.length > pageSize && <div className="power-keys">
      <PanelKey disabled={start === 0} onPress={() => setOffset(start - pageSize)}>Previous steps</PanelKey>
      <label>Page<select value={start} onChange={event => setOffset(Number(event.target.value))}>
        {Array.from({ length: Math.ceil(steps.length / pageSize) }, (_, n) =>
          <option value={n * pageSize} key={n}>{n + 1}</option>)}
      </select></label>
      <PanelKey disabled={start + pageSize >= steps.length} onPress={() => setOffset(start + pageSize)}>Next steps</PanelKey>
    </div>}
  </>;
}
