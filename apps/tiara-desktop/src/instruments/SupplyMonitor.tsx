import { useEffect, useRef, useState } from "react";
import { LoadField } from "./LoadField";
import { PanelKey } from "./controls/PanelControls";
import { quantity, readingText } from "./controls/units";
import type { PowerReading, SupplySettings } from "./powerTypes";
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

export function SupplyMonitor({ settings, selected, disabled, update }: {
  settings: SupplySettings; selected: number; disabled: boolean; update: (next: SupplySettings) => void;
})
{
  const form = useRef<HTMLFieldSetElement>(null);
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
  function response(key: keyof Response, name: string)
  {
    return <label><input type="checkbox" checked={rule.response[key]} onChange={event =>
      change({ response: { ...rule.response, [key]: event.target.checked } })} />{name}</label>;
  }
  const maximum = { voltage: rating, current: 3, power: 3 * rating };
  return <section className="supply-monitor" aria-label={"CH" + (selected + 1) + " monitor"}>
    <div className="power-keys">
      <PanelKey pressed={rule.enabled} disabled={disabled || !ready} onPress={toggle}>Monitor on</PanelKey>
      <strong>CH{selected + 1} · {rule.enabled ? "Monitoring" : "Off"}</strong>
      <small>{rule.enabled ? "Switch off to edit" : "Uses measured outputs"}</small>
    </div>
    <fieldset key={selected} ref={form} disabled={disabled || rule.enabled}>
      {terms.map(([key, title, unit, join], index) =>
      {
        const condition = rule[key];
        const linked = condition.comparison !== "off" &&
          terms.slice(index + 1).some(([field]) => rule[field].comparison !== "off");
        return <div key={key} className="monitor-term">
          <label>{title}<select aria-label={title + " comparison"} value={condition.comparison} onChange={event =>
            change({ [key]: { ...condition, comparison: event.target.value as Condition["comparison"] } })}>
            <option value="off">Off</option><option value="above">&gt; Above</option><option value="below">&lt; Below</option>
          </select></label>
          <fieldset disabled={condition.comparison === "off"}>
            <LoadField label={title + " threshold"} value={condition.value} unit={unit} min={0} max={maximum[key]}
              change={value => change({ [key]: { ...condition, value } })} />
          </fieldset>
          {join && <label>Join<select disabled={!linked} aria-label={"After " + key} value={rule[join]}
            onChange={event => change({ [join]: event.target.value as Join })}>
            <option value="and">AND</option><option value="or">OR</option>
          </select></label>}
        </div>;
      })}
      <div className="monitor-rule">{summary || "Select at least one comparison."}</div>
      <div className="monitor-response">
        {response("warning", "Warning")}{response("beeper", "Beeper")}{response("outputOff", "Output off")}
      </div>
      {summary && !ready && <small role="alert">Select at least one response.</small>}
    </fieldset>
  </section>;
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
  return <div className="monitor-alert" role={warning ? "alert" : "status"}>
    <b>CH{channel} monitor · {event}</b>
    <span>{readingText(reading.volts, "V")} · {readingText(reading.amperes, "A")} · {readingText(reading.watts, "W")}</span>
    {unavailable && <small>Monitor sound unavailable</small>}
  </div>;
}

export function MonitorAlerts({ monitors }: { monitors?: MonitorStatus[] })
{
  return <>{monitors?.map((status, i) => status.reading && <MonitorAlert key={i} channel={i + 1} status={status} />)}</>;
}
