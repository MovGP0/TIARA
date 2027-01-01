import { Rsx } from "../Rsx";
import type { ScheduleCommand } from "./schedule";
import type { SupplySettings, PowerControl, TimerCursor, DelayCursor } from "../powerTypes";
import "./supply-delay.css";

export function SupplyDelay({ settings, selected, timers, delayers, disabled, send }: {
  settings: SupplySettings; selected: number; timers?: TimerCursor[]; delayers?: DelayCursor[]; disabled: boolean;
  send: (action: PowerControl) => Promise<void>;
})
{
  function dispatch(command: ScheduleCommand) {
    if (command.type === "ToggleCommand") {
      return send({ delayer: { channel: command.channel, enabled: command.enabled } });
    }
    if (command.type !== "ApplyDelayCommand") { return; }
    const delays = [...(settings.delays ?? [null, null, null])];
    delays[selected] = command.delay;
    return send({ settings: { ...settings, delays } });
  }
  return <Rsx view="SupplySchedule" send={dispatch} snapshot={{
    delay: true, selected, timers, delayers, disabled, tracking: settings.tracking, saved: settings.delays?.[selected],
  }} />;
}
