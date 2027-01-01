import { Rsx } from "../Rsx";
import type { LoadTest, TestStatus } from "../loadTypes";
import { LoadField } from "../LoadField";
import { FactoryControls, FactoryStatus, factoryDefaults } from "./LoadFactory";
import { readingText } from "../controls/units";
import { clockSeconds, tickReading } from "../powerClock";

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
  const demand = test.kind !== "battery" && test.kind !== "charger";
  return <Rsx view="LoadDiagnosticStatus" snapshot={{
    failed: !!reason && ["below", "above", "timeout", "protection"].includes(reason),
    label: reason ? reasons[reason] : phase.toUpperCase() + (test.kind === "charger" ? " phase" : ""),
    elapsed: status.elapsedPs == null ? readingText(elapsedSeconds, "s") : tickReading(status.elapsedPs),
    capacity: test.kind === "battery" ? Number(mah.toPrecision(7)) : null,
    demand: demand && target != null ? readingText(target, unit) : null,
    trip: demand && measured != null ? readingText(measured, unit) : null,
  }} />;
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
      return <Rsx view="LoadDiagnostics" snapshot={test} slots={{ current,
        voltage: <LoadField label="CV setpoint" value={test.volts} min={1e-6} max={150} unit="V"
          change={volts => change({ ...test, volts })} />,
      }} />;
    }
    type Cutoff = "stopVolts" | "stopSeconds" | "stopMah";
    const fallback = { stopVolts: 3, stopSeconds: 3600, stopMah: 1000 };
    const cutoff = (key: Cutoff, title: string, unit: string, max: number) =>
      test[key] != null && <LoadField compact label={title + " cutoff"} value={test[key]}
        min={key === "stopVolts" ? 0 : 1e-6} max={max} unit={unit} change={value => change({ ...test, [key]: value })} />;
    return <Rsx view="LoadDiagnostics" snapshot={test}
      send={({ key, checked }: { type: "CutoffCommand"; key: Cutoff; checked: boolean }) =>
        change({ ...test, [key]: checked ? fallback[key] : null })}
      slots={{ current,
        stopVolts: cutoff("stopVolts", "Voltage", "V", 150),
        stopSeconds: cutoff("stopSeconds", "Time", "s", clockSeconds),
        stopMah: cutoff("stopMah", "Capacity", "mAh", 100000),
      }} />;
  }
  const unit = test.kind === "opp" ? "W" : "A";
  const field = (key: Exclude<keyof typeof test, "kind">, label: string, suffix = unit, min = 0, upper = max) =>
    <LoadField label={label} value={test[key]} min={min} max={upper} unit={suffix}
      change={value => change({ ...test, [key]: value })} />;
  return <Rsx view="LoadDiagnostics" snapshot={test} slots={{
    start: field("start", "Initial demand"),
    delaySeconds: field("delaySeconds", "Start delay", "s", 0, clockSeconds),
    step: field("step", "Step size", unit, 1e-6),
    stepSeconds: field("stepSeconds", "Step time", "s", 1e-6, clockSeconds),
    tripVolts: field("tripVolts", "Trip voltage", "V", 0, 150),
    timeoutSeconds: field("timeoutSeconds", "Timeout", "s", 1e-6, clockSeconds),
    minimum: field("minimum", "Pass minimum", unit, 0, test.maximum),
    maximum: field("maximum", "Pass maximum", unit, test.minimum),
  }} />;
}
