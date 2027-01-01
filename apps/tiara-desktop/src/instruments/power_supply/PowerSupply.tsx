import type { ReactNode } from "react";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import { follows, type Power, type PowerControl, type SupplySettings } from "../powerTypes";
import { MonitorAlerts } from "./SupplyMonitor";
import { SupplySetup } from "./SupplySetup";
import type { DigitalLeads } from "./SupplyTrigger";

type SupplyCommand =
  | { type: "SelectChannelCommand"; index: number }
  | { type: "SwitchOutputCommand"; channel: number; enabled: boolean }
  | { type: "SwitchAllCommand"; enabled: boolean }
  | { type: "ResetTripsCommand" };

export function PowerSupply({ panel, settings, selected, select, send, digital, connected, clock, error, leads }: {
  panel?: Power; settings: SupplySettings; selected: number; select: (index: number) => void;
  send: (action: PowerControl) => Promise<void>; digital: DigitalLeads; connected: boolean[];
  clock: ReactNode; error: ReactNode; leads: ReactNode;
}) {
  const outputs = connected.map((wired, index) => {
    const reading = panel?.readings[index];
    const show = reading && !["off", "waiting", "open"].includes(reading.state);
    const enabled = !!panel?.enabled[index];
    const linked = settings.tracking?.output && follows(settings.tracking, index);
    return {
      enabled, disabled: !panel || !!linked || (!enabled && !wired),
      state: reading?.trip ? reading.trip.toUpperCase() + " trip" : reading?.state.toUpperCase() ?? "",
      trip: !!reading?.trip,
      readings: !reading ? [] : !show ? ["— V", "— A", "— W"] :
        [readingText(reading.volts, "V"), readingText(reading.amperes, "A"), readingText(reading.watts, "W")],
    };
  });

  function dispatch(command: SupplyCommand) {
    switch (command.type) {
      case "SelectChannelCommand": return select(command.index);
      case "SwitchOutputCommand": return send({ output: { channel: command.channel, enabled: command.enabled } });
      case "SwitchAllCommand": return send({ all: command.enabled });
      case "ResetTripsCommand": return send("reset");
    }
  }

  return <Rsx view="PowerSupply" snapshot={{ outputs, selected, ready: !!panel, connected: connected.some(Boolean) }}
    send={dispatch} slots={{ clock, error, leads, alerts: <MonitorAlerts monitors={panel?.monitors} />,
      setup: <SupplySetup key={selected} {...{ digital, selected, settings, panel, send }} /> }} />;
}
