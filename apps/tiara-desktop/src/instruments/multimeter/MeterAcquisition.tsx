import { Rsx } from "../Rsx";
import type { MeterTrigger, MultimeterSettings } from "../preferenceTypes";
import type { BenchMeter } from "../types";

const initial: MeterTrigger = { speed: "slow", intervalMs: 400 };

export function MeterAcquisition({ meter, settings, change, trigger }: {
  meter?: BenchMeter; settings: MultimeterSettings; change: (next: MeterTrigger) => void; trigger: (arm: boolean) => void;
})
{
  const config = settings.trigger ?? initial;
  const { count, speed, intervalMs } = config;
  const state = meter?.schedule;
  const running = !!count && !!state?.armed;
  const done = state?.completed ?? 0;
  type AcquisitionCommand = { type: "BurstCommand" } | { type: "SpeedCommand"; speed: MeterTrigger["speed"]; interval: number }
    | { type: "IntervalCommand" | "CountCommand"; value: number }
    | { type: "SingleCommand"; single: boolean };
  function send(command: AcquisitionCommand)
  {
    switch (command.type)
    {
      case "BurstCommand": trigger(!running); break;
      case "SpeedCommand": change({ ...config, speed: command.speed, intervalMs: command.interval }); break;
      case "IntervalCommand": change({ ...config, intervalMs: command.value }); break;
      case "CountCommand": change({ ...config, count: command.value }); break;
      case "SingleCommand": change({ ...config, count: command.single ? 1 : undefined });
    }
  }
  return <Rsx view="MeterAcquisition" snapshot={{ count, speed, intervalMs, done, running,
    connected: !!state, held: !!meter?.held }} send={send} />;
}
