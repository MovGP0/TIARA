import { Rsx } from "../Rsx";
import { useState } from "react";
import type { MeterTrigger, MultimeterSettings } from "../preferenceTypes";
import type { BenchMeter } from "../types";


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

export function Integer({ disabled, label, min, value, save }: {
  disabled?: boolean; label: string; min: number; value: number; save: (value: number) => void;
})
{
  const [draft, edit] = useState(String(value));
  return <label>{label}
    <input disabled={disabled} type="number" step={1} min={min} max={2000} value={draft}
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
  type AcquisitionCommand = { type: "BurstCommand" } | { type: "SpeedCommand"; speed: MeterTrigger["speed"] }
    | { type: "SingleCommand"; single: boolean };
  function send(command: AcquisitionCommand)
  {
    switch (command.type)
    {
      case "BurstCommand": trigger(!running); break;
      case "SpeedCommand": change({ ...config, speed: command.speed, intervalMs: minimum[command.speed] }); break;
      case "SingleCommand": change({ ...config, count: command.single ? 1 : undefined });
    }
  }
  return <Rsx view="MeterAcquisition" snapshot={{ count, speed, intervalMs, done, status, running,
    connected: !!state, held: !!meter?.held }} send={send} slots={{
      interval: <Integer key={speed + intervalMs} min={minimum[speed]} label="Interval (ms)" value={intervalMs}
        save={value => change({ ...config, intervalMs: value })}/>,
      count: count && <Integer key={"count" + count} min={1} label="Readings" value={count}
        save={value => change({ ...config, count: value })}/>,
    }} />;
}
