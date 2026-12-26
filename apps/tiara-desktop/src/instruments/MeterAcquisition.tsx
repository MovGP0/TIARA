import { useState } from "react";
import type { MeterTrigger, MultimeterSettings } from "./preferenceTypes";
import type { BenchMeter } from "./types";
import { PanelKey } from "./controls/PanelControls";

type Mode = MultimeterSettings["mode"];
const electrical: Mode[] = ["dcVolts", "dcAmperes", "acVolts", "acAmperes"];
const counters: Mode[] = ["frequency", "period"];

export function secondaries(mode: Mode): Mode[]
{
  if (mode === "dcVolts" || mode === "dcAmperes") { return electrical; }
  if (mode === "acVolts" || mode === "acAmperes") { return [...electrical, ...counters]; }
  if (counters.includes(mode)) { return ["acVolts", ...counters]; }
  return ["resistance", "kelvin", "capacitance"].includes(mode) ? [mode] : [];
}

const minimum = { fast: 8, middle: 50, slow: 400 };
const initial: MeterTrigger = { speed: "slow", intervalMs: 400 };

function Integer({ label, min, value, save }: {
  label: string; min: number; value: number; save: (value: number) => void;
})
{
  const [draft, edit] = useState(String(value));
  return <label>{label}
    <input type="number" step={1} min={min} max={2000} value={draft}
      onChange={event => edit(event.target.value)}
      onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
      onBlur={event =>
      {
        const input = event.currentTarget;
        if (!input.validity.valid || !Number.isInteger(input.valueAsNumber)) { edit(String(value)); return; }
        save(input.valueAsNumber);
      }}/>
  </label>;
}

export function MeterAcquisition({ meter, settings, change, trigger }: {
  meter?: BenchMeter; settings: MultimeterSettings; change: (next: MeterTrigger) => void; trigger: (arm: boolean) => void;
})
{
  const config = settings.trigger ?? initial;
  const { count, speed, intervalMs } = config;
  const state = meter?.schedule;
  const running = !!count && !!state?.armed;
  const done = state?.completed ?? 0;
  const status = running ? "Running" : done === count ? "Complete" : done ? "Cancelled" : "Ready";
  return <details className="dmm-trigger" open={count ? true : undefined}>
    <summary>Trigger · {count ? "Single" : "Auto"} · {speed} · {intervalMs} ms
      {count ? " · " + done + "/" + count : ""}</summary>
    <fieldset className="dmm-footer" disabled={meter?.held || running}>
      <label>Trigger mode<select value={count ? "single" : "auto"}
        onChange={event => change({ ...config, count: event.target.value === "auto" ? undefined : 1 })}>
        <option value="auto">Auto</option><option value="single">Single</option>
      </select></label>
      <label>Speed<select value={speed} onChange={event =>
      {
        const next = event.target.value as MeterTrigger["speed"];
        change({ ...config, speed: next, intervalMs: minimum[next] });
      }}>
        <option value="fast">Fast</option><option value="middle">Middle</option><option value="slow">Slow</option>
      </select></label>
      <Integer key={speed + intervalMs} min={minimum[speed]} label="Interval (ms)" value={intervalMs}
        save={value => change({ ...config, intervalMs: value })}/>
      {count && <Integer key={"count" + count} min={1} label="Readings" value={count}
        save={value => change({ ...config, count: value })}/>}
    </fieldset>
    {count && <div className="dmm-footer">
      <small aria-live="polite">{state ? status + " · " + done + " of " + count : "Connect the meter"}</small>
      <PanelKey disabled={!state || (!running && !!meter?.held)} onPress={() => trigger(!running)}>
        {running ? "Cancel burst" : done ? "Rearm" : "Trigger"}
      </PanelKey>
    </div>}
  </details>;
}
