import type { ReactNode } from "react";
import { Rsx } from "../Rsx";
import type { LoadSettings, Power, PowerControl } from "../powerTypes";
import { readingText } from "../controls/units";
import { LoadControls } from "./LoadControls";
import { LoadWaveform } from "./LoadWaveform";

type LoadCommand =
  | { type: "InputCommand" | "ShortCommand" | "RemoteSenseCommand"; enabled: boolean }
  | { type: "ResetTripsCommand" };

export function ElectronicLoad({ settings, panel, send, connected, missingSense, legacy, leads, sense, clock, error }: {
  settings: LoadSettings; panel?: Power; send: (action: PowerControl) => Promise<void>;
  connected: boolean; missingSense: boolean; legacy: boolean;
  leads: ReactNode; sense: ReactNode; clock: ReactNode; error: ReactNode;
}) {
  const reading = panel?.readings[0];
  const show = reading && !["off", "waiting", "open"].includes(reading.state);
  const values = !reading ? [] : !show ? ["— V", "— A", "— W", "— Ω"] : [
    readingText(reading.volts, "V"), readingText(reading.amperes, "A"), readingText(reading.watts, "W"),
    reading.ohms === null ? "— Ω" : readingText(reading.ohms, "Ω"),
  ];
  const change = (patch: Partial<LoadSettings>) => send({ settings: { ...settings, ...patch } });
  function dispatch(command: LoadCommand) {
    switch (command.type) {
      case "InputCommand": return send({ output: { channel: 1, enabled: command.enabled } });
      case "ShortCommand": return send({ short: command.enabled });
      case "RemoteSenseCommand": return change({ remoteSense: command.enabled });
      case "ResetTripsCommand": return send("reset");
    }
  }
  return <Rsx view="ElectronicLoad" send={dispatch} snapshot={{
    values, state: reading?.trip ? reading.trip.toUpperCase() + " trip" : reading?.state.toUpperCase() ?? "",
    trip: !!reading?.trip, enabled: !!panel?.enabled[0], ready: !!panel, short: !!panel?.short,
    remote: !!settings.remoteSense, connected, missingSense, legacy, automated: settings.dynamic || !!settings.program?.list || !!settings.test,
  }} slots={{ leads, sense, clock, error,
    waveform: panel && <LoadWaveform waveform={panel.waveform} settings={settings} display={display => send({ display })} />,
    controls: <LoadControls {...{ settings, panel, connected, change }} trigger={trigger => send({ trigger })} />,
  }} />;
}
