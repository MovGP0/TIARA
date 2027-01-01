import { useState } from "react";
import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import type { Spectrum, SpectrumSettings, TraceMath, TraceMode } from "../spectrumTypes";

const colors = ["#ffda64", "#72ddff", "#ebbaff", "#96f2cc"];
const modes: Record<TraceMode, string> = {
  live: "Live", maxHold: "Max hold", minHold: "Min hold", videoAverage: "Video average",
  powerAverage: "Power average", freeze: "Freeze", blank: "Blank",
};
const averaging = (mode: TraceMode) => mode === "videoAverage" || mode === "powerAverage";

type Change = (next: Partial<SpectrumSettings>) => void;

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
  const math = settings.math ?? {kind: "off"};
  type TraceCommand = {type:"select"; value:number} | {type:"mode"; value:TraceMode}
    | {type:"a" | "b"; value:string} | {type:"operation"; value: TraceMath["kind"]};
  function dispatch(cmd: TraceCommand)
  {
    switch (cmd.type) {
      case "select": return select(cmd.value);
      case "mode": return update(cmd.value);
      case "operation": {
        const a = math.kind === "off" ? 1 : math.a;
        const kind = cmd.value;
        return change({ math: kind === "difference" ? { kind, a, b: 2 } : kind === "offset" ? { kind, a, db: 0 } : { kind: "off" } });
      }
      case "a": if (math.kind !== "off") { change({math: {...math, a: Number(cmd.value)}}); } break;
      case "b": if (math.kind === "difference") { change({math: {...math, b: Number(cmd.value)}}); } break;
    }
  }
  return <Rsx view="SpectrumTrace" snapshot={{index:slot, mode, math:math.kind,
    a: math.kind !== "off" ? math.a : null, b: math.kind === "difference" ? math.b : null,
  }} send={dispatch} slots={{
    offset: math.kind === "offset" && <Dial label="Offset (dB)" unit="" min={-300} max={300} coarse={1} fine={0.1}
      value={math.db} onChange={db => change({ math: { ...math, db } })} />,
    count: <label>Average count<input type="number" min={1} max={1000} step={1} key={slot + "/" + counts[slot]}
        defaultValue={counts[slot]} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
        onBlur={event =>
        {
          const field = event.target;
          if (!Number.isInteger(field.valueAsNumber) || !field.validity.valid) { field.value = String(counts[slot]); return; }
          const averages: [number, number, number] = [...counts];
          averages[slot] = field.valueAsNumber;
          change({ averages });
        }} /></label>,
  }} />;
}

export function traceLayers(panel?: Spectrum)
{
  return [panel?.trace, panel?.secondary?.[0], panel?.secondary?.[1], panel?.mathTrace].map((trace, i) =>
    ({ trace, name: i === 3 ? "Math" : "T" + (i + 1), color: colors[i] }));
}

export function traceLegend({ panel, unit }: { panel: Spectrum; unit: string })
{
  const { trace, secondary, math, averages } = panel.settings;
  const types = [trace, ...(secondary ?? [])];
  if (trace === "live" && types.slice(1).every(t => t === "blank") && (!math || math.kind === "off")) { return null; }
  return traceLayers(panel).map(({ name, color, trace: data }, i) =>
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
      return {color, label: name + " · " + label,
        level: peak ? (peak.dbm === null ? "—" : readingText(peak.frequencyHz, "Hz") + " · " + Number(peak.dbm.toFixed(3)) + " " + suffix)
          : i === 3 ? "Awaiting sources" : mode === "freeze" ? "Empty · select Live first" : "Awaiting sweep"};
    });
}
