import { useState } from "react";
import { LoadField, rangeFor } from "../LoadField";
import { Rsx } from "../Rsx";

import type { LoadProgram, Step, StepList } from "../loadTypes";
import type { LoadSettings } from "../powerTypes";

export const continuous: LoadProgram = { kind: "continuous", trigger: "manual", fallAmperesPerSecond: null, list: null };

export function initialList(s: LoadSettings): StepList
{
  const value = { cc: s.amperes, cv: s.volts, cr: s.ohms, cp: s.watts }[s.mode];
  const step = { value, dwellSeconds: 1, slewAmperesPerSecond: s.mode === "cc" ? s.slewAmperesPerSecond : null };
  return { cycles: 1, end: "off", steps: [step, { ...step }] };
}

type ListCommand = { type: "PageCommand"; offset: number } | { type: "HoldCommand"; hold: boolean }
  | { type: "RepeatCommand"; repeat: boolean };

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
  function send(command: ListCommand)
  {
    switch (command.type)
    {
      case "PageCommand": setOffset(command.offset); break;
      case "HoldCommand": change({ ...list, end: command.hold ? "hold" : "off" }); break;
      case "RepeatCommand": change({ ...list, cycles: command.repeat ? null : 1 });
    }
  }
  const rows = steps.slice(start, start + pageSize).map((step, i) =>
  {
    const index = start + i;
    const edit = (patch: Partial<Step>) =>
      change({ ...list, steps: steps.map((row, n) => n === index ? { ...row, ...patch } : row) });
    const name = "Step " + (index + 1);
    return ["step" + index, <>
          <LoadField compact label={name + " value"} min={min} max={max} unit={unit} value={step.value}
            change={value => edit({ value })} />
          <LoadField compact label={name + " dwell"} min={50e-6} max={3600} unit="s" value={step.dwellSeconds}
            change={dwellSeconds => edit({ dwellSeconds })} />
          {cc && <LoadField compact label={name + " slew"} min={1000} max={2500000} unit="A/s"
            value={step.slewAmperesPerSecond ?? settings.slewAmperesPerSecond}
            change={slewAmperesPerSecond => edit({ slewAmperesPerSecond })} />}
    </>];
  });
  return <Rsx view="LoadList" snapshot={{ cc, unit, start, pageSize, count: steps.length, end: list.end,
    repeat: list.cycles == null }} send={send} slots={{
      ...Object.fromEntries(rows),
      steps: <LoadField label="Steps" min={2} max={512} value={steps.length} change={resize} />,
      cycles: list.cycles != null && <LoadField label="Cycles" min={1} max={99999} value={list.cycles}
        change={cycles => change({ ...list, cycles })} />,
    }} />;
}
