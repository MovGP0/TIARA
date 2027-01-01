import { Rsx } from "../Rsx";
import { useUnit } from "../DeviceContext";
import type { References } from "../meterMath";
import type { BenchMeter } from "../types";

export function SensorConversion({ refs, change, reading, slot }: {
  refs: References; change: (next: References) => void; reading?: BenchMeter["reading"]; slot: number;
})
{
  const owner = useUnit()?.runtime.slot ?? slot;
  return <Rsx view="SensorConversion" key={owner + refs.mode} snapshot={{ owner, refs, reading }}
    send={(c: { refs: References }) => change(c.refs)} />;
}
