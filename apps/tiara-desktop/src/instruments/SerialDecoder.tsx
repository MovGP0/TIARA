import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import type { LogicCapture, LogicSettings } from "./digitalTypes";
import { bounds, conditions, defaults, details, names, qualifiers, type Bus, type SerialSettings } from "./serialTypes";

type Props = {
  capture?: LogicCapture | null;
  settings: LogicSettings;
  disabled: boolean;
  connected: number[];
  change: (patch: Partial<LogicSettings>) => void;
};

function integer(label: string, value: number, min: number, max: number, save: (next: number) => void)
{
  return <label>{label}<input type="number" step={1} min={min} max={max} key={label + value} defaultValue={value}
    onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
    onBlur={({ target }) =>
    {
      if (!target.value || !target.validity.valid) { target.value = String(value); }
      else if (target.valueAsNumber !== value) { save(target.valueAsNumber); }
    }} /></label>;
}

function choice(label: string, value: string | number | boolean, options: Record<string, string>, save: (value: string) => void)
{
  return <label>{label}<select value={String(value)} onChange={event => save(event.target.value)}>
    {Object.entries(options).map(([id, name]) => <option key={id} value={id}>{name}</option>)}
  </select></label>;
}

function Inputs({ serial, edit }: { serial: SerialSettings; edit: (next: SerialSettings) => void })
{
  const { bus, on, compare, value } = serial;
  function configure(patch: Partial<Bus>)
  {
    const next = { ...bus, ...patch } as Bus;
    const updated = { ...serial, bus: next };
    const { min, max } = bounds(updated);
    if (!qualifiers(next).includes(on)) { updated.on = "observe"; }
    if (value < min || value > max || updated.on !== on) { updated.value = 0; }
    edit(updated);
  }

  type Lane = "rx" | "tx" | "clock" | "mosi" | "miso" | "select" | "data" | "ws" | "input";
  function lane(key: Lane, label: string, optional?: string)
  {
    const assigned = bus as Partial<Record<Lane, number | null>>;
    const selected = assigned[key];
    return <label>{label}<select value={selected ?? ""} onChange={event =>
    {
      const n = event.target.value === "" ? null : Number(event.target.value);
      const other = n === null ? undefined : laneKeys.find(k => assigned[k] === n);
      configure(other ? { [key]: n, [other]: selected } : { [key]: n });
    }}>
      {optional && <option value="">{optional}</option>}
      {Array.from({ length: 16 }, (_, i) =>
        <option key={i} value={i} disabled={selected == null && laneKeys.some(k => assigned[k] === i)}>D{i}</option>)}
    </select></label>;
  }
  const limits = bounds(serial);
  return <>
    {bus.protocol === "uart" && <>
      {lane("rx", "RX", bus.tx === null ? undefined : "Off")}
      {lane("tx", "TX", bus.rx === null ? undefined : "Off")}
      {choice("Polarity", bus.inverted, { false: "Idle high", true: "Idle low" }, v => configure({ inverted: v === "true" }))}
      {choice("Parity", bus.parity, { none: "None", even: "Even", odd: "Odd" }, parity => configure({ parity: parity as typeof bus.parity }))}
      {choice("Stop bits", bus.stopHalves, { 2: "1", 3: "1.5", 4: "2" }, v => configure({ stopHalves: Number(v) }))}
    </>}
    {bus.protocol === "i2c" && <>{lane("clock", "SCL")}{lane("data", "SDA")}</>}
    {bus.protocol === "spi" && <>
      {lane("clock", "SCLK")}
      {lane("mosi", "MOSI", bus.miso === null ? undefined : "Off")}
      {lane("miso", "MISO", bus.mosi === null ? undefined : "Off")}
      {lane("select", "Chip select", "Timeout")}
      {bus.select !== null ?
        choice("CS active", bus.activeLow, { true: "Low", false: "High" }, v => configure({ activeLow: v === "true" })) :
        integer("Timeout (ps)", bus.timeoutPs, 1, Number.MAX_SAFE_INTEGER, timeoutPs => configure({ timeoutPs }))}
    </>}
    {"input" in bus && lane("input", "Bus input")}
    {bus.protocol === "flexRay" ?
      <>
        {choice("Channel", bus.channelB, { false: "A", true: "B" }, v => configure({ channelB: v === "true" }))}
        {choice("Rate", bus.baud, { 2500000: "2.5 Mbps", 5000000: "5 Mbps", 10000000: "10 Mbps" }, v => configure({ baud: Number(v) }))}
      </> :
      "baud" in bus && integer("Baud", bus.baud, 1, bus.protocol === "lin" ? 20000 : bus.protocol === "can" ? 1e6 : 1e8,
        baud => configure({ baud }))}
    {bus.protocol === "can" &&
      integer("Sample (%)", bus.samplePercent, 5, 95, samplePercent => configure({ samplePercent }))}
    {bus.protocol === "lin" && <>
      {integer("Data bytes", bus.length, 1, 8, length => configure({ length }))}
      {choice("Checksum", bus.enhanced, { false: "Classic", true: "Enhanced" }, v => configure({ enhanced: v === "true" }))}
    </>}
    {bus.protocol === "i2s" && <>
      {lane("clock", "SCLK")}{lane("ws", "Word select")}{lane("data", "Serial data")}
      {choice("Alignment", bus.alignment, { i2s: "I²S", left: "Left justified", right: "Right justified" },
        v => configure({ alignment: v as typeof bus.alignment }))}
    </>}
    {"width" in bus && integer("Word bits", bus.width, bus.protocol === "uart" ? 5 : 1, bus.protocol === "uart" ? 9 : 32,
      width => configure({ width }))}
    {"lsb" in bus && choice("Bit order", bus.lsb, { true: "LSB first", false: "MSB first" }, v => configure({ lsb: v === "true" }))}
    {"falling" in bus && choice("Sampling edge", bus.falling, { false: "Rising", true: "Falling" }, v => configure({ falling: v === "true" }))}
    {choice("Arm on", on, Object.fromEntries(qualifiers(bus).map(k => [k, conditions[k]])),
      next => edit({ bus, on: next as SerialSettings["on"], value: 0, compare: "equal" }))}
    {(on === "left" || on === "right") &&
      choice("Compare", compare, { equal: "Equal", less: "Less than", greater: "Greater than" },
        v => edit({ ...serial, compare: v as typeof compare }))}
    {["address", "identifier", "data", "rx", "tx", "mosi", "miso", "left", "right"].includes(on) &&
      integer("Value (dec)", value, limits.min, limits.max, v => edit({ ...serial, value: v }))}
  </>;
}

