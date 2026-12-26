import { useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import type { LogicChannel, LogicSettings, LogicTiming } from "./digitalTypes";
import { LogicWord } from "./logicControls";
import { conditions, names } from "./serialTypes";

type Props = { settings: LogicSettings; change: (patch: Partial<LogicSettings>) => void };
type Trigger = LogicSettings["trigger"];

export function LogicBank({ settings, selected, voltage, change }: Props & { selected: number; voltage: boolean })
{
  const [target, setTarget] = useState("all");
  const bank = selected < 8 ? "D0–D7" : "D8–D15";
  const member = (lane: LogicChannel, i: number) => target === "all" ||
    (target === "lower" && i < 8) || (target === "upper" && i >= 8) || lane.group === Number(target);
  const apply = (patch: Partial<LogicChannel>) =>
    change({ channels: settings.channels.map((lane, i) => member(lane, i) ? { ...lane, ...patch } : lane) });
  const grouped = settings.channels.some((lane, i) => member(lane, i) && lane.group);
  const threshold = (thresholdVolts: number, single: boolean) => change({
    channels: settings.channels.map((lane, i) =>
      (single ? selected === i : (selected < 8) === (i < 8)) ? { ...lane, thresholdVolts } : lane),
  });
  return <>
    {voltage ? <>
      <Dial key={selected} label="Threshold" unit="V" min={-10} max={10}
        value={settings.channels[selected].thresholdVolts} coarse={0.1} fine={0.01}
        onChange={v => threshold(v, true)} />
      <small>{bank} presets · High above threshold</small>
      <div className="logic-pair">
        <PanelKey onPress={() => threshold(1.4, false)}>TTL 1.4 V</PanelKey>
        <PanelKey onPress={() => threshold(1.65, false)}>CMOS 1.65 V</PanelKey>
      </div>
    </> : <small>Thresholds do not apply to digital events.</small>}
    <label>Lane selection<select value={target} onChange={event => setTarget(event.target.value)}>
      <option value="all">All inputs</option>
      <option value="lower">D0–D7</option>
      <option value="upper">D8–D15</option>
      {[1, 2, 3, 4].map(group => <option key={group} value={group}>Bus {group}</option>)}
    </select></label>
    <div className="logic-actions">
      <PanelKey disabled={!settings.channels.some(member)} onPress={() => apply({ enabled: true })}>Show</PanelKey>
      <PanelKey disabled={!settings.channels.some(member)} onPress={() => apply({ enabled: false })}>Hide</PanelKey>
      <PanelKey disabled={!grouped} onPress={() => apply({ group: 0 })}>Ungroup</PanelKey>
    </div>
  </>;
}

const kinds: Record<Trigger["kind"], string> = {
  auto: "Auto", rising: "Rising", falling: "Falling", pattern: "Pattern", patternEdge: "Edge in pattern",
  pulse: "Pulse width", duration: "Duration", timeout: "Timeout", nthEdge: "Nth edge", delay: "Delay",
  setup: "Setup", hold: "Hold", setupHold: "Setup / hold",
};

const defaults: LogicTiming = {
  falling: false, second: 1, secondFalling: false, comparison: "greater", lowerPs: 100000, upperPs: 500000, count: 2,
};

export function LogicTrigger({ settings, connected, change }: Props & { connected: number[] })
{
  if (settings.serial && settings.serial.on !== "observe")
  {
    const { bus, on } = settings.serial;
    return <small>Serial trigger · {names[bus.protocol]} · {conditions[on]}. Select Decode only to restore the lane trigger.</small>;
  }
  const { trigger } = settings;
  const { kind, source, pattern, timing = defaults } = trigger;
  const check = kind === "setup" || kind === "hold" || kind === "setupHold";
  const pair = check || kind === "delay";
  const compare = kind === "pulse" || kind === "duration" || kind === "delay";
  const range = timing.comparison === "inside" || timing.comparison === "outside";
  const word = kind === "pattern" || kind === "duration" || kind === "patternEdge";
  const timed = compare || check || kind === "timeout" || kind === "nthEdge";
  function edit(patch: Partial<Trigger>)
  {
    const next = { ...trigger, ...patch };
    if ((next.kind === "pattern" || next.kind === "duration") && /^-+$/.test(next.pattern))
    {
      const bit = connected.find(i => settings.channels[i].enabled) ?? next.source;
      next.pattern = "-".repeat(bit) + "1" + "-".repeat(15 - bit);
    }
    const limits = { ...(next.timing ?? defaults) };
    if (limits.second === next.source) { limits.second = next.source === 0 ? 1 : 0; }
    if (["pulse", "duration", "delay"].includes(next.kind) && ["inside", "outside"].includes(limits.comparison)
      && limits.lowerPs >= limits.upperPs) { limits.upperPs = limits.lowerPs + 1; }
    change({ trigger: { ...next, timing: limits } });
  }
  const update = (patch: Partial<LogicTiming>) => edit({ timing: { ...timing, ...patch } });
  const lanes = settings.channels.map((_, i) => <option key={i} value={i}>D{i}</option>);
  function direction(second = false)
  {
    const key = second ? "secondFalling" : "falling";
    return <label>{kind === "pulse" ? "Polarity" : second ? "Edge B" : "Edge"}
      <select value={timing[key] ? "falling" : "rising"}
        onChange={event => update({ [key]: event.target.value === "falling" })}>
        <option value="rising">{kind === "pulse" ? "Positive" : "Rising"}</option>
        <option value="falling">{kind === "pulse" ? "Negative" : "Falling"}</option>
      </select>
    </label>;
  }
  function limit(label: string, key: "lowerPs" | "upperPs")
  {
    return <Dial key={key} label={label} unit="s" min={compare && range && key === "upperPs" ?
      (timing.lowerPs + 1) / 1e12 : 1e-12} max={compare && range && key === "lowerPs" ? (timing.upperPs - 1) / 1e12 : 1000} value={timing[key] / 1e12}
      logarithmic coarse={2} fine={1.05} onChange={seconds => update({ [key]: Math.round(seconds * 1e12) })} />;
  }
  return <>
    <div className="logic-pair logic-trigger-fields">
      <label>Trigger<select value={kind} onChange={event => edit({ kind: event.target.value as Trigger["kind"] })}>
        {Object.entries(kinds).map(([id, title]) => <option key={id} value={id}>{title}</option>)}
      </select></label>
      <label>{check ? "Clock" : pair ? "Source A" : "Source"}
        <select value={source} disabled={kind === "auto" || kind === "pattern" || kind === "duration"}
          onChange={event => edit({ source: Number(event.target.value) })}>{lanes}</select>
      </label>
    </div>
    {word && <LogicWord wildcard allowEmpty={kind === "patternEdge"} label="D0 to D15 · - matches any" length={16} bits={pattern}
      change={value => edit({ pattern: value })} />}
    {kind === "patternEdge" && <small>The edge replaces the D{source} pattern bit.</small>}
    {pair && <label>{check ? "Data" : "Source B"}<select value={timing.second}
      onChange={event => update({ second: Number(event.target.value) })}>{lanes.filter((_, i) => i !== source)}</select></label>}
    {(kind === "patternEdge" || timed && kind !== "duration") &&
      <div className="logic-pair">{direction()}{kind === "delay" && direction(true)}</div>}
    {compare && <label>Condition<select value={timing.comparison}
      onChange={event => update({ comparison: event.target.value as LogicTiming["comparison"] })}>
      <option value="greater">Greater than</option><option value="less">Less than</option>
      <option value="inside">Inside range</option><option value="outside">Outside range</option>
    </select></label>}
    {timed && kind !== "hold" && limit(check ? "Setup time" : kind === "nthEdge" ? "Idle time" :
      kind === "timeout" ? "Timeout" : range ? "Lower limit" : "Time limit", "lowerPs")}
    {(compare && range || kind === "hold" || kind === "setupHold") && limit(check ? "Hold time" : "Upper limit", "upperPs")}
    {kind === "nthEdge" && <label>Edge count<input type="number" min={1} max={65535}
      key={timing.count} defaultValue={timing.count} onBlur={event =>
      {
        if (event.target.value && event.target.validity.valid) { update({ count: event.target.valueAsNumber }); }
        else { event.target.value = String(timing.count); }
      }} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }} /></label>}
  </>;
}
