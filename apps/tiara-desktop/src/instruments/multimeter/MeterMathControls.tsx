import { Rsx } from "../Rsx";
import { SensorConversion } from "./SensorConversion";
import { readingText } from "../controls/units";
import { compareLimits, derivedReading, unit, voltageMode, type Operation, type References } from "../meterMath";
import type { BenchMeter, StatisticsControl } from "../types";

export function MeterMath({ refs, change, reading, held, statistics, control, slot, secondary }: {
  secondary?: References["mode"];
  slot: number;
  refs: References; change: (next: References) => void; reading?: BenchMeter["reading"]; held: boolean;
  statistics: BenchMeter["statistics"]; control: (action: StatisticsControl) => void;
})
{
  const alternate = !!secondary && secondary !== refs.mode;
  const verdict = compareLimits(refs, reading);
  const label = unit(refs.mode);
  const result = derivedReading(refs, reading);
  const relative = refs.operation === "relative";
  const canCapture = reading?.type === "value" && reading.unit === unit(refs.mode) && Number.isFinite(reading.value);
  const display = result && "value" in result
    ? relative ? readingText(result.value, result.unit) :
      (result.value === -Infinity ? "−∞" : Number(result.value.toFixed(5))) + " " + result.unit
    : "—";

  type MathCommand = { type: "OperationCommand"; value: Operation }
    | { type: "ReferenceCommand"; field: "lower" | "upper" | "zero" | "resistance" | "level"; value: string }
    | { type: "CaptureCommand" | "ClearCommand" } | { type: "StatisticsCommand"; action: StatisticsControl };
  function send(command: MathCommand)
  {
    switch (command.type)
    {
      case "OperationCommand": change({ ...refs, operation: command.value }); break;
      case "ReferenceCommand": change({ ...refs, [command.field]: command.value }); break;
      case "CaptureCommand": if (canCapture) { change({ ...refs, zero: String(reading.value) }); } break;
      case "ClearCommand": change({ ...refs, zero: "", operation: "off" }); break;
      case "StatisticsCommand": control(command.action); break;
    }
  }
  return <Rsx view="MeterMath" send={send} snapshot={{
    refs, held, alternate, secondary: !!secondary, sensor: ["dcVolts", "dcAmperes", "resistance"].includes(refs.mode),
    voltage: voltageMode(refs.mode), display, canCapture, label, verdict, error: result && "error" in result ? result.error : null,
    count: statistics?.count ?? 0, paused: !!statistics?.paused, available: !!statistics,
    stats: (["minimum", "average", "maximum"] as const).map(field =>
      [field, statistics?.count ? readingText(statistics[field], label) : "—"]),
  }} slots={{ sensor: refs.operation === "sensor" &&
    <SensorConversion refs={refs} change={change} reading={reading} slot={slot} /> }} />;
}