const laneKeys = ["clock", "data", "mosi", "miso", "select", "ws", "rx", "tx", "input"] as const;
const pageSize = 32;

export function SerialDecoder({ capture, settings, change, disabled, connected }: Props)
{
  const { serial, cursors } = settings;
  const [offset, setOffset] = useState(0);
  const events = capture?.events ?? [];
  const start = offset < events.length ? offset : 0;
  function edit(next?: SerialSettings)
  {
    setOffset(0);
    change({ serial: next });
  }
  const lanes = serial?.bus as Partial<Record<typeof laneKeys[number], number | null>> | undefined;
  const missing = laneKeys.map(k => lanes?.[k]).filter(i => i != null && (!connected.includes(i) || !settings.channels[i].enabled));
  function locate(at: number)
  {
    if (!capture) { return; }
    const div = (at - capture.startPs) * 10 / (capture.endPs - capture.startPs) - 5;
    change({ cursors: { enabled: true, timeDiv: [div, cursors.timeDiv[1]] } });
  }
  return <details className="parallel-decode">
    <summary>Serial decoder · {serial ? names[serial.bus.protocol] + " · " + conditions[serial.on] : "Off"}</summary>
    <fieldset className="parallel-fields" aria-label="Serial configuration" disabled={disabled}>
      {choice("Protocol", serial?.bus.protocol ?? "", { "": "Off", ...names }, next =>
        edit(next ? { bus: defaults[next as Bus["protocol"]], on: "observe", compare: "equal", value: 0 } : undefined))}
      {serial && <Inputs serial={serial} edit={edit} />}
    </fieldset>
    {serial && <>
      {serial.bus.protocol === "can" && serial.on === "data" &&
        <small>Compare the first four payload bytes or all bytes of a shorter frame, most significant byte first.</small>}
      {missing.length ? <small>Connect and enable {missing.map(i => "D" + i).join(", ")}.</small> :
        !capture ? <small>Use Run or Single to acquire {serial.on === "observe" ? "a trace" : "matching traffic"}.</small> :
        <>
          <div className="logic-actions">
            <small>{events.length} {events.length === 1 ? "event" : "events"} · Select an end time to move cursor A.</small>
            <PanelKey disabled={!start} onPress={() => setOffset(start - pageSize)}>Previous page</PanelKey>
            <PanelKey disabled={events.length <= start + pageSize} onPress={() => setOffset(start + pageSize)}>Next page</PanelKey>
          </div>
          <table aria-label="Serial events">
            <thead><tr><th>End (ps)</th><th>Event</th><th>Details</th><th>Status</th></tr></thead>
            <tbody>{events.slice(start, start + pageSize).map((e, i) => <tr key={i}>
              <td><button type="button" title={"Start " + e.startPs + " ps"} onClick={() => locate(e.endPs)}>{e.endPs}</button></td>
              <td>{e.kind}</td><td>{details(e)}</td><td>{e.error ?? "OK"}</td>
            </tr>)}</tbody>
          </table>
        </>}
    </>}
  </details>;
}
