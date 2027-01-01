import { Rsx } from "../Rsx";
import type { ScheduleCommand } from "./schedule";
import type { SupplySettings, PowerControl, TimerCursor, DelayCursor } from "../powerTypes";

export function SupplyTimer({ settings, selected, timers, delayers, disabled, send }: {
  settings: SupplySettings; selected: number; timers?: TimerCursor[]; delayers?: DelayCursor[]; disabled: boolean;
  send: (action: PowerControl) => Promise<void>;
})
{
  function dispatch(command: ScheduleCommand) {
    if (command.type === "ToggleCommand") {
      return send({ timer: { channel: command.channel, enabled: command.enabled } });
    }
    if (command.type !== "ApplyTimerCommand") { return; }
    const programs = [...(settings.programs ?? [null, null, null])];
    programs[selected] = command.program;
    return send({ settings: { ...settings, programs } });
  }
  return <Rsx view="SupplySchedule" send={dispatch} snapshot={{
    delay: false, channel: settings.channels[selected], selected, timers, delayers, disabled, tracking: settings.tracking, saved: settings.programs?.[selected],
  }} />;
}
