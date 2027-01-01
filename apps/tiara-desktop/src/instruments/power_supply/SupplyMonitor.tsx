import { useEffect, useRef, useState } from "react";
import { LoadField } from "../LoadField";
import { Rsx } from "../Rsx";
import { quantity, readingText } from "../controls/units";
import type { PowerReading, SupplySettings } from "../powerTypes";
import "./supply-monitor.css";

type Condition = { comparison: "above" | "below" | "off"; value: number };
type Join = "and" | "or";
type Response = { warning: boolean; beeper: boolean; outputOff: boolean };
export interface Monitor
{
  enabled: boolean;
  voltage: Condition;
  current: Condition;
  power: Condition;
  afterVoltage: Join;
  afterCurrent: Join;
  response: Response;
}
export interface MonitorStatus extends Response { reading: PowerReading | null }

function defaults(rating: number): Monitor
{
  return {
    enabled: false,
    voltage: { comparison: "above", value: rating / 2 },
    current: { comparison: "off", value: 1.5 },
    power: { comparison: "off", value: rating * 0.75 },
    afterVoltage: "and", afterCurrent: "and",
    response: { warning: true, beeper: true, outputOff: true },
  };
}

const terms = [
  ["voltage", "Voltage", "V", "afterVoltage"],
  ["current", "Current", "A", "afterCurrent"],
  ["power", "Power", "W", null],
] as const;

function expression(rule: Monitor)
{
  const groups: string[][] = [[]];
  for (const [field, label, unit, join] of terms)
  {
    const { comparison, value } = rule[field];
    if (comparison === "off") { continue; }
    groups[groups.length - 1].push(label + (comparison === "above" ? " > " : " < ") + quantity(value, unit));
    if (join && rule[join] === "or") { groups.push([]); }
  }
  const active = groups.filter(group => group.length);
  return active.map(group => group.length > 1 && active.length > 1 ? "(" + group.join(" AND ") + ")" :
    group.join(" AND ")).join(" OR ");
}

type MonitorCommand =
  | { type: "ToggleMonitorCommand" }
  | { type: "CompareCommand"; index: number; comparison: Condition["comparison"] }
  | { type: "JoinCommand"; index: number; join: Join }
  | { type: "ResponseCommand"; key: keyof Response; enabled: boolean };

export function SupplyMonitor({ settings, selected, disabled, update }: {
  settings: SupplySettings; selected: number; disabled: boolean; update: (next: SupplySettings) => void;
})
{
  const form = useRef<HTMLDivElement>(null);
  const rating = selected === 2 ? 5 : 30;
  const monitors = settings.monitors ?? [null, null, null];
  const rule = monitors[selected] ?? defaults(rating);
  const summary = expression(rule);
  const ready = !!summary && Object.values(rule.response).some(value => value);
  const change = (patch: Partial<Monitor>) => update({ ...settings,
    monitors: monitors.map((m, i) => i === selected ? { ...rule, ...patch } : m) });
  function toggle()
  {
    const invalid = form.current?.querySelector<HTMLInputElement>("input[aria-invalid=true]");
    if (invalid && !rule.enabled) { invalid.focus(); return; }
    change({ enabled: !rule.enabled });
  }
  function dispatch(command: MonitorCommand) {
    switch (command.type) {
      case "ToggleMonitorCommand": return toggle();
      case "CompareCommand": {
        const [key] = terms[command.index];
        return change({ [key]: { ...rule[key], comparison: command.comparison } });
      }
      case "JoinCommand": {
        const join = terms[command.index][3];
        if (join) { change({ [join]: command.join }); }
        return;
      }
      case "ResponseCommand": return change({ response: { ...rule.response, [command.key]: command.enabled } });
    }
  }
  const maximum = { voltage: rating, current: 3, power: 3 * rating };
  const rows = terms.map(([key, title, , join], index) => ({
    key, title, comparison: rule[key].comparison, join: join ? rule[join] : null,
    linked: rule[key].comparison !== "off" && terms.slice(index + 1).some(([field]) => rule[field].comparison !== "off"),
  }));
  const slots = Object.fromEntries(terms.map(([key, title, unit]) => [key,
    <LoadField label={title + " threshold"} value={rule[key].value} unit={unit} min={0} max={maximum[key]}
      change={value => change({ [key]: { ...rule[key], value } })} />]));
  return <div ref={form} style={{ display: "contents" }}>
    <Rsx view="SupplyMonitor" send={dispatch} slots={slots} snapshot={{
      channel: selected + 1, enabled: rule.enabled, response: rule.response, disabled, ready, rows, summary,
    }} />
  </div>;
}

// Mount once per matching interval, so successive samples do not replay a beep.
function MonitorAlert({ status, channel }: { status: MonitorStatus; channel: number })
{
  const [unavailable, setUnavailable] = useState(false);
  useEffect(() =>
  {
    if (!status.beeper) { return; }
    let audio: AudioContext | undefined;
    try
    {
      const context = new AudioContext();
      audio = context;
      if (context.state === "suspended") { void context.resume().catch(() => setUnavailable(true)); }
      const beep = context.createOscillator();
      const gain = context.createGain();
      const now = context.currentTime;
      beep.frequency.value = 1000;
      gain.gain.setValueAtTime(0, now);
      gain.gain.linearRampToValueAtTime(0.08, now + 0.005);
      gain.gain.linearRampToValueAtTime(0, now + 0.12);
      beep.connect(gain).connect(context.destination);
      beep.onended = () => { if (context.state !== "closed") { void context.close(); } };
      beep.start(now);
      beep.stop(now + 0.13);
    }
    catch { setUnavailable(true); }
    return () => { if (audio && audio.state !== "closed") { void audio.close(); } };
  }, [status.beeper]);
  const { reading, outputOff, warning } = status;
  if (!reading || (!warning && !outputOff && !unavailable)) { return null; }
  const event = reading.trip ? reading.trip.toUpperCase() + " trip" : outputOff ? "Output off" : "Warning";
  const values = [readingText(reading.volts, "V"), readingText(reading.amperes, "A"), readingText(reading.watts, "W")];
  return <Rsx view="SupplyAlert" snapshot={{ warning, channel, event, unavailable, values }} />;
}

export function MonitorAlerts({ monitors }: { monitors?: MonitorStatus[] })
{
  return <>{monitors?.map((status, i) => status.reading && <MonitorAlert key={i} channel={i + 1} status={status} />)}</>;
}
