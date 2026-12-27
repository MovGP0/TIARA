import { useId, useState, type ReactNode } from "react";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { useUnit } from "./DeviceContext";
import { Field } from "./GeneratorFields";
import {
  counterMetric, defaultCounter, type CounterAction, type CounterPanel, type CounterSettings,
  type CounterStatistics,
} from "./generatorTypes";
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

function Trend({ history, measure }: { history: number[]; measure: Measure })
{
  const min = Math.min(...history);
  const max = Math.max(...history);
  const points = history.map((value, i) =>
  {
    const x = history.length === 1 ? 180 : 4 + 352 * i / (history.length - 1);
    const y = min === max ? 36 : 68 - 64 * (value - min) / (max - min);
    return x + "," + y;
  });
  return <div className="gen-counter-curve">
    <small>{measures[measure]} · {history.length === 1 ? "1 sample" : history.length + " samples"} · {format(min, measure)} to {format(max, measure)}</small>
    <svg role="img" aria-label="Counter trend" viewBox="0 0 360 72" preserveAspectRatio="none">
      <title>{measures[measure]} · oldest to newest</title>
      {history.length === 1 ? <circle cx="180" cy="36" r="3" /> : <polyline points={points.join(" ")} />}
    </svg>
  </div>;
}

function Statistics({ stats, measure, curve }: {
  stats: CounterStatistics | null; measure: Measure; curve: boolean;
})
{
  const rows = [
    ["Minimum", stats?.min], ["Maximum", stats?.max],
    ["Mean", stats?.mean], ["Standard deviation", stats?.deviation],
  ] as const;
  return <div className="gen-counter-stats">
    <div><small>Count</small><output aria-live="off" aria-label="Count">{stats?.count ?? 0}</output></div>
    {rows.map(([name, value]) => <div key={name}>
      <small>{name}</small>
      <output aria-live="off" aria-label={name}>{stats?.count && value !== undefined ? format(value, measure) : "—"}</output>
    </div>)}
    {curve && (stats?.history.length ? <Trend history={stats.history} measure={measure} /> :
      <small>Waiting for a reading to plot.</small>)}
  </div>;
}

function Gate({ gate, edit, hasPendingEdit }: {
  gate: number | null; edit: Patch; hasPendingEdit: () => boolean;
})
{
  const [custom, chooseCustom] = useState(false);
  const isCustom = custom || (gate !== null && !presets.includes(gate));
  return <>
    <label>Gate time<select value={isCustom ? "custom" : gate ?? "auto"} onChange={event =>
    {
      const value = event.target.value;
      chooseCustom(value === "custom");
      if (value !== "custom") { edit({ gateSeconds: value === "auto" ? null : Number(value) }); }
    }}>
      <option value="auto">Auto</option>
      {presets.map(seconds => <option key={seconds} value={seconds}>{readingText(seconds, "s")}</option>)}
      <option value="custom">Custom</option>
    </select></label>
    {isCustom && <>
      <Field label="Custom gate" unit="s" value={gate} min={0.001} max={100}
        apply={gateSeconds => edit({ gateSeconds })} hasPendingEdit={hasPendingEdit} />
      <small className="gen-note">Enter 1 ms to 100 s.</small>
    </>}
  </>;
}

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
  return <section className="gen-counter" aria-label="Input counter">
    <div className="gen-counter-head">
      <button type="button" className="vi-key" aria-pressed={active} aria-expanded={open}
        aria-controls={region} onClick={toggle}>
        <span className="vi-lamp" aria-hidden="true" />Counter
      </button>
      <output aria-label="Counter state" data-active={active}>{states[state]}</output>
      <output aria-label="Counter input">{connected ? "Connected" : "Disconnected"}</output>
    </div>
    {open && <div id={region} className="gen-counter-body">
      {legacy ? <small>This generator has no counter terminals. Place a new generator for CNT+ and CNT−.</small> :
        <div className="gen-two">{children}</div>}
      {!connected && !legacy && <small>Connect both counter leads to distinct nodes, then select Run or Single.</small>}
      <div className="gen-counter-screen">
        <div><small>{measures[measure]}</small>
          <output aria-live="off" aria-label="Counter reading">
            {reading ? format(counterMetric(reading, measure), measure) : "—"}
          </output>
        </div>
        <div><small>Gate</small><output aria-live="off" aria-label="Counter gate">
          {applied.gateSeconds === null && "Auto · "}{gate == null ? "—" : readingText(gate, "s")}
        </output></div>
        {connected && active && !reading && <small>{state === "stop" ? "No complete measurement" : "Waiting for a complete cycle"}</small>}
        {applied.statistics && <Statistics stats={connected ? panel.statistics : null} measure={measure}
          curve={applied.display === "curve"} />}
      </div>
      <div className="gen-row">
        {(["run", "single", "stop"] as const).map(action => <PanelKey key={action}
          pressed={state === action} disabled={!connected || state === action || (action === "stop" && !active)}
          onPress={() => send({ counter: action })}>{states[action]}</PanelKey>)}
        <PanelKey disabled={!connected || !settings.statistics} onPress={() => send({ counter: "clear" })}>Clear</PanelKey>
      </div>
      <fieldset className="gen-two gen-compact" disabled={!panel || !!legacy}>
        <label>Counter measure<select value={settings.measure} onChange={event => edit({ measure: event.target.value as Measure })}>
          {Object.entries(measures).map(([key, name]) => <option key={key} value={key}>{name}</option>)}
        </select></label>
        <Gate gate={settings.gateSeconds} edit={edit} hasPendingEdit={hasPendingEdit} />
        <label>Counter coupling<select value={settings.coupling}
          onChange={event => edit({ coupling: event.target.value as CounterSettings["coupling"] })}>
          <option value="ac">AC</option><option value="dc">DC</option>
        </select></label>
        <label className="gen-suppress" title="Filter high-frequency interference on signals below 250 kHz">
          <input type="checkbox" checked={settings.hfSuppression}
            onChange={event => edit({ hfSuppression: event.target.checked })} />HF suppression
        </label>
        <Field label="Trigger level" unit="V" value={settings.levelVolts} min={-2.5} max={2.5}
          apply={levelVolts => edit({ levelVolts })} hasPendingEdit={hasPendingEdit} />
        <Field label="Trigger sensitivity" unit="%" value={settings.sensitivityPercent} min={0} max={100}
          apply={sensitivityPercent => edit({ sensitivityPercent })} hasPendingEdit={hasPendingEdit} />
        <label className="gen-suppress">
          <input type="checkbox" checked={settings.statistics}
            onChange={event => edit({ statistics: event.target.checked })} />Statistics
        </label>
        <label>Statistics display<select disabled={!settings.statistics} value={settings.display}
          onChange={event => edit({ display: event.target.value as CounterSettings["display"] })}>
          <option value="digital">Digital</option><option value="curve">Curve</option>
        </select></label>
      </fieldset>
    </div>}
  </section>;
}
