import { useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { Spectrum, SpectrumSettings, TraceMath, TraceMode } from "./spectrumTypes";

const colors = ["#ffda64", "#72ddff", "#ebbaff", "#96f2cc"];
const modes: Record<TraceMode, string> = {
  live: "Live", maxHold: "Max hold", minHold: "Min hold", videoAverage: "Video average",
  powerAverage: "Power average", freeze: "Freeze", blank: "Blank",
};
const averaging = (mode: TraceMode) => mode === "videoAverage" || mode === "powerAverage";

type Change = (next: Partial<SpectrumSettings>) => void;

function MathControls({ math, change }: { math: TraceMath; change: Change })
{
  const a = math.kind === "off" ? 1 : math.a;
  function source(name: "A" | "B", selected: number)
  {
    return <label>Trace {name}<select value={selected} onChange={event =>
    {
      const n = Number(event.target.value);
      if (math.kind === "difference") { change({ math: name === "A" ? { ...math, a: n } : { ...math, b: n } }); }
      if (math.kind === "offset") { change({ math: { ...math, a: n } }); }
    }}>{[1, 2, 3].map(n => <option key={n} value={n}>T{n}</option>)}</select></label>;
  }
  return <>
    <label>Operation<select value={math.kind} onChange={event =>
    {
      const kind = event.target.value;
      change({ math: kind === "difference" ? { kind, a, b: 2 } : kind === "offset" ? { kind, a, db: 0 } : { kind: "off" } });
    }}>
      <option value="off">Off</option>
      <option value="difference">A − B</option>
      <option value="offset">A + offset</option>
    </select></label>
    {math.kind !== "off" && <div className="bench-pair">
      {source("A", a)}{math.kind === "difference" && source("B", math.b)}
    </div>}
    {math.kind === "offset" && <Dial label="Offset (dB)" unit="" min={-300} max={300} coarse={1} fine={0.1}
      value={math.db} onChange={db => change({ math: { ...math, db } })} />}
    <small>Differences compare the same display positions in dB. Use a negative offset to subtract.</small>
  </>;
}

export function TraceControls({ settings, change }: { settings: SpectrumSettings; change: Change })
{
  const [slot, select] = useState(0);
  const secondary = settings.secondary ?? ["blank", "blank"];
  const mode = slot === 0 ? settings.trace : secondary[slot - 1];
  const counts = settings.averages ?? [100, 100, 100];
  function update(next: TraceMode)
  {
    if (slot === 0) { change({ trace: next }); }
    else { change({ secondary: slot === 1 ? [next, secondary[1]] : [secondary[0], next] }); }
  }
  return <>
    <div className="bench-keys" role="group" aria-label="Select trace">
      {["T1", "T2", "T3", "Math"].map((name, i) => <PanelKey key={name}
        pressed={i === slot} onPress={() => select(i)}>{name}</PanelKey>)}
    </div>
    {slot === 3 ? <MathControls math={settings.math ?? { kind: "off" }} change={change} /> : <>
      <label>Trace type<select value={mode} onChange={event => update(event.target.value as TraceMode)}>
        {Object.entries(modes).map(([id, name]) => <option key={id} value={id}>{name}</option>)}
      </select></label>
      {averaging(mode) && <label>Average count<input type="number" min={1} max={1000} step={1} key={slot + "/" + counts[slot]}
        defaultValue={counts[slot]} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
        onBlur={event =>
        {
          const field = event.target;
          if (!Number.isInteger(field.valueAsNumber) || !field.validity.valid) { field.value = String(counts[slot]); return; }
          const averages: [number, number, number] = [...counts];
          averages[slot] = field.valueAsNumber;
          change({ averages });
        }} /></label>}
      {slot === 0 && <PanelKey pressed={mode === "maxHold"}
        onPress={() => update(mode === "maxHold" ? "live" : "maxHold")}>Max hold</PanelKey>}
      <small>Markers and limits follow T1. All three traces share the detector, RBW and VBW.</small>
    </>}
  </>;
}

export function traceLayers(panel?: Spectrum)
{
  return [panel?.trace, panel?.secondary?.[0], panel?.secondary?.[1], panel?.mathTrace].map((trace, i) =>
    ({ trace, name: i === 3 ? "Math" : "T" + (i + 1), color: colors[i] }));
}

export function TraceLegend({ panel, unit }: { panel: Spectrum; unit: string })
{
  const { trace, secondary, math, averages } = panel.settings;
  const types = [trace, ...(secondary ?? [])];
  if (trace === "live" && types.slice(1).every(t => t === "blank") && (!math || math.kind === "off")) { return null; }
  return <section aria-label="Trace levels">
    {traceLayers(panel).map(({ name, color, trace: data }, i) =>
    {
      const mode = types[i];
      let label;
      let suffix = unit;
      if (i === 3)
      {
        if (!math || math.kind === "off") { return null; }
        if (math.kind === "difference") { label = "T" + math.a + " − T" + math.b; suffix = "dB"; }
        else { label = "T" + math.a + (math.db < 0 ? " − " : " + ") + Math.abs(math.db) + " dB"; }
      }
      else
      {
        if (!mode || mode === "blank") { return null; }
        label = modes[mode] + (averaging(mode) ? " " + (panel.averageCounts?.[i] ?? 0) + "/" + (averages?.[i] ?? 100) : "");
      }
      const peak = data?.peak;
      return <div key={name} className="receiver-row" style={{ color }}>
        <span>{name} · {label}</span>
        <span>{peak ? (peak.dbm === null ? "—" : readingText(peak.frequencyHz, "Hz") + " · " + Number(peak.dbm.toFixed(3)) + " " + suffix)
          : i === 3 ? "Awaiting sources" : mode === "freeze" ? "Empty · select Live first" : "Awaiting sweep"}</span>
      </div>;
    })}
  </section>;
}
