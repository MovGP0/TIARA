import { useState } from "react";
import { useUnit } from "./DeviceContext";
import { PanelKey } from "./controls/PanelControls";
import { tickPs, tickReading, type Tick } from "./powerClock";
import type { SupplySettings } from "./powerTypes";
import { connections, type Leads } from "./InstrumentLeads";

type Input = { direction: "input"; channels: boolean[]; edge: "rising" | "falling" | "high" | "low"; response: "on" | "off" | "toggle" };
type Measured = { kind: "measured"; quantity: "voltage" | "current" | "power"; comparison: "below" | "equal" | "above"; value: number };
type Output = { direction: "output"; channel: number; condition: { kind: "on" | "off" | "auto" } | Measured;
  negative: boolean; square: null | { seconds: number; duty: number } };
export type TriggerLine = Input | Output;
export interface TriggerStatus
{
  connected: boolean; high: boolean | null; nextPs: Tick | null;
  trace: { atPs: Tick; high: boolean }[];
}

const lines = [0, 1, 2, 3];
const names = ["Rising", "Falling", "High", "Low"];
const channels = [1, 2, 3];

export function useDigitalLeads(nodes: ReturnType<typeof connections>)
{
  const [ports, set] = useState(["", "", "", "", "ground"]);
  const unit = useUnit();
  const pin = (index: number) => !unit ? ports[index] : unit.connected[6 + index] && unit.part.pins[6 + index]
    ? "pin/" + unit.part.id + "/" + unit.part.pins[6 + index].name : "";
  const leads: Leads[] = lines.map(i => ({ positive: pin(i), reference: pin(4) }));
  function lead(index: number, label: string)
  {
    if (unit) { return <span className="vi-port">{label} · {pin(index) ? "Connected" : "Open"}</span>; }
    return <label>{label}<select value={ports[index]} onChange={event => set(ports.map((p, i) => i === index ? event.target.value : p))}>
      <option value="">Disconnected</option>
      {[...nodes].map(([id, node]) => <option key={id} value={id}>{node.label}</option>)}
    </select></label>;
  }
  return { leads, lead, legacy: !!unit && unit.part.pins.length === 6 };
}

export type DigitalLeads = ReturnType<typeof useDigitalLeads>;

function InputSetup({ line, set }: { line: Input; set: (line: Input) => void })
{
  return <>
    <div className="power-keys">
      {channels.map(n => <PanelKey key={n} pressed={line.channels[n - 1]} onPress={() =>
        set({ ...line, channels: line.channels.map((on, i) => i === n - 1 ? !on : on) })}>Control CH{n}</PanelKey>)}
    </div>
    <div className="trigger-fields">
      <label>Input condition<select value={line.edge} onChange={event => set({ ...line, edge: event.target.value as Input["edge"] })}>
        {names.map(name => <option key={name} value={name.toLowerCase()}>{name}</option>)}
      </select></label>
      <label>Response<select value={line.response} onChange={event => set({ ...line, response: event.target.value as Input["response"] })}>
        <option value="on">Output on</option><option value="off">Output off</option><option value="toggle">Toggle</option>
      </select></label>
    </div>
    <small>Low 0–0.8 V · High 2.5–3.3 V · A level fires once on entry.</small>
  </>;
}

function OutputSetup({ line, set }: { line: Output; set: (line: Output) => void })
{
  const { condition, square } = line;
  return <>
    <div className="trigger-fields">
      <label>Source channel<select value={line.channel} onChange={event => set({ ...line, channel: Number(event.target.value) })}>
        {channels.map(n => <option key={n} value={n}>CH{n}</option>)}
      </select></label>
      <label>Output condition<select value={condition.kind === "measured" ? condition.quantity : condition.kind} onChange={event =>
      {
        const value = event.target.value;
        set({ ...line, condition: value === "on" || value === "off" || value === "auto" ? { kind: value } :
          { kind: "measured", quantity: value as Measured["quantity"], comparison: "above", value: 0 } });
      }}>
        <option value="on">Output on</option><option value="off">Output off</option>
        <option value="voltage">Voltage</option><option value="current">Current</option>
        <option value="power">Power</option><option value="auto">Auto</option>
      </select></label>
      {condition.kind === "measured" && <>
        <label>Comparison<select value={condition.comparison} onChange={event =>
          set({ ...line, condition: { ...condition, comparison: event.target.value as Measured["comparison"] } })}>
          <option value="above">Above</option><option value="equal">Equal</option><option value="below">Below</option>
        </select></label>
        <label>Threshold ({{ voltage: "V", current: "A", power: "W" }[condition.quantity]})
          <input type="number" step="any" min={0} required value={condition.value} onChange={event =>
            set({ ...line, condition: { ...condition, value: Number(event.target.value) } })} /></label>
      </>}
      <label>Signal<select value={square ? "square" : "level"} onChange={event =>
        set({ ...line, square: event.target.value === "level" ? null : { seconds: 0.001, duty: 0.5 } })}>
        <option value="level">Level</option><option value="square">Square</option>
      </select></label>
      <label>Polarity<select value={line.negative ? "negative" : "positive"} onChange={event =>
        set({ ...line, negative: event.target.value === "negative" })}>
        <option value="positive">Positive</option><option value="negative">Negative</option>
      </select></label>
      {square && <>
        <label>Period (ms)<input type="number" min={0.1} max={2500} step="any" required value={square.seconds * 1000}
          onChange={event => set({ ...line, square: { ...square, seconds: Number(event.target.value) / 1000 } })} /></label>
        <label>Duty (%)<input type="number" min={10} max={90} step="any" required value={square.duty * 100}
          onChange={event => set({ ...line, square: { ...square, duty: Number(event.target.value) / 100 } })} /></label>
      </>}
    </div>
    <small>0 / 3.3 V output · Square period 0.1–2500 ms · Duty 10–90%</small>
  </>;
}

