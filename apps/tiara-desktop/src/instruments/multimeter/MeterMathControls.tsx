import { Rsx } from "../Rsx";
import { SensorConversion } from "./SensorConversion";
import type { References } from "../meterMath";
import type { BenchMeter, StatisticsControl } from "../types";

export function MeterMath({ refs, change, reading, held, statistics, control, slot, secondary }: {
  secondary?: References["mode"];
  slot: number;
  refs: References; change: (next: References) => void; reading?: BenchMeter["reading"]; held: boolean;
  statistics: BenchMeter["statistics"]; control: (action: StatisticsControl) => void;
})
{
  type MathCommand = { type: "ChangeCommand"; refs: References } | { type: "StatisticsCommand"; action: StatisticsControl };
  return <Rsx view="MeterMath" snapshot={{ refs, held, secondary, reading, statistics }}
    send={(c: MathCommand) => c.type === "ChangeCommand" ? change(c.refs) : control(c.action)}
    slots={{ sensor: refs.operation === "sensor" &&
      <SensorConversion refs={refs} change={change} reading={reading} slot={slot} /> }} />;
}
