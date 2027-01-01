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
  const x = (ps: number) => 1000 * (ps - first) / (end - first);
  const y = (watts: number) => 186 - 172 * (watts / (max || 1));
  return <>
    <div className="receiver-row"><b>Power vs time</b><span>Peak {readingText(max, "W")}</span><strong>Window {time(half * 2)}</strong></div>
    <div className="receiver-grid sa-timeline">
      <svg viewBox="0 0 1000 200" preserveAspectRatio="none" role="img" aria-label="Average power by acquisition time"
        onClick={event =>
        {
          const bounds = event.currentTarget.getBoundingClientRect();
          const fraction = (event.clientX - bounds.left) / bounds.width;
          inspect({ timePs: Math.round(first + (end - first) * fraction) });
        }}>
        <rect className="sa-window" x={x(row.atPs - half)} width={x(row.atPs + half) - x(row.atPs - half)} height={200} />
        {power.map(({ atPs, watts }, i) =>
        {
          if (watts === null) { return null; }
          const prior = power[i + 1];
          return <g key={atPs}>
            {prior?.watts != null && atPs - prior.atPs <= half * 2 &&
              <path d={"M" + x(prior.atPs) + " " + y(prior.watts) + "L" + x(atPs) + " " + y(watts)} />}
            <circle cx={x(atPs)} cy={y(watts)} r={i + 1 === selected ? 8 : 4} data-selected={i + 1 === selected}>
              <title>{time(atPs)} · {readingText(watts, "W")}</title>
            </circle>
          </g>;
        })}
        <line x1={x(row.atPs)} x2={x(row.atPs)} y1={0} y2={200} />
      </svg>
    </div>
    <div className="receiver-row"><span>{time(first)}</span><strong>Trace {selected} · {time(row.atPs)}</strong><span>{time(end)}</span></div>
  </>;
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
