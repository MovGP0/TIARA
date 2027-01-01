import { Rsx } from "../Rsx";
import type { MeterTrigger, MultimeterSettings } from "../preferenceTypes";
import type { BenchMeter } from "../types";

export function MeterAcquisition({ meter, settings, change, trigger }: {
  meter?: BenchMeter; settings: MultimeterSettings; change: (next: MeterTrigger) => void; trigger: (arm: boolean) => void;
})
{
  type AcquisitionCommand = { type: "TriggerCommand"; arm: boolean } | { type: "ChangeCommand"; trigger: MeterTrigger };
  return <Rsx view="MeterAcquisition" snapshot={{ trigger: settings.trigger, schedule: meter?.schedule, held: !!meter?.held }}
    send={(c: AcquisitionCommand) => c.type === "TriggerCommand" ? trigger(c.arm) : change(c.trigger)} />;
}
