import { useState } from "react";
import { Rsx } from "../Rsx";
import type { LogicCapture, LogicSettings } from "../digitalTypes";
import { bounds, conditions, defaults, details, names, qualifiers, type Bus, type SerialSettings } from "../serialTypes";

type Props = {
  capture?: LogicCapture | null;
  settings: LogicSettings;
  disabled: boolean;
  connected: number[];
  change: (patch: Partial<LogicSettings>) => void;
};

const laneKeys = ["clock", "data", "mosi", "miso", "select", "ws", "rx", "tx", "input"] as const;
type Lane = (typeof laneKeys)[number];
type Action =
  | { type: "ProtocolCommand"; protocol: Bus["protocol"] | "" }
  | { type: "AssignCommand"; key: Lane; lane: number | null }
  | { type: "ConfigureCommand"; patch: Partial<Bus> }
  | { type: "ArmCommand"; on: SerialSettings["on"] }
  | { type: "CompareCommand"; compare: SerialSettings["compare"] }
  | { type: "ValueCommand"; value: number }
  | { type: "PageCommand"; offset: number }
  | { type: "LocateCommand"; at: number };

export function SerialDecoder({ capture, settings, change, disabled, connected }: Props) {
  const { serial, cursors } = settings;
  const [offset, setOffset] = useState(0);
  const events = capture?.events ?? [];
  const start = offset < events.length ? offset : 0;
  function edit(next?: SerialSettings) {
    setOffset(0);
    change({ serial: next });
  }
  const lanes = serial?.bus as Partial<Record<Lane, number | null>> | undefined;
  const missing = laneKeys.map(k => lanes?.[k]).filter(i => i != null && (!connected.includes(i) || !settings.channels[i].enabled));
  function configure(patch: Partial<Bus>) {
    if (!serial) { return; }
    const bus = { ...serial.bus, ...patch } as Bus;
    const updated = { ...serial, bus };
    const { min, max } = bounds(updated);
    if (!qualifiers(bus).includes(serial.on)) { updated.on = "observe"; }
    if (serial.value < min || serial.value > max || updated.on !== serial.on) { updated.value = 0; }
    edit(updated);
  }
  function dispatch(action: Action) {
    if (action.type === "ProtocolCommand") {
      return edit(action.protocol ? { bus: defaults[action.protocol], on: "observe", compare: "equal", value: 0 } : undefined);
    }
    if (!serial || !lanes) { return; }
    switch (action.type) {
      case "ConfigureCommand": return configure(action.patch);
      case "AssignCommand": {
        const { key, lane } = action;
        const other = lane === null ? undefined : laneKeys.find(k => lanes[k] === lane);
        return configure(other ? { [key]: lane, [other]: lanes[key] } : { [key]: lane });
      }
      case "ArmCommand": return edit({ bus: serial.bus, on: action.on, value: 0, compare: "equal" });
      case "ValueCommand": return edit({ ...serial, value: action.value });
      case "CompareCommand": return edit({ ...serial, compare: action.compare });
      case "PageCommand": return setOffset(action.offset);
      case "LocateCommand":
        if (capture) {
          const div = (action.at - capture.startPs) * 10 / (capture.endPs - capture.startPs) - 5;
          change({ cursors: { enabled: true, timeDiv: [div, cursors.timeDiv[1]] } });
        }
    }
  }
  return <Rsx view="SerialDecoder" send={dispatch} snapshot={{
    disabled, protocols: Object.entries(names), missing: missing.map(i => "D" + i).join(", "),
    serial: serial && { ...serial, ...bounds(serial), summary: names[serial.bus.protocol] + " · " + conditions[serial.on],
      qualifiers: qualifiers(serial.bus).map(k => [k, conditions[k]]), used: laneKeys.map(k => lanes?.[k]).filter(n => n != null) },
    captured: !!capture, start, count: events.length, events: events.slice(start, start + 32).map(event => ({
      start: event.startPs, end: event.endPs, kind: event.kind, details: details(event), status: event.error ?? "OK",
    })),
  }} />;
}
