import type { LoadTest, TestStatus } from "./loadTypes";
import { LoadField } from "./LoadField";
import { FactoryControls, FactoryStatus, factoryDefaults } from "./LoadFactory";
import { readingText } from "./controls/units";
import { clockSeconds, tickReading } from "./powerClock";

export function diagnostic(kind: LoadTest["kind"]): LoadTest
{
  if (kind === "factory") { return factoryDefaults(); }
  if (kind === "battery") { return { kind, amperes: 1, stopVolts: 3, stopSeconds: null, stopMah: null }; }
  if (kind === "charger") { return { kind, amperes: 1, volts: 4.2 }; }
  const scale = kind === "opp" ? 5 : 1;
  return { kind, start: 0.5 * scale, step: 0.1 * scale, stepSeconds: 0.1, delaySeconds: 0.1, tripVolts: 3,
    minimum: 0.9 * scale, maximum: 1.1 * scale, timeoutSeconds: 5 };
}

const reasons = {
  pass: "PASS · Trip in window", below: "FAIL · Below minimum", above: "FAIL · Above maximum",
  timeout: "FAIL · Timeout", voltage: "Voltage cutoff", time: "Time cutoff", capacity: "Capacity cutoff",
  interrupted: "Interrupted", protection: "Load protection",
};

export function DiagnosticStatus({ test, status }: { test: LoadTest; status?: TestStatus })
{
  if (!status || status.phase === "idle") { return null; }
  if (test.kind === "factory") { return <FactoryStatus test={test} status={status} />; }
  const { phase, reason, target, measured, elapsedSeconds, mah } = status;
  const unit = test.kind === "opp" ? "W" : "A";
  return <div className="load-status" data-failure={!!reason && ["below", "above", "timeout", "protection"].includes(reason)}>
    <b role="status">{reason ? reasons[reason] : phase.toUpperCase() + (test.kind === "charger" ? " phase" : "")}</b>
    <span>Elapsed {status.elapsedPs == null ? readingText(elapsedSeconds, "s") : tickReading(status.elapsedPs)}</span>
    {test.kind === "battery" ? <span>{Number(mah.toPrecision(7))} mAh</span> :
      test.kind !== "charger" && <>
        {target != null && <span>Demand {readingText(target, unit)}</span>}
        {measured != null && <span>Trip {readingText(measured, unit)}</span>}
      </>}
  </div>;
}

export function LoadDiagnostics({ test, max, change }: { test: LoadTest; max: number; change: (next: LoadTest) => void })
{
  if (test.kind === "factory") { return <FactoryControls test={test} max={max} change={change} />; }
  if (test.kind === "battery" || test.kind === "charger")
  {
    const current = <LoadField label="Test current" value={test.amperes} min={1e-6} max={max} unit="A"
      change={amperes => change({ ...test, amperes })} />;
    if (test.kind === "charger")
    {
      return <div className="load-grid">
        {current}
        <LoadField label="CV setpoint" value={test.volts} min={1e-6} max={150} unit="V"
          change={volts => change({ ...test, volts })} />
      </div>;
    }
    const cutoff = (key: "stopVolts" | "stopSeconds" | "stopMah", title: string, unit: string, fallback: number, max: number) =>
      <div className="load-cutoff">
        <label><input type="checkbox" checked={test[key] !== null}
          onChange={event => change({ ...test, [key]: event.target.checked ? fallback : null })} />{title}</label>
        {test[key] != null && <LoadField compact label={title + " cutoff"} value={test[key]}
          min={key === "stopVolts" ? 0 : 1e-6} max={max} unit={unit} change={value => change({ ...test, [key]: value })} />}
      </div>;
    return <>
      <div className="load-grid">
        {current}
        {cutoff("stopVolts", "Voltage", "V", 3, 150)}
        {cutoff("stopSeconds", "Time", "s", 3600, clockSeconds)}
        {cutoff("stopMah", "Capacity", "mAh", 1000, 100000)}
      </div>
      <small>Discharge stops at the first selected cutoff. Each start resets elapsed time and capacity.</small>
    </>;
  }
  const unit = test.kind === "opp" ? "W" : "A";
  const field = (key: Exclude<keyof typeof test, "kind">, label: string, suffix = unit, min = 0, upper = max) =>
    <LoadField label={label} value={test[key]} min={min} max={upper} unit={suffix}
      change={value => change({ ...test, [key]: value })} />;
  return <div className="load-grid">
    {field("start", "Initial demand")}
    {field("delaySeconds", "Start delay", "s", 0, clockSeconds)}
    {field("step", "Step size", unit, 1e-6)}
    {field("stepSeconds", "Step time", "s", 1e-6, clockSeconds)}
    {field("tripVolts", "Trip voltage", "V", 0, 150)}
    {field("timeoutSeconds", "Timeout", "s", 1e-6, clockSeconds)}
    {field("minimum", "Pass minimum", unit, 0, test.maximum)}
    {field("maximum", "Pass maximum", unit, test.minimum)}
  </div>;
}
