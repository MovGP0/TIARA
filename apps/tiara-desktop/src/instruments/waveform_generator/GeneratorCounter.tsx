import { useId, useState, type ReactNode } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { useUnit } from "../DeviceContext";
import { Field } from "./GeneratorFields";
import {
  counterMetric, defaultCounter, type CounterAction, type CounterPanel, type CounterSettings,
  type CounterStatistics,
} from "../generatorTypes";
import "./generator-counter.css";

const presets = [0.00131, 0.01048, 0.1667, 1.342, 10.73];
const measures = {
  frequency: "Frequency", period: "Period", duty: "Duty cycle",
  positiveWidth: "Positive width", negativeWidth: "Negative width",
};
const states = { off: "Off", run: "Run", single: "Single", stop: "Stop" };
type Measure = CounterSettings["measure"];
type Patch = (settings: Partial<CounterSettings>) => void;

function format(value: number, measure: Measure)
{
  if (measure === "duty") { return Number(value.toPrecision(6)) + " %"; }
  return readingText(value, measure === "frequency" ? "Hz" : "s");
}

function trend(history: number[], measure: Measure)
{
  const min = Math.min(...history);
  const max = Math.max(...history);
  const points = history.map((value, i) =>
  {
    const x = history.length === 1 ? 180 : 4 + 352 * i / (history.length - 1);
    const y = min === max ? 36 : 68 - 64 * (value - min) / (max - min);
    return x + "," + y;
  });
  return { points: points.join(" "), single: history.length === 1,
    label: measures[measure] + " · " + history.length + (history.length === 1 ? " sample" : " samples") + " · " +
      format(min, measure) + " to " + format(max, measure) };
}

function statistics(stats: CounterStatistics | null, measure: Measure) {
  const rows = [
    ["Minimum", stats?.min], ["Maximum", stats?.max],
    ["Mean", stats?.mean], ["Standard deviation", stats?.deviation],
  ] as const;
  return [["Count", String(stats?.count ?? 0)], ...rows.map(([name, value]) =>
    [name, stats?.count && value !== undefined ? format(value, measure) : "—"])];
}

type CounterCommand = { type: "toggle" } | { type: "counter"; value: CounterAction }
  | { type: "gate"; value: string } | { type: "measure"; value: Measure }
  | { type: "coupling"; value: CounterSettings["coupling"] } | { type: "suppress" | "statistics"; value: boolean }
  | { type: "display"; value: CounterSettings["display"] };

export function GeneratorCounter({ panel, settings = defaultCounter, applied = defaultCounter, send, hasPendingEdit, children }: {
  panel?: CounterPanel; settings?: CounterSettings; applied?: CounterSettings; children: ReactNode;
  send: (action: { counter: CounterAction } | { counterPatch: Partial<CounterSettings> }) => void;
  hasPendingEdit: () => boolean;
})
{
  const unit = useUnit();
  const legacy = unit && unit.part.pins.length < 6;
  const connected = !legacy && !!panel?.connected;
  const state = connected ? panel.state : "off";
  const active = state !== "off";
  const [expanded, expand] = useState<boolean>();
  const open = expanded ?? active;
  const region = useId();
  const edit: Patch = counterPatch => send({ counterPatch });
  function toggle()
  {
    expand(!open);
    // Queue the requested state even when the previous toggle has not
    // returned yet. Closing must never leave a hidden counter running.
    if (connected) { send({ counter: open ? "off" : "run" }); }
  }
  // Statistics arrive in the units of the acknowledged measurement. A
  // pending measurement change must not re-label the previous gate.
  const { measure } = applied;
  const reading = connected ? panel.reading : null;
  const gate = panel?.gateSeconds ?? applied.gateSeconds;
  const [custom, chooseCustom] = useState(false);
  const preset = custom || (settings.gateSeconds !== null && !presets.includes(settings.gateSeconds))
    ? "custom" : String(settings.gateSeconds ?? "auto");
  const stats = connected ? panel.statistics : null;
  const curve = applied.display === "curve";
  function dispatch(command: CounterCommand) {
    switch (command.type) {
      case "toggle": toggle(); chooseCustom(false); return;
      case "counter": return send({ counter: command.value });
      case "measure": return edit({ measure: command.value });
      case "gate":
        chooseCustom(command.value === "custom");
        if (command.value !== "custom") { edit({ gateSeconds: command.value === "auto" ? null : Number(command.value) }); }
        return;
      case "coupling": return edit({ coupling: command.value });
      case "suppress": return edit({ hfSuppression: command.value });
      case "statistics": return edit({ statistics: command.value });
      case "display": return edit({ display: command.value });
    }
  }
  return <Rsx view="WaveformCounter" send={dispatch} snapshot={{
    ...settings, region, open, active, connected, legacy: !!legacy, disabled: !panel || !!legacy, state: states[state],
    reading: reading && format(counterMetric(reading, measure), measure), title: measures[measure],
    gate: (applied.gateSeconds === null ? "Auto · " : "") + (gate == null ? "—" : readingText(gate, "s")),
    preset, presets: [["auto", "Auto"], ...presets.map(value => [String(value), readingText(value, "s")]), ["custom", "Custom"]],
    stats: applied.statistics ? statistics(stats, measure) : null, curve,
    trend: curve && stats?.history.length ? trend(stats.history, measure) : null,
  }} slots={{
    leads: children,
    custom: <Field label="Custom gate" unit="s" value={settings.gateSeconds} min={0.001} max={100}
      apply={gateSeconds => edit({ gateSeconds })} hasPendingEdit={hasPendingEdit} />,
    level: <Field label="Trigger level" unit="V" value={settings.levelVolts} min={-2.5} max={2.5}
      apply={levelVolts => edit({ levelVolts })} hasPendingEdit={hasPendingEdit} />,
    sensitivity: <Field label="Trigger sensitivity" unit="%" value={settings.sensitivityPercent} min={0} max={100}
      apply={sensitivityPercent => edit({ sensitivityPercent })} hasPendingEdit={hasPendingEdit} />,
  }} />;
}
