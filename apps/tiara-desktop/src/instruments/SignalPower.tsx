import { Rsx } from "./Rsx";
import { useState } from "react";
import { readingText } from "./controls/units";
import type { ChangeSignal } from "./SignalControls";
import { HistoryMap, moveTrace, Spectrum, type TraceCommand } from "./SignalInspection";
import type { Signal, SignalInspect, SignalInspection } from "./signalTypes";

const time = (ps: number) => readingText(ps * 1e-12, "s");

function Timeline({ memory, inspect }: { memory: SignalInspection; inspect: (command: SignalInspect) => void })
{
  const { power, selected, history } = memory;
  const row = history[selected - 1];
  if (!power?.length || !row?.durationPs) { return null; }
  const half = row.durationPs / 2;
  const first = power[power.length - 1].atPs - half;
  const end = power[0].atPs + half;
  const max = Math.max(...power.map(p => p.watts ?? 0));
  return <Rsx view="SignalTimeline" snapshot={{
    first, end, half, at: row.atPs, peak: max, selected, peak_label: readingText(max, "W"),
    window: time(half * 2), start: time(first), time: time(row.atPs), stop: time(end),
    samples: power.map(({atPs, watts}) => ({at: atPs, watts,
      title: watts === null ? "" : time(atPs) + " · " + readingText(watts, "W")})),
  }} send={inspect} />;
}

export function SignalPower({ panel, change, inspect }: {
  panel: Signal; change: ChangeSignal; inspect: (command: SignalInspect) => void;
})
{
  const [view, setView] = useState("spectrogram");
  const { inspection, band } = panel;
  const row = inspection?.history[inspection.selected - 1];
  const power = inspection?.power?.[inspection.selected - 1];
  type Command = TraceCommand | { View: string } | { Impedance: number };
  const ready = inspection && band && row && power && row.atPs === power.atPs;
  return <Rsx view="SignalInspector" snapshot={{
    type: "Power", view, impedance: panel.settings.impedanceOhms ?? 50,
    power: ready ? {
      trace: { index: inspection.selected, count: inspection.history.length, seconds: row.atPs / 1e12 },
      watts: power.watts === null ? "Out of range" : readingText(power.watts, "W"),
      dbm: power.dbm === null ? "−∞" : String(Number(power.dbm.toFixed(3))),
      energy: power.joules === null ? "Energy out of range" : readingText(power.joules, "J"),
      rms: row.windowRmsVolts == null ? null : readingText(row.windowRmsVolts, "V"),
    } : null,
  }} send={(command: Command) => "View" in command ? setView(command.View)
    : "Impedance" in command ? change({ impedanceOhms: command.Impedance }) : inspect(moveTrace(command))}
    slots={ready ? {
      timeline: <Timeline memory={inspection} inspect={inspect} />,
      history: <HistoryMap memory={inspection} inspect={inspect} />,
      spectrum: <Spectrum band={band} data={row.rmsVolts} />,
    } : undefined} />;
}