function TriggerTrace({ status }: { status?: TriggerStatus })
{
  if (!status?.trace.length) { return null; }
  const last = status.trace.at(-1)!;
  const start = tickPs(status.trace[0].atPs);
  const span = Number(tickPs(status.nextPs ?? last.atPs) - start);
  return <div className="timer-preview">
    <div><span>Last transition · {tickReading(last.atPs)}</span><span>{status.nextPs !== null && "Next · " + tickReading(status.nextPs)}</span></div>
    <svg viewBox="0 0 400 48" preserveAspectRatio="none" aria-label="Digital transitions">
      <path d={"M0 " + (status.trace[0].high ? 8 : 40) + status.trace.slice(1).map(t =>
        " H" + 390 * Number(tickPs(t.atPs) - start) / Math.max(1, span) + " V" + (t.high ? 8 : 40)).join("") + " H400"}
        fill="none" stroke="#76dbff" strokeWidth="2" vectorEffect="non-scaling-stroke" />
    </svg>
  </div>;
}

export function SupplyTrigger({ settings, status, disabled, update, digital }: {
  settings: SupplySettings; status?: TriggerStatus[]; disabled: boolean; update: (next: SupplySettings) => void; digital: DigitalLeads;
})
{
  const [selected, select] = useState(0);
  const [draft, set] = useState<TriggerLine | null>();
  const applied = settings.triggers?.[selected] ?? null;
  const line = draft === undefined ? applied : draft;
  const active = status?.[selected];
  if (digital.legacy) { return <small>Place a new supply to use D0–D3. This supply has only its six original output pins.</small>; }
  return <fieldset className="supply-trigger" disabled={disabled}>
    <div className="power-keys">
      {lines.map(i => <PanelKey key={i} pressed={selected === i} onPress={() => { select(i); set(undefined); }}>D{i}</PanelKey>)}
      <strong className="supply-state">{!active?.connected ? "Unwired" : !applied ? "Disabled" :
        active.high === null ? "Waiting" : active.high ? "High" : "Low"}</strong>
    </div>
    <div className="power-leads">{digital.lead(selected, "D" + selected)}{digital.lead(4, "DGND")}</div>
    <label>Direction<select value={line?.direction ?? "off"} onChange={event => set(event.target.value === "input"
      ? { direction: "input", channels: [true, false, false], edge: "rising", response: "on" }
      : event.target.value === "output"
        ? { direction: "output", channel: 1, condition: { kind: "on" }, negative: false, square: null } : null)}>
      <option value="off">Disabled</option><option value="input">Input</option><option value="output">Output</option>
    </select></label>
    {line?.direction === "input" && <InputSetup line={line} set={set} />}
    {line?.direction === "output" && <OutputSetup line={line} set={set} />}
    <PanelKey disabled={draft === undefined || (line?.direction === "input" && !line.channels.some(Boolean)) ||
      (line?.direction === "output" && (!!line.square && (line.square.seconds < 0.0001 || line.square.seconds > 2.5 ||
        line.square.duty < 0.1 || line.square.duty > 0.9) || line.condition.kind === "measured" && line.condition.value < 0))}
      onPress={() =>
      {
        update({ ...settings, triggers: lines.map(i => i === selected ? line : settings.triggers?.[i] ?? null) });
        set(undefined);
      }}>Apply D{selected}</PanelKey>
    <TriggerTrace status={active} />
  </fieldset>;
}
