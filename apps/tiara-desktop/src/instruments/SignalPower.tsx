import { useState } from "react";
import { readingText } from "./controls/units";
import type { ChangeSignal } from "./SignalControls";
import { HistoryMap, NumberInput, Spectrum } from "./SignalInspection";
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
  return <div className="receiver-screen sa-power">
    <div className="bench-pair">
      <label>Power view<select value={view} onChange={event => setView(event.target.value)}>
        <option value="power">Power vs time</option><option value="spectrum">Power + spectrum</option>
        <option value="spectrogram">Power + spectrogram</option>
      </select></label>
      <NumberInput label="Reference impedance (Ω)" min={Number.MIN_VALUE} step="any"
        value={panel.settings.impedanceOhms ?? 50} commit={impedanceOhms => change({ impedanceOhms })} />
    </div>
    {inspection && band && row && power && row.atPs === power.atPs ? <>
      <Timeline memory={inspection} inspect={inspect} />
      <div className="sa-power-values">
        <b>{power.watts === null ? "Out of range" : readingText(power.watts, "W")}</b>
        <strong>{power.dbm === null ? "−∞" : Number(power.dbm.toFixed(3))} dBm</strong>
        <span>{power.joules === null ? "Energy out of range" : readingText(power.joules, "J")}</span>
        {row.windowRmsVolts != null && <span>{readingText(row.windowRmsVolts, "V")} RMS</span>}
      </div>
      <div className="bench-pair">
        <NumberInput label="Trace number" value={inspection.selected} min={1} max={inspection.history.length}
          commit={trace => inspect({ trace })} />
        <NumberInput label="Trace time (s)" value={row.atPs / 1e12} step="any" min={0} max={Number.MAX_SAFE_INTEGER / 1e12}
          commit={seconds => inspect({ timePs: Math.round(seconds * 1e12) })} />
      </div>
      {view === "spectrogram" && <HistoryMap memory={inspection} inspect={inspect} />}
      {view !== "power" && <Spectrum band={band} data={row.rmsVolts} />}
    </> : <p>Acquire a signal to measure average power.</p>}
    <small>Full-band RMS² / R, including DC. The reference resistance does not load the circuit.</small>
  </div>;
}
